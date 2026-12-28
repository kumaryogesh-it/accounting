use chrono::{Duration, Months, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use crate::common::{billing::resolve_org_account_tx, context::AuthContext, error::AppError};
use crate::modules::{
    accounts_payable::{
        model::{BillLineInput, CreateBillRequest},
        service::AccountsPayableService,
    },
    accounts_receivable::{
        model::{CreateInvoiceRequest, InvoiceLineInput},
        service::AccountsReceivableService,
    },
    audit::{model::AuditEvent, service::AuditService},
    journal_entries::{
        model::{CreateJournalRequest, JournalLineInput},
        service::{validate_double_entry_lines, JournalService},
    },
    rbac::service::RbacService,
};

use super::model::{
    CreateRecurringJournalRequest, CreateRecurringTemplateRequest, RecurringGeneratedDoc,
    RecurringJournal, RecurringJournalLineInput, RecurringTemplate, RecurringTemplateLine,
    RunDueTemplatesResult,
};

pub struct RecurringService;

/// Deterministically advances a recurring schedule date by one interval.
pub fn advance_schedule_date(date: NaiveDate, frequency: &str) -> Result<NaiveDate, AppError> {
    match frequency {
        "weekly" => Ok(date + Duration::days(7)),
        "biweekly" => Ok(date + Duration::days(14)),
        "monthly" => date
            .checked_add_months(Months::new(1))
            .ok_or_else(|| AppError::Internal("Date overflow advancing monthly schedule".into())),
        "quarterly" => date
            .checked_add_months(Months::new(3))
            .ok_or_else(|| AppError::Internal("Date overflow advancing quarterly schedule".into())),
        "yearly" => date
            .checked_add_months(Months::new(12))
            .ok_or_else(|| AppError::Internal("Date overflow advancing yearly schedule".into())),
        other => Err(AppError::Validation(format!(
            "Invalid recurring frequency '{}'",
            other
        ))),
    }
}

impl RecurringService {
    pub async fn list_templates(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        template_type: Option<&str>,
    ) -> Result<Vec<RecurringTemplate>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "recurring:read").await?;
        let rows = sqlx::query_as::<_, RecurringTemplate>(
            r#"
            SELECT rt.id, rt.tenant_id, rt.organization_id, rt.name, rt.template_type,
                   rt.customer_id, rt.supplier_id,
                   COALESCE(c.name, s.name, '') AS party_name,
                   rt.frequency, rt.start_date, rt.next_run_date, rt.end_date,
                   rt.auto_approve, rt.currency_code, rt.notes, rt.lines_json,
                   rt.is_active, rt.runs_count, rt.last_run_at, rt.created_at, rt.updated_at
            FROM recurring_templates rt
            LEFT JOIN customers c ON c.id = rt.customer_id
            LEFT JOIN suppliers s ON s.id = rt.supplier_id
            WHERE rt.tenant_id = $1 AND rt.organization_id = $2
              AND ($3::text IS NULL OR rt.template_type = $3)
            ORDER BY rt.is_active DESC, rt.next_run_date ASC, rt.created_at DESC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(template_type)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }

    pub async fn create_template(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: CreateRecurringTemplateRequest,
    ) -> Result<RecurringTemplate, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "recurring:manage").await?;

        let name = req.name.trim();
        if name.len() < 2 {
            return Err(AppError::Validation(
                "Template name must be at least 2 characters".into(),
            ));
        }
        let ttype = req.template_type.trim();
        if !matches!(ttype, "invoice" | "bill") {
            return Err(AppError::Validation(
                "template_type must be 'invoice' or 'bill'".into(),
            ));
        }
        let freq = req.frequency.trim();
        let _ = advance_schedule_date(req.start_date, freq)?;

        if let Some(end_d) = req.end_date {
            if end_d < req.start_date {
                return Err(AppError::Validation(
                    "end_date cannot be before start_date".into(),
                ));
            }
        }
        if req.lines.is_empty() {
            return Err(AppError::Validation(
                "At least one template line item is required".into(),
            ));
        }

        if ttype == "invoice" {
            let cid = req.customer_id.ok_or_else(|| {
                AppError::Validation("customer_id is required for invoice template".into())
            })?;
            AccountsReceivableService::get_customer(pool, ctx, org_id, cid).await?;
        } else {
            let sid = req.supplier_id.ok_or_else(|| {
                AppError::Validation("supplier_id is required for bill template".into())
            })?;
            AccountsPayableService::get_supplier(pool, ctx, org_id, sid).await?;
        }

        let mut tx = pool.begin().await?;
        for l in &req.lines {
            if l.description.trim().is_empty()
                || l.quantity <= Decimal::ZERO
                || l.unit_price < Decimal::ZERO
            {
                return Err(AppError::Validation(
                    "Each line must have description, positive quantity, and non-negative price"
                        .into(),
                ));
            }
            resolve_org_account_tx(
                &mut tx,
                ctx.tenant_id,
                org_id,
                Some(l.account_id),
                if ttype == "invoice" { "4010" } else { "6030" },
                if ttype == "invoice" {
                    "Revenue"
                } else {
                    "Expense"
                },
            )
            .await?;
        }

        let lines_json = serde_json::to_value(&req.lines)
            .map_err(|e| AppError::Internal(format!("Serialization error: {}", e)))?;

        let id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO recurring_templates (
                tenant_id, organization_id, name, template_type, customer_id, supplier_id,
                frequency, start_date, next_run_date, end_date, auto_approve,
                currency_code, notes, lines_json, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $8, $9, $10, $11, $12, $13, $14)
            RETURNING id
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(name)
        .bind(ttype)
        .bind(if ttype == "invoice" {
            req.customer_id
        } else {
            None
        })
        .bind(if ttype == "bill" {
            req.supplier_id
        } else {
            None
        })
        .bind(freq)
        .bind(req.start_date)
        .bind(req.end_date)
        .bind(req.auto_approve.unwrap_or(false))
        .bind(
            req.currency_code
                .as_deref()
                .map(|c| c.trim().to_uppercase()),
        )
        .bind(req.notes.as_deref().unwrap_or("").trim())
        .bind(&lines_json)
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "recurring_template.created",
                resource_type: "recurring_template",
                resource_id: Some(id),
                previous_values: None,
                new_values: Some(json!({ "name": name, "type": ttype, "frequency": freq })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::get_template(pool, ctx.tenant_id, org_id, id).await
    }

    pub async fn toggle_template(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        template_id: Uuid,
        is_active: bool,
    ) -> Result<RecurringTemplate, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "recurring:manage").await?;
        let updated: Option<Uuid> = sqlx::query_scalar(
            "UPDATE recurring_templates SET is_active = $4 WHERE id = $1 AND tenant_id = $2 AND organization_id = $3 RETURNING id",
        )
        .bind(template_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(is_active)
        .fetch_optional(pool)
        .await?;
        if updated.is_none() {
            return Err(AppError::NotFound("Recurring template not found".into()));
        }
        Self::get_template(pool, ctx.tenant_id, org_id, template_id).await
    }

    pub async fn delete_template(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        template_id: Uuid,
    ) -> Result<(), AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "recurring:manage").await?;
        let res = sqlx::query(
            "DELETE FROM recurring_templates WHERE id = $1 AND tenant_id = $2 AND organization_id = $3",
        )
        .bind(template_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .execute(pool)
        .await?;
        if res.rows_affected() == 0 {
            return Err(AppError::NotFound("Recurring template not found".into()));
        }
        Ok(())
    }

    /// Evaluates all active due recurring templates (`next_run_date <= as_of`), generates draft
    /// (or approved if `auto_approve`) invoices and bills, and advances `next_run_date`.
    pub async fn run_due_templates(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        as_of_date: Option<NaiveDate>,
    ) -> Result<RunDueTemplatesResult, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "recurring:manage").await?;
        let as_of = as_of_date.unwrap_or_else(|| Utc::now().date_naive());

        let due = sqlx::query_as::<_, RecurringTemplate>(
            r#"
            SELECT rt.id, rt.tenant_id, rt.organization_id, rt.name, rt.template_type,
                   rt.customer_id, rt.supplier_id,
                   COALESCE(c.name, s.name, '') AS party_name,
                   rt.frequency, rt.start_date, rt.next_run_date, rt.end_date,
                   rt.auto_approve, rt.currency_code, rt.notes, rt.lines_json,
                   rt.is_active, rt.runs_count, rt.last_run_at, rt.created_at, rt.updated_at
            FROM recurring_templates rt
            LEFT JOIN customers c ON c.id = rt.customer_id
            LEFT JOIN suppliers s ON s.id = rt.supplier_id
            WHERE rt.tenant_id = $1 AND rt.organization_id = $2
              AND rt.is_active = TRUE
              AND rt.next_run_date <= $3
              AND (rt.end_date IS NULL OR rt.next_run_date <= rt.end_date)
            ORDER BY rt.next_run_date ASC, rt.created_at ASC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(as_of)
        .fetch_all(pool)
        .await?;

        let mut generated = Vec::new();
        for tpl in due {
            let parsed_lines: Vec<RecurringTemplateLine> =
                serde_json::from_value(tpl.lines_json.clone()).map_err(|e| {
                    AppError::Internal(format!("Invalid recurring template lines: {}", e))
                })?;

            let run_date = tpl.next_run_date;
            if tpl.template_type == "invoice" {
                let cid = tpl.customer_id.ok_or_else(|| {
                    AppError::Internal("Recurring invoice missing customer_id".into())
                })?;
                let inv_lines = parsed_lines
                    .iter()
                    .map(|l| InvoiceLineInput {
                        description: l.description.clone(),
                        quantity: l.quantity,
                        unit_price: l.unit_price,
                        tax_rate: l.tax_rate,
                        tax_code_id: l.tax_code_id,
                        inventory_item_id: l.inventory_item_id,
                        revenue_account_id: l.account_id,
                    })
                    .collect();
                let mut detail = AccountsReceivableService::create_invoice(
                    pool,
                    ctx,
                    org_id,
                    CreateInvoiceRequest {
                        customer_id: cid,
                        issue_date: run_date,
                        due_date: None,
                        currency_code: tpl.currency_code.clone(),
                        exchange_rate: None,
                        reference_number: Some(format!("REC: {}", tpl.name)),
                        notes: Some(if tpl.notes.is_empty() {
                            format!("Generated from recurring schedule '{}'", tpl.name)
                        } else {
                            tpl.notes.clone()
                        }),
                        receivable_account_id: None,
                        lines: inv_lines,
                    },
                )
                .await?;
                if tpl.auto_approve {
                    detail = AccountsReceivableService::approve_invoice(
                        pool,
                        ctx,
                        org_id,
                        detail.invoice.id,
                    )
                    .await?;
                }
                generated.push(RecurringGeneratedDoc {
                    template_id: tpl.id,
                    template_name: tpl.name.clone(),
                    document_type: "invoice".to_string(),
                    document_id: detail.invoice.id,
                    document_number: detail.invoice.invoice_number,
                    status: detail.invoice.status,
                    total_amount: detail.invoice.total_amount,
                });
            } else {
                let sid = tpl.supplier_id.ok_or_else(|| {
                    AppError::Internal("Recurring bill missing supplier_id".into())
                })?;
                let bill_lines = parsed_lines
                    .iter()
                    .map(|l| BillLineInput {
                        description: l.description.clone(),
                        quantity: l.quantity,
                        unit_price: l.unit_price,
                        tax_rate: l.tax_rate,
                        tax_code_id: l.tax_code_id,
                        inventory_item_id: l.inventory_item_id,
                        expense_account_id: l.account_id,
                    })
                    .collect();
                let mut detail = AccountsPayableService::create_bill(
                    pool,
                    ctx,
                    org_id,
                    CreateBillRequest {
                        supplier_id: sid,
                        supplier_invoice_number: Some(format!("REC-{}", run_date)),
                        issue_date: run_date,
                        due_date: None,
                        currency_code: tpl.currency_code.clone(),
                        exchange_rate: None,
                        notes: Some(if tpl.notes.is_empty() {
                            format!("Generated from recurring schedule '{}'", tpl.name)
                        } else {
                            tpl.notes.clone()
                        }),
                        payable_account_id: None,
                        lines: bill_lines,
                    },
                )
                .await?;
                if tpl.auto_approve {
                    detail =
                        AccountsPayableService::approve_bill(pool, ctx, org_id, detail.bill.id)
                            .await?;
                }
                generated.push(RecurringGeneratedDoc {
                    template_id: tpl.id,
                    template_name: tpl.name.clone(),
                    document_type: "bill".to_string(),
                    document_id: detail.bill.id,
                    document_number: detail.bill.bill_number,
                    status: detail.bill.status,
                    total_amount: detail.bill.total_amount,
                });
            }

            let next_date = advance_schedule_date(run_date, &tpl.frequency)?;
            let still_active = tpl.end_date.map(|ed| next_date <= ed).unwrap_or(true);
            sqlx::query(
                r#"
                UPDATE recurring_templates
                SET next_run_date = $4, is_active = $5, runs_count = runs_count + 1, last_run_at = NOW()
                WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
                "#,
            )
            .bind(tpl.id)
            .bind(ctx.tenant_id)
            .bind(org_id)
            .bind(next_date)
            .bind(still_active)
            .execute(pool)
            .await?;
        }

        Ok(RunDueTemplatesResult {
            as_of_date: as_of,
            generated_count: generated.len(),
            generated,
        })
    }

    pub async fn list_recurring_journals(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
    ) -> Result<Vec<RecurringJournal>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "recurring:read").await?;
        let rows = sqlx::query_as::<_, RecurringJournal>(
            r#"
            SELECT id, tenant_id, organization_id, name, frequency, start_date, next_run_date,
                   end_date, auto_post, currency_code, reference_prefix, description, lines_json,
                   is_active, runs_count, last_run_at, created_at, updated_at
            FROM recurring_journals
            WHERE tenant_id = $1 AND organization_id = $2
            ORDER BY is_active DESC, next_run_date ASC, created_at DESC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }

    pub async fn create_recurring_journal(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: CreateRecurringJournalRequest,
    ) -> Result<RecurringJournal, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "recurring:manage").await?;
        let name = req.name.trim();
        let freq = req.frequency.trim().to_lowercase();
        let _ = advance_schedule_date(req.start_date, &freq)?;
        if name.is_empty() || req.lines.len() < 2 {
            return Err(AppError::Validation(
                "Recurring journal requires a name and at least 2 balanced lines".into(),
            ));
        }
        let je_lines: Vec<JournalLineInput> = req
            .lines
            .iter()
            .map(|l| JournalLineInput {
                account_id: l.account_id,
                description: l.description.clone(),
                debit_amount: l.debit_amount,
                credit_amount: l.credit_amount,
            })
            .collect();
        validate_double_entry_lines(&je_lines, Decimal::ONE, 2)?;

        let mut tx = pool.begin().await?;
        for l in &req.lines {
            resolve_org_account_tx(
                &mut tx,
                ctx.tenant_id,
                org_id,
                Some(l.account_id),
                "",
                "Account",
            )
            .await?;
        }
        let lines_json = serde_json::to_value(&req.lines).unwrap_or_else(|_| json!([]));
        let row = sqlx::query_as::<_, RecurringJournal>(
            r#"
            INSERT INTO recurring_journals (
                tenant_id, organization_id, name, frequency, start_date, next_run_date,
                end_date, auto_post, currency_code, reference_prefix, description, lines_json, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $5, $6, $7, $8, $9, $10, $11, $12)
            RETURNING id, tenant_id, organization_id, name, frequency, start_date, next_run_date,
                      end_date, auto_post, currency_code, reference_prefix, description, lines_json,
                      is_active, runs_count, last_run_at, created_at, updated_at
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(name)
        .bind(&freq)
        .bind(req.start_date)
        .bind(req.end_date)
        .bind(req.auto_post.unwrap_or(false))
        .bind(req.currency_code.as_deref().map(|c| c.trim().to_uppercase()))
        .bind(req.reference_prefix.as_deref().unwrap_or("RJE").trim())
        .bind(req.description.trim())
        .bind(&lines_json)
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(row)
    }

    pub async fn run_due_recurring_journals(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        as_of_date: Option<NaiveDate>,
    ) -> Result<RunDueTemplatesResult, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "recurring:manage").await?;
        let as_of = as_of_date.unwrap_or_else(|| Utc::now().date_naive());
        let due = sqlx::query_as::<_, RecurringJournal>(
            r#"
            SELECT id, tenant_id, organization_id, name, frequency, start_date, next_run_date,
                   end_date, auto_post, currency_code, reference_prefix, description, lines_json,
                   is_active, runs_count, last_run_at, created_at, updated_at
            FROM recurring_journals
            WHERE tenant_id = $1 AND organization_id = $2
              AND is_active = TRUE
              AND next_run_date <= $3
              AND (end_date IS NULL OR next_run_date <= end_date)
            ORDER BY next_run_date ASC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(as_of)
        .fetch_all(pool)
        .await?;

        let mut generated = Vec::new();
        for tpl in due {
            let parsed: Vec<RecurringJournalLineInput> =
                serde_json::from_value(tpl.lines_json.clone()).map_err(|e| {
                    AppError::Internal(format!("Invalid recurring journal lines: {}", e))
                })?;
            let run_date = tpl.next_run_date;
            let detail = JournalService::create(
                pool,
                ctx,
                org_id,
                CreateJournalRequest {
                    transaction_date: run_date,
                    posting_date: Some(run_date),
                    period_id: None,
                    currency_code: tpl.currency_code.clone(),
                    exchange_rate: None,
                    reference_number: Some(format!("{}-{}", tpl.reference_prefix, run_date)),
                    description: format!("{} ({})", tpl.description, tpl.name),
                    lines: parsed
                        .iter()
                        .map(|l| JournalLineInput {
                            account_id: l.account_id,
                            description: l.description.clone(),
                            debit_amount: l.debit_amount,
                            credit_amount: l.credit_amount,
                        })
                        .collect(),
                },
            )
            .await?;

            let mut status = detail.entry.status.clone();
            if tpl.auto_post {
                let _ = JournalService::submit(pool, ctx, org_id, detail.entry.id).await;
                let _ = JournalService::approve(pool, ctx, org_id, detail.entry.id).await;
                let posted = JournalService::post(pool, ctx, org_id, detail.entry.id).await?;
                status = posted.entry.status;
            }

            let next_date = advance_schedule_date(run_date, &tpl.frequency)?;
            let still_active = tpl.end_date.map(|ed| next_date <= ed).unwrap_or(true);
            sqlx::query(
                "UPDATE recurring_journals SET next_run_date = $4, is_active = $5, runs_count = runs_count + 1, last_run_at = NOW() WHERE id = $1 AND tenant_id = $2 AND organization_id = $3",
            )
            .bind(tpl.id)
            .bind(ctx.tenant_id)
            .bind(org_id)
            .bind(next_date)
            .bind(still_active)
            .execute(pool)
            .await?;

            generated.push(RecurringGeneratedDoc {
                template_id: tpl.id,
                template_name: tpl.name.clone(),
                document_type: "journal".to_string(),
                document_id: detail.entry.id,
                document_number: detail.entry.journal_number,
                status,
                total_amount: detail.entry.total_debit,
            });
        }

        Ok(RunDueTemplatesResult {
            as_of_date: as_of,
            generated_count: generated.len(),
            generated,
        })
    }

    async fn get_template(
        pool: &PgPool,
        tenant_id: Uuid,
        org_id: Uuid,
        id: Uuid,
    ) -> Result<RecurringTemplate, AppError> {
        sqlx::query_as::<_, RecurringTemplate>(
            r#"
            SELECT rt.id, rt.tenant_id, rt.organization_id, rt.name, rt.template_type,
                   rt.customer_id, rt.supplier_id,
                   COALESCE(c.name, s.name, '') AS party_name,
                   rt.frequency, rt.start_date, rt.next_run_date, rt.end_date,
                   rt.auto_approve, rt.currency_code, rt.notes, rt.lines_json,
                   rt.is_active, rt.runs_count, rt.last_run_at, rt.created_at, rt.updated_at
            FROM recurring_templates rt
            LEFT JOIN customers c ON c.id = rt.customer_id
            LEFT JOIN suppliers s ON s.id = rt.supplier_id
            WHERE rt.id = $1 AND rt.tenant_id = $2 AND rt.organization_id = $3
            "#,
        )
        .bind(id)
        .bind(tenant_id)
        .bind(org_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Recurring template not found".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advances_monthly_quarterly_yearly_end_of_month_cleanly() {
        let jan31 = NaiveDate::from_ymd_opt(2026, 1, 31).unwrap();
        assert_eq!(
            advance_schedule_date(jan31, "monthly").unwrap(),
            NaiveDate::from_ymd_opt(2026, 2, 28).unwrap()
        );
        assert_eq!(
            advance_schedule_date(jan31, "quarterly").unwrap(),
            NaiveDate::from_ymd_opt(2026, 4, 30).unwrap()
        );
        assert_eq!(
            advance_schedule_date(jan31, "yearly").unwrap(),
            NaiveDate::from_ymd_opt(2027, 1, 31).unwrap()
        );
        assert_eq!(
            advance_schedule_date(jan31, "weekly").unwrap(),
            NaiveDate::from_ymd_opt(2026, 2, 7).unwrap()
        );
    }
}
