use std::collections::HashMap;

use chrono::{NaiveDate, Utc};
use rust_decimal::Decimal;
use serde_json::json;
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::common::{billing::resolve_org_account_codes_tx, context::AuthContext, error::AppError};
use crate::modules::{
    accounts_payable::{model::CreateSupplierRequest, service::AccountsPayableService},
    accounts_receivable::{model::CreateCustomerRequest, service::AccountsReceivableService},
    audit::{model::AuditEvent, service::AuditService},
    chart_of_accounts::{model::CreateAccountRequest, service::ChartOfAccountsService},
    inventory::{model::CreateInventoryItemRequest, service::InventoryService},
    journal_entries::{
        model::JournalLineInput,
        service::{JournalService, SystemJournalParams},
    },
    rbac::service::RbacService,
};

use super::model::{
    AssignJournalTagsRequest, BulkRecategorizeRequest, BulkRecategorizeResult,
    CreateReportingTagRequest, CreateTagValueInput, CsvImportRequest, ImportJobResult,
    ImportPreviewResult, ImportPreviewRow, JournalLineTagView, ModuleLock, ReportingTag,
    ReportingTagValue, ReportingTagWithValues, SetModuleLockRequest,
};

pub struct ControlsService;

impl ControlsService {
    // =========================================================================
    // Reporting Tags & Cost Centers
    // =========================================================================

