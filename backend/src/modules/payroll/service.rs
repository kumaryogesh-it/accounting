use chrono::{Datelike, Utc};
use rust_decimal::Decimal;
use serde_json::json;
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::common::{billing::resolve_org_account_codes_tx, context::AuthContext, error::AppError};
use crate::modules::{
    audit::{model::AuditEvent, service::AuditService},
    journal_entries::{
        model::{JournalLineInput, ReverseJournalRequest},
        service::{JournalService, SystemJournalParams},
    },
    payroll::model::{
        CreateEmployeeRequest, CreatePayrollRunRequest, Employee, PayPayrollRunRequest, PayrollRun,
        PayrollRunDetail, PayrollRunLine, PayrollSummary, UpdateEmployeeRequest,
    },
    rbac::service::RbacService,
};

pub struct ComputedPayrollLine {
    pub gross_pay: Decimal,
    pub bonus: Decimal,
    pub employee_tax: Decimal,
    pub other_deductions: Decimal,
    pub net_pay: Decimal,
    pub employer_tax: Decimal,
}

/// Computes deterministic gross-to-net employee payroll & employer payroll tax.
pub fn compute_payroll_line(
    base_gross: Decimal,
    bonus: Decimal,
    tax_rate_percent: Decimal,
    other_deductions: Decimal,
    employer_tax_rate_percent: Decimal,
    decimal_places: u32,
) -> Result<ComputedPayrollLine, AppError> {
    if base_gross < Decimal::ZERO || bonus < Decimal::ZERO || other_deductions < Decimal::ZERO {
        return Err(AppError::Validation(
            "Payroll pay, bonus, and deductions cannot be negative".into(),
        ));
    }
    let total_earnings = (base_gross + bonus).round_dp(decimal_places);
    let hundred = Decimal::new(100, 0);
    let employee_tax = (total_earnings * tax_rate_percent / hundred).round_dp(decimal_places);
    let employer_tax =
        (total_earnings * employer_tax_rate_percent / hundred).round_dp(decimal_places);
    let net_pay = total_earnings - employee_tax - other_deductions;
    if net_pay < Decimal::ZERO {
        return Err(AppError::Validation(
            "Taxes and deductions exceed gross earnings, resulting in negative net pay".into(),
        ));
    }
    Ok(ComputedPayrollLine {
        gross_pay: base_gross.round_dp(decimal_places),
        bonus: bonus.round_dp(decimal_places),
        employee_tax,
        other_deductions: other_deductions.round_dp(decimal_places),
        net_pay,
        employer_tax,
    })
}

pub struct PayrollService;

impl PayrollService {
    async fn next_run_number_tx(
        tx: &mut Transaction<'_, Postgres>,
        org_id: Uuid,
        year: i32,
    ) -> Result<String, AppError> {
        let count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM payroll_runs WHERE organization_id = $1")
                .bind(org_id)
                .fetch_one(&mut **tx)
                .await?;
        Ok(format!("PR-{}-{:05}", year, count + 1))
    }