    pub async fn list_tags(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
    ) -> Result<Vec<ReportingTagWithValues>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "tag:read").await?;

        let tags = sqlx::query_as::<_, ReportingTag>(
            r#"
            SELECT id, tenant_id, organization_id, name, description, is_mandatory,
                   is_active, created_at, updated_at
            FROM reporting_tags
            WHERE tenant_id = $1 AND organization_id = $2
            ORDER BY name ASC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;

        let values = sqlx::query_as::<_, ReportingTagValue>(
            r#"
            SELECT id, tenant_id, organization_id, tag_id, code, label, is_active,
                   created_at, updated_at
            FROM reporting_tag_values
            WHERE tenant_id = $1 AND organization_id = $2
            ORDER BY code ASC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;

        let mut grouped: HashMap<Uuid, Vec<ReportingTagValue>> = HashMap::new();
        for v in values {
            grouped.entry(v.tag_id).or_default().push(v);
        }

        Ok(tags
            .into_iter()
            .map(|tag| {
                let vals = grouped.remove(&tag.id).unwrap_or_default();
                ReportingTagWithValues { tag, values: vals }
            })
            .collect())
    }

    pub async fn create_tag(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: CreateReportingTagRequest,
    ) -> Result<ReportingTagWithValues, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "tag:manage").await?;
        let name = req.name.trim();
        if name.is_empty() {
            return Err(AppError::Validation(
                "Reporting tag name is required".into(),
            ));
        }

        let mut tx = pool.begin().await?;
        let tag = sqlx::query_as::<_, ReportingTag>(
            r#"
            INSERT INTO reporting_tags (
                tenant_id, organization_id, name, description, is_mandatory, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6)
            RETURNING id, tenant_id, organization_id, name, description, is_mandatory,
                      is_active, created_at, updated_at
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(name)
        .bind(req.description.as_deref().unwrap_or("").trim())
        .bind(req.is_mandatory.unwrap_or(false))
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        let mut values = Vec::new();
        for val in &req.initial_values {
            let code = val.code.trim().to_uppercase();
            let label = val.label.trim();
            if code.is_empty() || label.is_empty() {
                return Err(AppError::Validation(
                    "Tag value code and label cannot be empty".into(),
                ));
            }
            let row = sqlx::query_as::<_, ReportingTagValue>(
                r#"
                INSERT INTO reporting_tag_values (tenant_id, organization_id, tag_id, code, label)
                VALUES ($1, $2, $3, $4, $5)
                RETURNING id, tenant_id, organization_id, tag_id, code, label, is_active,
                          created_at, updated_at
                "#,
            )
            .bind(ctx.tenant_id)
            .bind(org_id)
            .bind(tag.id)
            .bind(&code)
            .bind(label)
            .fetch_one(&mut *tx)
            .await?;
            values.push(row);
        }

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "reporting_tag.created",
                resource_type: "reporting_tag",
                resource_id: Some(tag.id),
                previous_values: None,
                new_values: Some(json!({ "name": tag.name, "values": values.len() })),
            },
        )
        .await?;

        tx.commit().await?;
        Ok(ReportingTagWithValues { tag, values })
    }

    pub async fn add_tag_value(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        tag_id: Uuid,
        req: CreateTagValueInput,
    ) -> Result<ReportingTagValue, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "tag:manage").await?;
        let code = req.code.trim().to_uppercase();
        let label = req.label.trim();
        if code.is_empty() || label.is_empty() {
            return Err(AppError::Validation(
                "Tag value code and label are required".into(),
            ));
        }

        let exists: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM reporting_tags WHERE id = $1 AND tenant_id = $2 AND organization_id = $3",
        )
        .bind(tag_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_optional(pool)
        .await?;
        if exists.is_none() {
            return Err(AppError::NotFound("Reporting tag not found".into()));
        }

        let val = sqlx::query_as::<_, ReportingTagValue>(
            r#"
            INSERT INTO reporting_tag_values (tenant_id, organization_id, tag_id, code, label)
            VALUES ($1, $2, $3, $4, $5)
            RETURNING id, tenant_id, organization_id, tag_id, code, label, is_active,
                      created_at, updated_at
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(tag_id)
        .bind(&code)
        .bind(label)
        .fetch_one(pool)
        .await?;

        Ok(val)
    }

    pub async fn assign_journal_line_tags(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        journal_id: Uuid,
        req: AssignJournalTagsRequest,
    ) -> Result<Vec<JournalLineTagView>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "tag:manage").await?;

        let mut tx = pool.begin().await?;
        let je_exists: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM journal_entries WHERE id = $1 AND tenant_id = $2 AND organization_id = $3",
        )
        .bind(journal_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_optional(&mut *tx)
        .await?;
        if je_exists.is_none() {
            return Err(AppError::NotFound("Journal entry not found".into()));
        }

        for item in &req.assignments {
            let line_ok: Option<Uuid> = sqlx::query_scalar(
                "SELECT id FROM journal_lines WHERE id = $1 AND journal_entry_id = $2 AND tenant_id = $3 AND organization_id = $4",
            )
            .bind(item.journal_line_id)
            .bind(journal_id)
            .bind(ctx.tenant_id)
            .bind(org_id)
            .fetch_optional(&mut *tx)
            .await?;
            if line_ok.is_none() {
                return Err(AppError::Validation(format!(
                    "Journal line '{}' does not belong to journal entry",
                    item.journal_line_id
                )));
            }

            sqlx::query("DELETE FROM journal_line_tags WHERE journal_line_id = $1")
                .bind(item.journal_line_id)
                .execute(&mut *tx)
                .await?;

            for tv_id in &item.tag_value_ids {
                let tv_ok: Option<Uuid> = sqlx::query_scalar(
                    "SELECT id FROM reporting_tag_values WHERE id = $1 AND tenant_id = $2 AND organization_id = $3 AND is_active = TRUE",
                )
                .bind(*tv_id)
                .bind(ctx.tenant_id)
                .bind(org_id)
                .fetch_optional(&mut *tx)
                .await?;
                if tv_ok.is_none() {
                    return Err(AppError::Validation(format!(
                        "Reporting tag value '{}' is invalid or inactive",
                        tv_id
                    )));
                }
                sqlx::query(
                    r#"
                    INSERT INTO journal_line_tags (tenant_id, organization_id, journal_line_id, tag_value_id)
                    VALUES ($1, $2, $3, $4)
                    ON CONFLICT DO NOTHING
                    "#,
                )
                .bind(ctx.tenant_id)
                .bind(org_id)
                .bind(item.journal_line_id)
                .bind(*tv_id)
                .execute(&mut *tx)
                .await?;
            }
        }

        tx.commit().await?;
        Self::get_journal_tags(pool, ctx, org_id, journal_id).await
    }

    pub async fn get_journal_tags(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        journal_id: Uuid,
    ) -> Result<Vec<JournalLineTagView>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "tag:read").await?;
        let rows = sqlx::query_as::<_, JournalLineTagView>(
            r#"
            SELECT jlt.journal_line_id, jlt.tag_value_id, rt.name AS tag_name, rtv.code, rtv.label
            FROM journal_line_tags jlt
            JOIN journal_lines jl ON jl.id = jlt.journal_line_id
            JOIN reporting_tag_values rtv ON rtv.id = jlt.tag_value_id
            JOIN reporting_tags rt ON rt.id = rtv.tag_id
            WHERE jl.journal_entry_id = $1 AND jlt.tenant_id = $2 AND jlt.organization_id = $3
            ORDER BY jl.line_number ASC, rt.name ASC
            "#,
        )
        .bind(journal_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }

    // =========================================================================
    // Module-Level Transaction Locks
    // =========================================================================

    pub fn module_for_source_type(source_type: &str) -> &'static str {
        match source_type {
            "invoice"
            | "invoice_payment"
            | "receipt_voucher"
            | "retainer_invoice"
            | "retainer_application"
            | "delivery_challan"
            | "sales_order" => "sales",
            "bill" | "bill_payment" | "payment_voucher" | "expense_claim" | "purchase_order" => {
                "purchases"
            }
            "bank_adjustment" | "bank_rule" | "bank_reconciliation" => "banking",
            _ => "accountant",
        }
    }

    pub async fn assert_module_unlocked_tx(
        tx: &mut Transaction<'_, Postgres>,
        tenant_id: Uuid,
        org_id: Uuid,
        module_name: &str,
        posting_date: NaiveDate,
    ) -> Result<(), AppError> {
        let locked: Option<(NaiveDate, String)> = sqlx::query_as(
            r#"
            SELECT lock_before_date, reason
            FROM module_locks
            WHERE tenant_id = $1 AND organization_id = $2 AND module_name = $3 AND is_locked = TRUE
            "#,
        )
        .bind(tenant_id)
        .bind(org_id)
        .bind(module_name)
        .fetch_optional(&mut **tx)
        .await?;

        if let Some((lock_date, reason)) = locked {
            if posting_date <= lock_date {
                let suffix = if reason.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", reason)
                };
                return Err(AppError::Conflict(format!(
                    "Module '{}' transactions are locked on or before {}{}",
                    module_name, lock_date, suffix
                )));
            }
        }
        Ok(())
    }

    pub async fn list_module_locks(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
    ) -> Result<Vec<ModuleLock>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "period:read").await?;
        let rows = sqlx::query_as::<_, ModuleLock>(
            r#"
            SELECT id, tenant_id, organization_id, module_name, lock_before_date,
                   reason, is_locked, locked_by, locked_at, updated_at
            FROM module_locks
            WHERE tenant_id = $1 AND organization_id = $2
            ORDER BY module_name ASC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }

    pub async fn set_module_lock(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: SetModuleLockRequest,
    ) -> Result<ModuleLock, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "module_lock:manage").await?;
        let module_name = req.module_name.trim().to_lowercase();
        if !matches!(
            module_name.as_str(),
            "sales" | "purchases" | "banking" | "accountant"
        ) {
            return Err(AppError::Validation(
                "module_name must be 'sales', 'purchases', 'banking', or 'accountant'".into(),
            ));
        }

        let mut tx = pool.begin().await?;
        let lock = sqlx::query_as::<_, ModuleLock>(
            r#"
            INSERT INTO module_locks (
                tenant_id, organization_id, module_name, lock_before_date, reason,
                is_locked, locked_by, locked_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, NOW())
            ON CONFLICT (organization_id, module_name)
            DO UPDATE SET lock_before_date = EXCLUDED.lock_before_date,
                          reason = EXCLUDED.reason,
                          is_locked = EXCLUDED.is_locked,
                          locked_by = EXCLUDED.locked_by,
                          locked_at = NOW()
            RETURNING id, tenant_id, organization_id, module_name, lock_before_date,
                      reason, is_locked, locked_by, locked_at, updated_at
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&module_name)
        .bind(req.lock_before_date)
        .bind(req.reason.as_deref().unwrap_or("").trim())
        .bind(req.is_locked)
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "module_lock.updated",
                resource_type: "module_lock",
                resource_id: Some(lock.id),
                previous_values: None,
                new_values: Some(json!({
                    "module_name": lock.module_name,
                    "lock_before_date": lock.lock_before_date.to_string(),
                    "is_locked": lock.is_locked
                })),
            },
        )
        .await?;

        tx.commit().await?;
        Ok(lock)
    }

    // =========================================================================
    // Bulk Account Reclassification (Reclassification Journal)
    // =========================================================================

    pub async fn bulk_recategorize_account(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: BulkRecategorizeRequest,
    ) -> Result<BulkRecategorizeResult, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "journal:post").await?;
        if req.from_account_id == req.to_account_id {
            return Err(AppError::Validation(
                "Source and destination accounts must differ".into(),
            ));
        }
        if req.amount <= Decimal::ZERO {
            return Err(AppError::Validation(
                "Reclassification amount must be positive".into(),
            ));
        }

        let (fn_ccy, from_code, from_name, from_norm): (String, String, String, String) =
            sqlx::query_as(
                r#"
                SELECT o.functional_currency, c.code, c.name, c.normal_balance
                FROM organizations o
                JOIN chart_of_accounts c ON c.organization_id = o.id
                WHERE o.id = $1 AND o.tenant_id = $2 AND c.id = $3 AND c.is_active = TRUE
                "#,
            )
            .bind(org_id)
            .bind(ctx.tenant_id)
            .bind(req.from_account_id)
            .fetch_optional(pool)
            .await?
            .ok_or_else(|| AppError::NotFound("Source account not found or inactive".into()))?;

        let to_exists: Option<(String, String)> = sqlx::query_as(
            "SELECT code, name FROM chart_of_accounts WHERE id = $1 AND tenant_id = $2 AND organization_id = $3 AND is_active = TRUE",
        )
        .bind(req.to_account_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_optional(pool)
        .await?;
        let (to_code, to_name) = to_exists
            .ok_or_else(|| AppError::NotFound("Target account not found or inactive".into()))?;

        let mut tx = pool.begin().await?;
        let desc = req.description.unwrap_or_else(|| {
            format!(
                "Bulk reclassification {} {} -> {} {}",
                from_code, from_name, to_code, to_name
            )
        });
        let lines = if from_norm == "debit" {
            vec![
                JournalLineInput {
                    account_id: req.to_account_id,
                    description: Some(desc.clone()),
                    debit_amount: req.amount,
                    credit_amount: Decimal::ZERO,
                },
                JournalLineInput {
                    account_id: req.from_account_id,
                    description: Some(desc.clone()),
                    debit_amount: Decimal::ZERO,
                    credit_amount: req.amount,
                },
            ]
        } else {
            vec![
                JournalLineInput {
                    account_id: req.from_account_id,
                    description: Some(desc.clone()),
                    debit_amount: req.amount,
                    credit_amount: Decimal::ZERO,
                },
                JournalLineInput {
                    account_id: req.to_account_id,
                    description: Some(desc.clone()),
                    debit_amount: Decimal::ZERO,
                    credit_amount: req.amount,
                },
            ]
        };

        let je_id = JournalService::post_system_journal_tx(
            &mut tx,
            ctx,
            org_id,
            SystemJournalParams {
                transaction_date: req.posting_date,
                posting_date: req.posting_date,
                currency_code: fn_ccy,
                exchange_rate: Decimal::ONE,
                exchange_rate_date: Some(req.posting_date),
                exchange_rate_source: "bulk_reclassification".to_string(),
                reference_number: req.reference_number,
                description: desc,
                source_type: "bulk_reclassification".to_string(),
                source_id: org_id,
                lines,
            },
        )
        .await?;

        let j_num: String =
            sqlx::query_scalar("SELECT journal_number FROM journal_entries WHERE id = $1")
                .bind(je_id)
                .fetch_one(&mut *tx)
                .await?;

        tx.commit().await?;
        Ok(BulkRecategorizeResult {
            journal_entry_id: je_id,
            journal_number: j_num,
            amount: req.amount,
            from_account_id: req.from_account_id,
            to_account_id: req.to_account_id,
        })
    }

    // =========================================================================
    // CSV Bulk Onboarding Importer (Preview & Execute)
    // =========================================================================

    pub async fn preview_csv_import(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: CsvImportRequest,
    ) -> Result<ImportPreviewResult, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "import:manage").await?;
        let entity_type = req.entity_type.trim().to_lowercase();
        let parsed = parse_csv_table(&req.csv_content)?;
        let mut rows = Vec::with_capacity(parsed.len());
        let mut ready_count = 0usize;
        let mut duplicate_count = 0usize;
        let mut invalid_count = 0usize;

        for (idx, map) in parsed.iter().enumerate() {
            let row_no = idx + 1;
            let (key, label, status, msg) =
                validate_import_row(pool, org_id, &entity_type, map).await?;
            match status.as_str() {
                "ready" => ready_count += 1,
                "duplicate" => duplicate_count += 1,
                _ => invalid_count += 1,
            }
            rows.push(ImportPreviewRow {
                row_number: row_no,
                key,
                label,
                status,
                message: msg,
            });
        }

        Ok(ImportPreviewResult {
            entity_type,
            total_rows: rows.len(),
            ready_count,
            duplicate_count,
            invalid_count,
            rows,
        })
    }

    pub async fn execute_csv_import(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: CsvImportRequest,
    ) -> Result<ImportJobResult, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "import:manage").await?;
        let entity_type = req.entity_type.trim().to_lowercase();
        if !matches!(
            entity_type.as_str(),
            "customers" | "suppliers" | "inventory_items" | "accounts" | "opening_balances"
        ) {
            return Err(AppError::Validation(format!(
                "Unsupported entity_type '{}'",
                entity_type
            )));
        }

        let parsed = parse_csv_table(&req.csv_content)?;
        let mut imported = 0i32;
        let mut skipped = 0i32;
        let mut errors: Vec<String> = Vec::new();

        if entity_type == "opening_balances" {
            let post_date = req.posting_date.unwrap_or_else(|| Utc::now().date_naive());
            let mut total_dr = Decimal::ZERO;
            let mut total_cr = Decimal::ZERO;
            let mut je_lines: Vec<JournalLineInput> = Vec::new();

            for (idx, row) in parsed.iter().enumerate() {
                let code = col(row, &["account_code", "code"]);
                let amt_str = col(row, &["amount", "balance"]);
                let side = col(row, &["side", "type", "normal_balance"]).to_lowercase();
                let acct: Option<Uuid> = sqlx::query_scalar(
                    "SELECT id FROM chart_of_accounts WHERE organization_id = $1 AND code = $2 AND is_active = TRUE LIMIT 1",
                )
                .bind(org_id)
                .bind(&code)
                .fetch_optional(pool)
                .await?;
                let parsed_amt = amt_str
                    .parse::<Decimal>()
                    .ok()
                    .filter(|v| *v > Decimal::ZERO);
                match (acct, parsed_amt) {
                    (Some(acct_id), Some(amt)) => {
                        if side == "credit" || side == "cr" {
                            total_cr += amt;
                            je_lines.push(JournalLineInput {
                                account_id: acct_id,
                                description: Some(format!("Opening Balance {}", code)),
                                debit_amount: Decimal::ZERO,
                                credit_amount: amt,
                            });
                        } else {
                            total_dr += amt;
                            je_lines.push(JournalLineInput {
                                account_id: acct_id,
                                description: Some(format!("Opening Balance {}", code)),
                                debit_amount: amt,
                                credit_amount: Decimal::ZERO,
                            });
                        }
                        imported += 1;
                    }
                    _ => {
                        skipped += 1;
                        errors.push(format!(
                            "Row {}: invalid account '{}' or amount '{}'",
                            idx + 1,
                            code,
                            amt_str
                        ));
                    }
                }
            }

            if !je_lines.is_empty() {
                let mut tx = pool.begin().await?;
                let fn_ccy: String = sqlx::query_scalar(
                    "SELECT functional_currency FROM organizations WHERE id = $1 AND tenant_id = $2",
                )
                .bind(org_id)
                .bind(ctx.tenant_id)
                .fetch_one(&mut *tx)
                .await?;

                let diff = total_dr - total_cr;
                if diff != Decimal::ZERO {
                    let eq_id = resolve_org_account_codes_tx(
                        &mut tx,
                        ctx.tenant_id,
                        org_id,
                        None,
                        &["3010", "3020", "3000"],
                        "Opening Balance Equity",
                    )
                    .await?;
                    if diff > Decimal::ZERO {
                        je_lines.push(JournalLineInput {
                            account_id: eq_id,
                            description: Some("Opening Balance Equity Offset".into()),
                            debit_amount: Decimal::ZERO,
                            credit_amount: diff,
                        });
                    } else {
                        je_lines.push(JournalLineInput {
                            account_id: eq_id,
                            description: Some("Opening Balance Equity Offset".into()),
                            debit_amount: -diff,
                            credit_amount: Decimal::ZERO,
                        });
                    }
                }

                JournalService::post_system_journal_tx(
                    &mut tx,
                    ctx,
                    org_id,
                    SystemJournalParams {
                        transaction_date: post_date,
                        posting_date: post_date,
                        currency_code: fn_ccy,
                        exchange_rate: Decimal::ONE,
                        exchange_rate_date: Some(post_date),
                        exchange_rate_source: "csv_opening_balance".to_string(),
                        reference_number: Some("OPENING-BAL".to_string()),
                        description: "CSV Opening Balances Import".to_string(),
                        source_type: "opening_balances_import".to_string(),
                        source_id: org_id,
                        lines: je_lines,
                    },
                )
                .await?;
                tx.commit().await?;
            }
        } else {
            for (idx, row) in parsed.iter().enumerate() {
                let res: Result<(), AppError> = match entity_type.as_str() {
                    "customers" => {
                        let code = col(row, &["code", "customer_code"]);
                        let name = col(row, &["name", "customer_name"]);
                        AccountsReceivableService::create_customer(
                            pool,
                            ctx,
                            org_id,
                            CreateCustomerRequest {
                                code,
                                name,
                                legal_name: None,
                                email: non_empty(col(row, &["email"])),
                                phone: non_empty(col(row, &["phone"])),
                                tax_id: non_empty(col(row, &["tax_id"])),
                                billing_address: non_empty(col(
                                    row,
                                    &["billing_address", "address"],
                                )),
                                currency_code: non_empty(col(row, &["currency_code", "currency"])),
                                payment_terms_days: col(row, &["payment_terms_days"])
                                    .parse::<i32>()
                                    .ok(),
                                receivable_account_id: None,
                                notes: None,
                            },
                        )
                        .await
                        .map(|_| ())
                    }
                    "suppliers" => {
                        let code = col(row, &["code", "supplier_code"]);
                        let name = col(row, &["name", "supplier_name"]);
                        AccountsPayableService::create_supplier(
                            pool,
                            ctx,
                            org_id,
                            CreateSupplierRequest {
                                code,
                                name,
                                legal_name: None,
                                email: non_empty(col(row, &["email"])),
                                phone: non_empty(col(row, &["phone"])),
                                tax_id: non_empty(col(row, &["tax_id"])),
                                billing_address: non_empty(col(
                                    row,
                                    &["billing_address", "address"],
                                )),
                                currency_code: non_empty(col(row, &["currency_code", "currency"])),
                                payment_terms_days: col(row, &["payment_terms_days"])
                                    .parse::<i32>()
                                    .ok(),
                                payable_account_id: None,
                                default_expense_account_id: None,
                                notes: None,
                            },
                        )
                        .await
                        .map(|_| ())
                    }
                    "inventory_items" => {
                        let sku = col(row, &["sku", "code"]);
                        let name = col(row, &["name", "item_name"]);
                        InventoryService::create_item(
                            pool,
                            ctx,
                            org_id,
                            CreateInventoryItemRequest {
                                sku,
                                name,
                                description: non_empty(col(row, &["description"])),
                                unit_of_measure: non_empty(col(row, &["unit_of_measure", "uom"])),
                                valuation_method: Some("weighted_average".into()),
                                sale_price: col(row, &["sale_price", "price"])
                                    .parse::<Decimal>()
                                    .ok(),
                                reorder_point: col(row, &["reorder_point"]).parse::<Decimal>().ok(),
                                inventory_account_id: None,
                                cogs_account_id: None,
                            },
                        )
                        .await
                        .map(|_| ())
                    }
                    "accounts" => {
                        let code = col(row, &["code", "account_code"]);
                        let name = col(row, &["name", "account_name"]);
                        let atype = col(row, &["account_type", "type"]);
                        ChartOfAccountsService::create(
                            pool,
                            ctx,
                            org_id,
                            CreateAccountRequest {
                                code,
                                name,
                                account_type: atype,
                                parent_id: None,
                                currency_code: non_empty(col(row, &["currency_code"])),
                                tax_classification: None,
                                description: non_empty(col(row, &["description"])),
                                opening_balance: col(row, &["opening_balance"])
                                    .parse::<Decimal>()
                                    .ok(),
                                reporting_classification: None,
                            },
                        )
                        .await
                        .map(|_| ())
                    }
                    _ => unreachable!(),
                };
                match res {
                    Ok(()) => imported += 1,
                    Err(e) => {
                        skipped += 1;
                        errors.push(format!("Row {}: {}", idx + 1, e));
                    }
                }
            }
        }

        let job = sqlx::query_as::<_, ImportJobResult>(
            r#"
            INSERT INTO import_jobs (
                tenant_id, organization_id, entity_type, total_rows, imported_rows,
                skipped_rows, status, errors_json, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, 'completed', $7, $8)
            RETURNING id, tenant_id, organization_id, entity_type, total_rows, imported_rows,
                      skipped_rows, status, errors_json, created_at
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&entity_type)
        .bind(parsed.len() as i32)
        .bind(imported)
        .bind(skipped)
        .bind(serde_json::to_value(&errors).unwrap_or_else(|_| json!([])))
        .bind(ctx.user_id)
        .fetch_one(pool)
        .await?;

        Ok(job)
    }
}

fn non_empty(s: String) -> Option<String> {
    let t = s.trim();
    if t.is_empty() {
        None
    } else {
        Some(t.to_string())
    }
}

fn col(row: &HashMap<String, String>, keys: &[&str]) -> String {
    for k in keys {
        if let Some(v) = row.get(*k) {
            let trimmed = v.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
    }
    String::new()
}

pub fn parse_csv_table(csv_content: &str) -> Result<Vec<HashMap<String, String>>, AppError> {
    let mut lines = csv_content.lines().map(str::trim).filter(|l| !l.is_empty());
    let header_line = lines
        .next()
        .ok_or_else(|| AppError::Validation("CSV content is empty".into()))?;
    let headers: Vec<String> = split_csv_line(header_line)
        .into_iter()
        .map(|h| h.trim().to_lowercase().replace(' ', "_"))
        .collect();
    if headers.is_empty() {
        return Err(AppError::Validation("CSV header row is empty".into()));
    }

    let mut out = Vec::new();
    for line in lines {
        let cells = split_csv_line(line);
        let mut map = HashMap::new();
        for (i, h) in headers.iter().enumerate() {
            map.insert(
                h.clone(),
                cells.get(i).cloned().unwrap_or_default().trim().to_string(),
            );
        }
        out.push(map);
    }
    Ok(out)
}

fn split_csv_line(line: &str) -> Vec<String> {
    let mut res = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                if in_quotes && chars.peek() == Some(&'"') {
                    chars.next();
                    cur.push('"');
                } else {
                    in_quotes = !in_quotes;
                }
            }
            ',' if !in_quotes => {
                res.push(cur.clone());
                cur.clear();
            }
            _ => cur.push(c),
        }
    }
    res.push(cur);
    res
}