    pub async fn list_employees(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        status: Option<&str>,
    ) -> Result<Vec<Employee>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "payroll:read").await?;
        let rows = sqlx::query_as::<_, Employee>(
            r#"
            SELECT id, tenant_id, organization_id, employee_code, full_name, email,
                   department, job_title, pay_frequency, currency_code, base_salary,
                   tax_rate_percent, deduction_amount, employer_tax_rate_percent,
                   expense_account_id, status, hired_at, created_by, created_at, updated_at
            FROM employees
            WHERE tenant_id = $1 AND organization_id = $2
              AND ($3::text IS NULL OR status = $3)
            ORDER BY employee_code ASC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(status)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }

    pub async fn create_employee(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: CreateEmployeeRequest,
    ) -> Result<Employee, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "payroll:manage").await?;
        let code = req.employee_code.trim().to_string();
        let name = req.full_name.trim().to_string();
        if code.is_empty() || name.is_empty() {
            return Err(AppError::Validation(
                "employee_code and full_name are required".into(),
            ));
        }

        let freq = req
            .pay_frequency
            .as_deref()
            .unwrap_or("monthly")
            .trim()
            .to_ascii_lowercase();
        if !matches!(
            freq.as_str(),
            "weekly" | "biweekly" | "semimonthly" | "monthly"
        ) {
            return Err(AppError::Validation(
                "pay_frequency must be weekly, biweekly, semimonthly, or monthly".into(),
            ));
        }

        let mut tx = pool.begin().await?;
        let fn_currency: String = sqlx::query_scalar(
            "SELECT functional_currency FROM organizations WHERE id = $1 AND tenant_id = $2",
        )
        .bind(org_id)
        .bind(ctx.tenant_id)
        .fetch_one(&mut *tx)
        .await?;
        let currency = req
            .currency_code
            .unwrap_or(fn_currency)
            .trim()
            .to_ascii_uppercase();

        let exp_acc = resolve_org_account_codes_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            req.expense_account_id,
            &["6010", "6000"],
            "payroll expense",
        )
        .await?;

        let emp = sqlx::query_as::<_, Employee>(
            r#"
            INSERT INTO employees (
                tenant_id, organization_id, employee_code, full_name, email, department,
                job_title, pay_frequency, currency_code, base_salary, tax_rate_percent,
                deduction_amount, employer_tax_rate_percent, expense_account_id, hired_at, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16)
            RETURNING id, tenant_id, organization_id, employee_code, full_name, email,
                      department, job_title, pay_frequency, currency_code, base_salary,
                      tax_rate_percent, deduction_amount, employer_tax_rate_percent,
                      expense_account_id, status, hired_at, created_by, created_at, updated_at
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&code)
        .bind(&name)
        .bind(req.email.as_deref())
        .bind(req.department.as_deref().unwrap_or(""))
        .bind(req.job_title.as_deref().unwrap_or(""))
        .bind(&freq)
        .bind(&currency)
        .bind(req.base_salary)
        .bind(req.tax_rate_percent.unwrap_or_else(|| Decimal::new(20, 0)))
        .bind(req.deduction_amount.unwrap_or(Decimal::ZERO))
        .bind(
            req.employer_tax_rate_percent
                .unwrap_or_else(|| Decimal::new(765, 2)),
        )
        .bind(exp_acc)
        .bind(req.hired_at)
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "payroll.employee_create",
                resource_type: "employee",
                resource_id: Some(emp.id),
                previous_values: None,
                new_values: Some(
                    json!({ "employee_code": emp.employee_code, "full_name": emp.full_name }),
                ),
            },
        )
        .await?;

        tx.commit().await?;
        Ok(emp)
    }

    pub async fn update_employee(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        employee_id: Uuid,
        req: UpdateEmployeeRequest,
    ) -> Result<Employee, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "payroll:manage").await?;
        let updated = sqlx::query_as::<_, Employee>(
            r#"
            UPDATE employees
            SET full_name = COALESCE($1, full_name),
                email = COALESCE($2, email),
                department = COALESCE($3, department),
                job_title = COALESCE($4, job_title),
                pay_frequency = COALESCE($5, pay_frequency),
                base_salary = COALESCE($6, base_salary),
                tax_rate_percent = COALESCE($7, tax_rate_percent),
                deduction_amount = COALESCE($8, deduction_amount),
                employer_tax_rate_percent = COALESCE($9, employer_tax_rate_percent),
                status = COALESCE($10, status)
            WHERE id = $11 AND tenant_id = $12 AND organization_id = $13
            RETURNING id, tenant_id, organization_id, employee_code, full_name, email,
                      department, job_title, pay_frequency, currency_code, base_salary,
                      tax_rate_percent, deduction_amount, employer_tax_rate_percent,
                      expense_account_id, status, hired_at, created_by, created_at, updated_at
            "#,
        )
        .bind(req.full_name)
        .bind(req.email)
        .bind(req.department)
        .bind(req.job_title)
        .bind(req.pay_frequency)
        .bind(req.base_salary)
        .bind(req.tax_rate_percent)
        .bind(req.deduction_amount)
        .bind(req.employer_tax_rate_percent)
        .bind(req.status)
        .bind(employee_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Employee not found".into()))?;
        Ok(updated)
    }

    pub async fn list_runs(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
    ) -> Result<Vec<PayrollRun>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "payroll:read").await?;
        let rows = sqlx::query_as::<_, PayrollRun>(
            r#"
            SELECT id, tenant_id, organization_id, run_number, period_start, period_end, pay_date,
                   currency_code, status, total_gross, total_employee_taxes, total_deductions,
                   total_net, total_employer_taxes, expense_account_id, payable_account_id,
                   tax_liability_account_id, cash_account_id, accrual_journal_entry_id,
                   payment_journal_entry_id, notes, created_by, approved_by, approved_at,
                   paid_at, created_at, updated_at
            FROM payroll_runs
            WHERE tenant_id = $1 AND organization_id = $2
            ORDER BY pay_date DESC, created_at DESC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }

    pub async fn get_run(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        run_id: Uuid,
    ) -> Result<PayrollRunDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "payroll:read").await?;
        let run = sqlx::query_as::<_, PayrollRun>(
            r#"
            SELECT id, tenant_id, organization_id, run_number, period_start, period_end, pay_date,
                   currency_code, status, total_gross, total_employee_taxes, total_deductions,
                   total_net, total_employer_taxes, expense_account_id, payable_account_id,
                   tax_liability_account_id, cash_account_id, accrual_journal_entry_id,
                   payment_journal_entry_id, notes, created_by, approved_by, approved_at,
                   paid_at, created_at, updated_at
            FROM payroll_runs
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            "#,
        )
        .bind(run_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Payroll run not found".into()))?;

        let lines = sqlx::query_as::<_, PayrollRunLine>(
            r#"
            SELECT id, tenant_id, organization_id, payroll_run_id, employee_id,
                   employee_code, employee_name, gross_pay, bonus, employee_tax,
                   other_deductions, net_pay, employer_tax, created_at
            FROM payroll_run_lines
            WHERE payroll_run_id = $1
            ORDER BY employee_code ASC
            "#,
        )
        .bind(run_id)
        .fetch_all(pool)
        .await?;

        Ok(PayrollRunDetail { run, lines })
    }

    pub async fn create_run(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: CreatePayrollRunRequest,
    ) -> Result<PayrollRunDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "payroll:manage").await?;
        if req.period_end < req.period_start {
            return Err(AppError::Validation(
                "period_end must be on or after period_start".into(),
            ));
        }

        let mut tx = pool.begin().await?;
        let (fn_currency, dp): (String, i16) = sqlx::query_as(
            r#"
            SELECT o.functional_currency, c.decimal_places
            FROM organizations o
            JOIN currencies c ON c.code = o.functional_currency
            WHERE o.id = $1 AND o.tenant_id = $2
            "#,
        )
        .bind(org_id)
        .bind(ctx.tenant_id)
        .fetch_one(&mut *tx)
        .await?;

        let exp_acc = resolve_org_account_codes_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            req.expense_account_id,
            &["6010", "6000"],
            "payroll expense",
        )
        .await?;
        let payable_acc = resolve_org_account_codes_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            req.payable_account_id,
            &["2100", "2010"],
            "salaries payable",
        )
        .await?;
        let tax_acc = resolve_org_account_codes_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            req.tax_liability_account_id,
            &["2200", "2100"],
            "payroll tax liability",
        )
        .await?;

        let active_emps = sqlx::query_as::<_, Employee>(
            r#"
            SELECT id, tenant_id, organization_id, employee_code, full_name, email,
                   department, job_title, pay_frequency, currency_code, base_salary,
                   tax_rate_percent, deduction_amount, employer_tax_rate_percent,
                   expense_account_id, status, hired_at, created_by, created_at, updated_at
            FROM employees
            WHERE tenant_id = $1 AND organization_id = $2 AND status = 'active'
              AND ($3::text IS NULL OR pay_frequency = $3)
            ORDER BY employee_code ASC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(req.pay_frequency.as_deref())
        .fetch_all(&mut *tx)
        .await?;

        let mut selected_lines = Vec::new();
        if let Some(overrides) = &req.employees {
            for ov in overrides {
                let emp = active_emps
                    .iter()
                    .find(|e| e.id == ov.employee_id)
                    .ok_or_else(|| {
                        AppError::Validation(format!(
                            "Employee {} is not active or not in organization",
                            ov.employee_id
                        ))
                    })?;
                let computed = compute_payroll_line(
                    ov.gross_pay.unwrap_or(emp.base_salary),
                    ov.bonus.unwrap_or(Decimal::ZERO),
                    emp.tax_rate_percent,
                    ov.other_deductions.unwrap_or(emp.deduction_amount),
                    emp.employer_tax_rate_percent,
                    dp as u32,
                )?;
                selected_lines.push((emp.clone(), computed));
            }
        } else {
            for emp in &active_emps {
                let computed = compute_payroll_line(
                    emp.base_salary,
                    Decimal::ZERO,
                    emp.tax_rate_percent,
                    emp.deduction_amount,
                    emp.employer_tax_rate_percent,
                    dp as u32,
                )?;
                selected_lines.push((emp.clone(), computed));
            }
        }

        if selected_lines.is_empty() {
            return Err(AppError::Validation(
                "No active employees found to include in payroll run".into(),
            ));
        }

        let total_gross: Decimal = selected_lines
            .iter()
            .map(|(_, c)| c.gross_pay + c.bonus)
            .sum();
        let total_employee_taxes: Decimal =
            selected_lines.iter().map(|(_, c)| c.employee_tax).sum();
        let total_deductions: Decimal =
            selected_lines.iter().map(|(_, c)| c.other_deductions).sum();
        let total_net: Decimal = selected_lines.iter().map(|(_, c)| c.net_pay).sum();
        let total_employer_taxes: Decimal =
            selected_lines.iter().map(|(_, c)| c.employer_tax).sum();

        let run_num = Self::next_run_number_tx(&mut tx, org_id, req.pay_date.year()).await?;
        let run = sqlx::query_as::<_, PayrollRun>(
            r#"
            INSERT INTO payroll_runs (
                tenant_id, organization_id, run_number, period_start, period_end, pay_date,
                currency_code, status, total_gross, total_employee_taxes, total_deductions,
                total_net, total_employer_taxes, expense_account_id, payable_account_id,
                tax_liability_account_id, notes, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, 'draft', $8, $9, $10, $11, $12, $13, $14, $15, $16, $17)
            RETURNING id, tenant_id, organization_id, run_number, period_start, period_end, pay_date,
                      currency_code, status, total_gross, total_employee_taxes, total_deductions,
                      total_net, total_employer_taxes, expense_account_id, payable_account_id,
                      tax_liability_account_id, cash_account_id, accrual_journal_entry_id,
                      payment_journal_entry_id, notes, created_by, approved_by, approved_at,
                      paid_at, created_at, updated_at
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&run_num)
        .bind(req.period_start)
        .bind(req.period_end)
        .bind(req.pay_date)
        .bind(&fn_currency)
        .bind(total_gross)
        .bind(total_employee_taxes)
        .bind(total_deductions)
        .bind(total_net)
        .bind(total_employer_taxes)
        .bind(exp_acc)
        .bind(payable_acc)
        .bind(tax_acc)
        .bind(req.notes.as_deref().unwrap_or(""))
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        for (emp, c) in &selected_lines {
            sqlx::query(
                r#"
                INSERT INTO payroll_run_lines (
                    tenant_id, organization_id, payroll_run_id, employee_id,
                    employee_code, employee_name, gross_pay, bonus, employee_tax,
                    other_deductions, net_pay, employer_tax
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
                "#,
            )
            .bind(ctx.tenant_id)
            .bind(org_id)
            .bind(run.id)
            .bind(emp.id)
            .bind(&emp.employee_code)
            .bind(&emp.full_name)
            .bind(c.gross_pay)
            .bind(c.bonus)
            .bind(c.employee_tax)
            .bind(c.other_deductions)
            .bind(c.net_pay)
            .bind(c.employer_tax)
            .execute(&mut *tx)
            .await?;
        }

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "payroll.run_create",
                resource_type: "payroll_run",
                resource_id: Some(run.id),
                previous_values: None,
                new_values: Some(json!({ "run_number": run.run_number, "total_gross": total_gross, "total_net": total_net })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::get_run(pool, ctx, org_id, run.id).await
    }

    /// Approves a draft payroll run and posts the accrual double-entry journal:
    ///   Debit:  Payroll Expense            = total_gross + total_employer_taxes
    ///   Credit: Salaries Payable           = total_net
    ///   Credit: Payroll Tax / Withholdings = total_employee_taxes + total_deductions + total_employer_taxes
    pub async fn approve_run(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        run_id: Uuid,
    ) -> Result<PayrollRunDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "payroll:approve").await?;
        let mut tx = pool.begin().await?;
        let run = sqlx::query_as::<_, PayrollRun>(
            r#"
            SELECT id, tenant_id, organization_id, run_number, period_start, period_end, pay_date,
                   currency_code, status, total_gross, total_employee_taxes, total_deductions,
                   total_net, total_employer_taxes, expense_account_id, payable_account_id,
                   tax_liability_account_id, cash_account_id, accrual_journal_entry_id,
                   payment_journal_entry_id, notes, created_by, approved_by, approved_at,
                   paid_at, created_at, updated_at
            FROM payroll_runs
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            FOR UPDATE
            "#,
        )
        .bind(run_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::NotFound("Payroll run not found".into()))?;

        if run.status != "draft" {
            return Err(AppError::Conflict(format!(
                "Only draft payroll runs can be approved (current status '{}')",
                run.status
            )));
        }

        let exp_acc = resolve_org_account_codes_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            run.expense_account_id,
            &["6010", "6000"],
            "payroll expense",
        )
        .await?;
        let payable_acc = resolve_org_account_codes_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            run.payable_account_id,
            &["2100", "2010"],
            "salaries payable",
        )
        .await?;
        let tax_acc = resolve_org_account_codes_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            run.tax_liability_account_id,
            &["2200", "2100"],
            "payroll tax liability",
        )
        .await?;

        let total_expense = run.total_gross + run.total_employer_taxes;
        let total_taxes_withheld =
            run.total_employee_taxes + run.total_deductions + run.total_employer_taxes;

        let mut lines = vec![JournalLineInput {
            account_id: exp_acc,
            description: Some(format!("{} Gross Wages & Employer Taxes", run.run_number)),
            debit_amount: total_expense,
            credit_amount: Decimal::ZERO,
        }];
        if run.total_net > Decimal::ZERO {
            lines.push(JournalLineInput {
                account_id: payable_acc,
                description: Some(format!("{} Net Salaries Payable", run.run_number)),
                debit_amount: Decimal::ZERO,
                credit_amount: run.total_net,
            });
        }
        if total_taxes_withheld > Decimal::ZERO {
            lines.push(JournalLineInput {
                account_id: tax_acc,
                description: Some(format!(
                    "{} Payroll Taxes & Deductions Payable",
                    run.run_number
                )),
                debit_amount: Decimal::ZERO,
                credit_amount: total_taxes_withheld,
            });
        }

        let je_id = JournalService::post_system_journal_tx(
            &mut tx,
            ctx,
            org_id,
            SystemJournalParams {
                transaction_date: run.period_end,
                posting_date: run.pay_date,
                currency_code: run.currency_code.clone(),
                exchange_rate: Decimal::ONE,
                exchange_rate_date: Some(run.pay_date),
                exchange_rate_source: "functional".into(),
                reference_number: Some(run.run_number.clone()),
                description: format!(
                    "Payroll accrual {} ({} to {})",
                    run.run_number, run.period_start, run.period_end
                ),
                source_type: "payroll_accrual".into(),
                source_id: run.id,
                lines,
            },
        )
        .await?;

        sqlx::query(
            r#"
            UPDATE payroll_runs
            SET status = 'approved', accrual_journal_entry_id = $1, approved_by = $2, approved_at = NOW()
            WHERE id = $3
            "#,
        )
        .bind(je_id)
        .bind(ctx.user_id)
        .bind(run.id)
        .execute(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "payroll.run_approve",
                resource_type: "payroll_run",
                resource_id: Some(run.id),
                previous_values: Some(json!({ "status": "draft" })),
                new_values: Some(
                    json!({ "status": "approved", "accrual_journal_entry_id": je_id }),
                ),
            },
        )
        .await?;

        tx.commit().await?;
        Self::get_run(pool, ctx, org_id, run.id).await
    }

    /// Disburses net pay for an approved payroll run:
    ///   Debit:  Salaries Payable = total_net
    ///   Credit: Cash / Bank      = total_net
    pub async fn pay_run(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        run_id: Uuid,
        req: PayPayrollRunRequest,
    ) -> Result<PayrollRunDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "payroll:pay").await?;
        let mut tx = pool.begin().await?;
        let run = sqlx::query_as::<_, PayrollRun>(
            r#"
            SELECT id, tenant_id, organization_id, run_number, period_start, period_end, pay_date,
                   currency_code, status, total_gross, total_employee_taxes, total_deductions,
                   total_net, total_employer_taxes, expense_account_id, payable_account_id,
                   tax_liability_account_id, cash_account_id, accrual_journal_entry_id,
                   payment_journal_entry_id, notes, created_by, approved_by, approved_at,
                   paid_at, created_at, updated_at
            FROM payroll_runs
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            FOR UPDATE
            "#,
        )
        .bind(run_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::NotFound("Payroll run not found".into()))?;

        if run.status != "approved" {
            return Err(AppError::Conflict(format!(
                "Only approved payroll runs can be paid (current status '{}')",
                run.status
            )));
        }

        let cash_acc = resolve_org_account_codes_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            req.cash_account_id,
            &["1010"],
            "cash",
        )
        .await?;
        let payable_acc = resolve_org_account_codes_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            run.payable_account_id,
            &["2100", "2010"],
            "salaries payable",
        )
        .await?;

        let pay_date = req.payment_date.unwrap_or(run.pay_date);
        let je_id = if run.total_net > Decimal::ZERO {
            Some(
                JournalService::post_system_journal_tx(
                    &mut tx,
                    ctx,
                    org_id,
                    SystemJournalParams {
                        transaction_date: pay_date,
                        posting_date: pay_date,
                        currency_code: run.currency_code.clone(),
                        exchange_rate: Decimal::ONE,
                        exchange_rate_date: Some(pay_date),
                        exchange_rate_source: "functional".into(),
                        reference_number: Some(format!("{}-PAY", run.run_number)),
                        description: format!("Payroll net disbursement {}", run.run_number),
                        source_type: "payroll_payment".into(),
                        source_id: run.id,
                        lines: vec![
                            JournalLineInput {
                                account_id: payable_acc,
                                description: Some(format!(
                                    "{} Clear Salaries Payable",
                                    run.run_number
                                )),
                                debit_amount: run.total_net,
                                credit_amount: Decimal::ZERO,
                            },
                            JournalLineInput {
                                account_id: cash_acc,
                                description: Some(format!(
                                    "{} Payroll Cash Disbursement",
                                    run.run_number
                                )),
                                debit_amount: Decimal::ZERO,
                                credit_amount: run.total_net,
                            },
                        ],
                    },
                )
                .await?,
            )
        } else {
            None
        };

        sqlx::query(
            r#"
            UPDATE payroll_runs
            SET status = 'paid', cash_account_id = $1, payment_journal_entry_id = $2, paid_at = NOW()
            WHERE id = $3
            "#,
        )
        .bind(cash_acc)
        .bind(je_id)
        .bind(run.id)
        .execute(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "payroll.run_pay",
                resource_type: "payroll_run",
                resource_id: Some(run.id),
                previous_values: Some(json!({ "status": "approved" })),
                new_values: Some(json!({ "status": "paid", "payment_journal_entry_id": je_id })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::get_run(pool, ctx, org_id, run.id).await
    }

    pub async fn cancel_run(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        run_id: Uuid,
    ) -> Result<PayrollRunDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "payroll:approve").await?;
        let mut tx = pool.begin().await?;
        let run = sqlx::query_as::<_, PayrollRun>(
            r#"
            SELECT id, tenant_id, organization_id, run_number, period_start, period_end, pay_date,
                   currency_code, status, total_gross, total_employee_taxes, total_deductions,
                   total_net, total_employer_taxes, expense_account_id, payable_account_id,
                   tax_liability_account_id, cash_account_id, accrual_journal_entry_id,
                   payment_journal_entry_id, notes, created_by, approved_by, approved_at,
                   paid_at, created_at, updated_at
            FROM payroll_runs
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            FOR UPDATE
            "#,
        )
        .bind(run_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::NotFound("Payroll run not found".into()))?;

        if run.status == "paid" {
            return Err(AppError::Conflict(
                "Paid payroll runs cannot be cancelled; record a corrective journal instead".into(),
            ));
        }
        if run.status == "cancelled" {
            return Err(AppError::Conflict(
                "Payroll run is already cancelled".into(),
            ));
        }

        if let Some(accrual_je) = run.accrual_journal_entry_id {
            JournalService::reverse_tx(
                &mut tx,
                ctx,
                org_id,
                accrual_je,
                ReverseJournalRequest {
                    reversal_date: Some(Utc::now().date_naive()),
                    reason: Some(format!("Cancelled payroll run {}", run.run_number)),
                },
            )
            .await?;
        }

        sqlx::query("UPDATE payroll_runs SET status = 'cancelled' WHERE id = $1")
            .bind(run.id)
            .execute(&mut *tx)
            .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "payroll.run_cancel",
                resource_type: "payroll_run",
                resource_id: Some(run.id),
                previous_values: Some(json!({ "status": run.status })),
                new_values: Some(json!({ "status": "cancelled" })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::get_run(pool, ctx, org_id, run.id).await
    }

    /// Computes organization-level payroll KPIs on the backend using exact decimal arithmetic.
    pub async fn get_summary(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
    ) -> Result<PayrollSummary, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "payroll:read").await?;

        let (active_employees_count, total_monthly_base_salary): (i64, Decimal) = sqlx::query_as(
            r#"
            SELECT COUNT(*), COALESCE(SUM(base_salary), 0)
            FROM employees
            WHERE tenant_id = $1 AND organization_id = $2 AND status = 'active'
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_one(pool)
        .await?;

        let (total_net_runs, paid_runs_count): (Decimal, i64) = sqlx::query_as(
            r#"
            SELECT
                COALESCE(SUM(total_net) FILTER (WHERE status <> 'cancelled'), 0),
                COUNT(*) FILTER (WHERE status = 'paid')
            FROM payroll_runs
            WHERE tenant_id = $1 AND organization_id = $2
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_one(pool)
        .await?;

        Ok(PayrollSummary {
            active_employees_count,
            total_monthly_base_salary,
            total_net_runs,
            paid_runs_count,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calculates_gross_to_net_and_employer_tax_exactly() {
        let res = compute_payroll_line(
            Decimal::new(500000, 2), // 5000.00
            Decimal::new(50000, 2),  // 500.00 bonus -> 5500.00
            Decimal::new(20, 0),     // 20% income tax -> 1100.00
            Decimal::new(15000, 2),  // 150.00 benefits deduction
            Decimal::new(765, 2),    // 7.65% employer payroll tax -> 420.75
            2,
        )
        .unwrap();

        assert_eq!(res.employee_tax, Decimal::new(110000, 2));
        assert_eq!(res.net_pay, Decimal::new(425000, 2)); // 5500 - 1100 - 150 = 4250.00
        assert_eq!(res.employer_tax, Decimal::new(42075, 2));
        // Double-entry balance: (5500 + 420.75) == 4250.00 + (1100 + 150 + 420.75)
        assert_eq!(
            res.gross_pay + res.bonus + res.employer_tax,
            res.net_pay + res.employee_tax + res.other_deductions + res.employer_tax
        );
    }
}