async fn validate_import_row(
    pool: &PgPool,
    org_id: Uuid,
    entity_type: &str,
    row: &HashMap<String, String>,
) -> Result<(String, String, String, Option<String>), AppError> {
    match entity_type {
        "customers" => {
            let code = col(row, &["code", "customer_code"]);
            let name = col(row, &["name", "customer_name"]);
            if code.is_empty() || name.is_empty() {
                return Ok((
                    code,
                    name,
                    "invalid".into(),
                    Some("Missing code or name".into()),
                ));
            }
            let dup: Option<Uuid> = sqlx::query_scalar(
                "SELECT id FROM customers WHERE organization_id = $1 AND code = $2",
            )
            .bind(org_id)
            .bind(&code)
            .fetch_optional(pool)
            .await?;
            if dup.is_some() {
                return Ok((
                    code,
                    name,
                    "duplicate".into(),
                    Some("Customer code already exists".into()),
                ));
            }
            Ok((code, name, "ready".into(), None))
        }
        "suppliers" => {
            let code = col(row, &["code", "supplier_code"]);
            let name = col(row, &["name", "supplier_name"]);
            if code.is_empty() || name.is_empty() {
                return Ok((
                    code,
                    name,
                    "invalid".into(),
                    Some("Missing code or name".into()),
                ));
            }
            let dup: Option<Uuid> = sqlx::query_scalar(
                "SELECT id FROM suppliers WHERE organization_id = $1 AND code = $2",
            )
            .bind(org_id)
            .bind(&code)
            .fetch_optional(pool)
            .await?;
            if dup.is_some() {
                return Ok((
                    code,
                    name,
                    "duplicate".into(),
                    Some("Supplier code already exists".into()),
                ));
            }
            Ok((code, name, "ready".into(), None))
        }
        "inventory_items" => {
            let sku = col(row, &["sku", "code"]);
            let name = col(row, &["name", "item_name"]);
            if sku.is_empty() || name.is_empty() {
                return Ok((
                    sku,
                    name,
                    "invalid".into(),
                    Some("Missing sku or name".into()),
                ));
            }
            let dup: Option<Uuid> = sqlx::query_scalar(
                "SELECT id FROM inventory_items WHERE organization_id = $1 AND sku = $2",
            )
            .bind(org_id)
            .bind(&sku)
            .fetch_optional(pool)
            .await?;
            if dup.is_some() {
                return Ok((
                    sku,
                    name,
                    "duplicate".into(),
                    Some("SKU already exists".into()),
                ));
            }
            Ok((sku, name, "ready".into(), None))
        }
        "accounts" => {
            let code = col(row, &["code", "account_code"]);
            let name = col(row, &["name", "account_name"]);
            let atype = col(row, &["account_type", "type"]);
            if code.is_empty() || name.is_empty() || atype.is_empty() {
                return Ok((
                    code,
                    name,
                    "invalid".into(),
                    Some("Missing code, name, or account_type".into()),
                ));
            }
            let dup: Option<Uuid> = sqlx::query_scalar(
                "SELECT id FROM chart_of_accounts WHERE organization_id = $1 AND code = $2",
            )
            .bind(org_id)
            .bind(&code)
            .fetch_optional(pool)
            .await?;
            if dup.is_some() {
                return Ok((
                    code,
                    name,
                    "duplicate".into(),
                    Some("Account code already exists".into()),
                ));
            }
            Ok((code, name, "ready".into(), None))
        }
        "opening_balances" => {
            let code = col(row, &["account_code", "code"]);
            let amt = col(row, &["amount", "balance"]);
            let exists: Option<String> = sqlx::query_scalar(
                "SELECT name FROM chart_of_accounts WHERE organization_id = $1 AND code = $2 AND is_active = TRUE LIMIT 1",
            )
            .bind(org_id)
            .bind(&code)
            .fetch_optional(pool)
            .await?;
            let valid_amt = amt
                .parse::<Decimal>()
                .ok()
                .filter(|v| *v > Decimal::ZERO)
                .is_some();
            match (exists, valid_amt) {
                (Some(acct_name), true) => Ok((code, acct_name, "ready".into(), None)),
                (None, _) => Ok((
                    code,
                    String::new(),
                    "invalid".into(),
                    Some("Account code not found".into()),
                )),
                (_, false) => Ok((
                    code,
                    String::new(),
                    "invalid".into(),
                    Some("Amount must be > 0".into()),
                )),
            }
        }
        other => Err(AppError::Validation(format!(
            "Unsupported CSV entity_type '{}'",
            other
        ))),
    }
}
