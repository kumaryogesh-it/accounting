use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;
use validator::Validate;

use crate::common::{
    billing::resolve_org_account_tx,
    context::AuthContext,
    error::AppError,
    pagination::{PaginatedResponse, PaginationParams},
};
use crate::modules::{
    audit::{model::AuditEvent, service::AuditService},
    banking::model::{
        BankAccount, BankReconciliation, BankReconciliationMatchView, BankTransaction,
        BankTransactionFilter, BankTransactionImportResult, BankTransactionInput,
        CreateBankAccountRequest, ImportBankTransactionsRequest, MatchReconciliationRequest,
        ReconciliationDetail, ReconciliationFilter, RecordBankAdjustmentRequest,
        StartReconciliationRequest, UnreconciledGlLine,
    },
    journal_entries::{
        model::JournalLineInput,
        service::{JournalService, SystemJournalParams},
    },
    rbac::service::RbacService,
};

pub struct BankingService;

/// Parses a single CSV line handling basic double-quoted fields.
fn split_csv_row(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;

    for ch in line.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            ',' if !in_quotes => {
                fields.push(current.trim().to_string());
                current.clear();
            }
            _ => current.push(ch),
        }
    }
    fields.push(current.trim().to_string());
    fields
}

/// Parses CSV bank statements supporting either `date,description,amount[,reference,external_id]`
/// or `date,description,debit,credit[,reference]`.
pub fn parse_bank_statement_csv(csv_content: &str) -> Result<Vec<BankTransactionInput>, AppError> {
    let lines: Vec<&str> = csv_content
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    if lines.is_empty() {
        return Err(AppError::Validation(
            "CSV statement content is empty".to_string(),
        ));
    }

    let first_cols: Vec<String> = split_csv_row(lines[0])
        .into_iter()
        .map(|s| s.to_lowercase())
        .collect();
    let has_header = first_cols.iter().any(|c| {
        matches!(
            c.as_str(),
            "date" | "transaction_date" | "description" | "amount"
        )
    });

    let (start_idx, has_debit_credit) = if has_header {
        let dc =
            first_cols.iter().any(|c| c == "debit") && first_cols.iter().any(|c| c == "credit");
        (1, dc)
    } else {
        (0, false)
    };

    let mut parsed = Vec::new();
    for (i, raw_line) in lines.iter().enumerate().skip(start_idx) {
        let cols = split_csv_row(raw_line);
        if cols.len() < 3 {
            return Err(AppError::Validation(format!(
                "CSV line {}: expected at least 3 columns (date, description, amount)",
                i + 1
            )));
        }

        let tx_date = NaiveDate::parse_from_str(&cols[0], "%Y-%m-%d").map_err(|_| {
            AppError::Validation(format!(
                "CSV line {}: invalid date '{}' (expected YYYY-MM-DD)",
                i + 1,
                cols[0]
            ))
        })?;
        let description = cols[1].trim().to_string();
        if description.is_empty() {
            return Err(AppError::Validation(format!(
                "CSV line {}: description cannot be empty",
                i + 1
            )));
        }

        let (amount, reference, external_id) = if has_debit_credit {
            let debit_str = cols.get(2).map(String::as_str).unwrap_or("");
            let credit_str = cols.get(3).map(String::as_str).unwrap_or("");
            let debit: Decimal = if debit_str.is_empty() {
                Decimal::ZERO
            } else {
                debit_str.parse().map_err(|_| {
                    AppError::Validation(format!(
                        "CSV line {}: invalid debit '{}'",
                        i + 1,
                        debit_str
                    ))
                })?
            };
            let credit: Decimal = if credit_str.is_empty() {
                Decimal::ZERO
            } else {
                credit_str.parse().map_err(|_| {
                    AppError::Validation(format!(
                        "CSV line {}: invalid credit '{}'",
                        i + 1,
                        credit_str
                    ))
                })?
            };
            // On bank statements: credit = deposit (+), debit = withdrawal (-)
            let net = credit - debit;
            let ref_val = cols.get(4).cloned().filter(|s| !s.is_empty());
            let ext_val = cols.get(5).cloned().filter(|s| !s.is_empty());
            (net, ref_val, ext_val)
        } else {
            let amt: Decimal = cols[2].parse().map_err(|_| {
                AppError::Validation(format!("CSV line {}: invalid amount '{}'", i + 1, cols[2]))
            })?;
            let ref_val = cols.get(3).cloned().filter(|s| !s.is_empty());
            let ext_val = cols.get(4).cloned().filter(|s| !s.is_empty());
            (amt, ref_val, ext_val)
        };

        if amount == Decimal::ZERO {
            return Err(AppError::Validation(format!(
                "CSV line {}: amount cannot be zero",
                i + 1
            )));
        }

        parsed.push(BankTransactionInput {
            transaction_date: tx_date,
            description,
            amount,
            reference,
            external_id,
        });
    }

    if parsed.is_empty() {
        return Err(AppError::Validation(
            "CSV statement contains no transaction rows".to_string(),
        ));
    }

    Ok(parsed)
}

fn compute_import_hash(bank_account_id: Uuid, tx: &BankTransactionInput) -> String {
    let mut hasher = Sha256::new();
    let key = if let Some(ext) = tx
        .external_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        format!("ext|{}|{}", bank_account_id, ext)
    } else {
        format!(
            "row|{}|{}|{}|{}|{}",
            bank_account_id,
            tx.transaction_date,
            tx.amount.normalize(),
            tx.description.trim().to_lowercase(),
            tx.reference.as_deref().unwrap_or("").trim().to_lowercase()
        )
    };
    hasher.update(key.as_bytes());
    hex::encode(hasher.finalize())
}

impl BankingService {
    pub async fn list_bank_accounts(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
    ) -> Result<Vec<BankAccount>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "banking:read").await?;

        let rows = sqlx::query_as::<_, BankAccount>(
            r#"
            SELECT ba.id, ba.tenant_id, ba.organization_id, ba.account_name, ba.account_code,
                   ba.bank_name, ba.account_number_last4, ba.currency_code, ba.gl_account_id,
                   coa.code AS gl_account_code, coa.name AS gl_account_name,
                   ba.opening_balance, ba.is_active, ba.created_by, ba.created_at, ba.updated_at
            FROM bank_accounts ba
            JOIN chart_of_accounts coa ON coa.id = ba.gl_account_id
            WHERE ba.tenant_id = $1 AND ba.organization_id = $2
            ORDER BY ba.account_name ASC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;

        Ok(rows)
    }

    pub async fn create_bank_account(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: CreateBankAccountRequest,
    ) -> Result<BankAccount, AppError> {
        req.validate()?;
        RbacService::require_permission(pool, ctx, Some(org_id), "banking:manage").await?;

        let code = req.account_code.trim().to_uppercase();
        let mut tx = pool.begin().await?;

        let dup: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM bank_accounts WHERE organization_id = $1 AND account_code = $2",
        )
        .bind(org_id)
        .bind(&code)
        .fetch_optional(&mut *tx)
        .await?;
        if dup.is_some() {
            return Err(AppError::Conflict(format!(
                "Bank account code '{}' already exists in this organization",
                code
            )));
        }

        let gl_account_id = resolve_org_account_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            req.gl_account_id,
            "1010",
            "Cash / Bank GL",
        )
        .await?;

        let gl_type: String =
            sqlx::query_scalar("SELECT account_type FROM chart_of_accounts WHERE id = $1")
                .bind(gl_account_id)
                .fetch_one(&mut *tx)
                .await?;
        if gl_type != "assets" {
            return Err(AppError::Validation(
                "Bank account must link to an active 'assets' GL account".to_string(),
            ));
        }

        let org_ccy: String = sqlx::query_scalar(
            "SELECT functional_currency FROM organizations WHERE id = $1 AND tenant_id = $2",
        )
        .bind(org_id)
        .bind(ctx.tenant_id)
        .fetch_one(&mut *tx)
        .await?;

        let currency_code = req
            .currency_code
            .as_deref()
            .map(|c| c.trim().to_uppercase())
            .filter(|c| !c.is_empty())
            .unwrap_or(org_ccy);

        let ccy_ok: Option<String> =
            sqlx::query_scalar("SELECT code FROM currencies WHERE code = $1 AND is_active = TRUE")
                .bind(&currency_code)
                .fetch_optional(&mut *tx)
                .await?;
        if ccy_ok.is_none() {
            return Err(AppError::Validation(format!(
                "Unsupported currency '{}'",
                currency_code
            )));
        }

        let id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO bank_accounts (
                tenant_id, organization_id, account_name, account_code, bank_name,
                account_number_last4, currency_code, gl_account_id, opening_balance, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
            RETURNING id
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(req.account_name.trim())
        .bind(&code)
        .bind(req.bank_name.trim())
        .bind(req.account_number_last4.as_deref().unwrap_or("").trim())
        .bind(&currency_code)
        .bind(gl_account_id)
        .bind(req.opening_balance.unwrap_or(Decimal::ZERO))
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "bank_account.created",
                resource_type: "bank_account",
                resource_id: Some(id),
                previous_values: None,
                new_values: Some(json!({
                    "account_code": code,
                    "bank_name": req.bank_name.trim(),
                    "currency_code": currency_code
                })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::fetch_bank_account(pool, ctx.tenant_id, org_id, id).await
    }

    pub async fn list_transactions(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        bank_account_id: Uuid,
        filter: BankTransactionFilter,
        pagination: PaginationParams,
    ) -> Result<PaginatedResponse<BankTransaction>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "banking:read").await?;
        let _ = Self::fetch_bank_account(pool, ctx.tenant_id, org_id, bank_account_id).await?;
        let (page, per_page, offset) = pagination.normalized();

        let total: (i64,) = sqlx::query_as(
            r#"
            SELECT COUNT(*)
            FROM bank_transactions
            WHERE tenant_id = $1 AND organization_id = $2 AND bank_account_id = $3
              AND ($4::text IS NULL OR status = $4)
              AND ($5::date IS NULL OR transaction_date >= $5)
              AND ($6::date IS NULL OR transaction_date <= $6)
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(bank_account_id)
        .bind(&filter.status)
        .bind(filter.start_date)
        .bind(filter.end_date)
        .fetch_one(pool)
        .await?;

        let items = sqlx::query_as::<_, BankTransaction>(
            r#"
            SELECT id, tenant_id, organization_id, bank_account_id, transaction_date,
                   description, reference, amount, currency_code, external_id, status,
                   matched_amount, reconciliation_id, created_by, created_at, updated_at
            FROM bank_transactions
            WHERE tenant_id = $1 AND organization_id = $2 AND bank_account_id = $3
              AND ($4::text IS NULL OR status = $4)
              AND ($5::date IS NULL OR transaction_date >= $5)
              AND ($6::date IS NULL OR transaction_date <= $6)
            ORDER BY transaction_date DESC, created_at DESC
            LIMIT $7 OFFSET $8
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(bank_account_id)
        .bind(&filter.status)
        .bind(filter.start_date)
        .bind(filter.end_date)
        .bind(per_page)
        .bind(offset)
        .fetch_all(pool)
        .await?;

        Ok(PaginatedResponse {
            items,
            page,
            per_page,
            total: total.0,
        })
    }

    pub async fn import_transactions(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        bank_account_id: Uuid,
        req: ImportBankTransactionsRequest,
    ) -> Result<BankTransactionImportResult, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "banking:manage").await?;
        let bank_acc =
            Self::fetch_bank_account(pool, ctx.tenant_id, org_id, bank_account_id).await?;

        let rows = match (req.transactions, req.csv_content) {
            (Some(txs), _) if !txs.is_empty() => txs,
            (_, Some(csv)) if !csv.trim().is_empty() => parse_bank_statement_csv(&csv)?,
            _ => {
                return Err(AppError::Validation(
                    "Provide non-empty 'transactions' list or 'csv_content'".to_string(),
                ))
            }
        };

        let mut tx = pool.begin().await?;
        let mut imported = Vec::new();
        let mut duplicates = 0usize;

        for item in &rows {
            if item.description.trim().is_empty() {
                return Err(AppError::Validation(
                    "Transaction description cannot be empty".to_string(),
                ));
            }
            if item.amount == Decimal::ZERO {
                return Err(AppError::Validation(
                    "Transaction amount cannot be zero".to_string(),
                ));
            }

            let hash = compute_import_hash(bank_account_id, item);
            let maybe_row = sqlx::query_as::<_, BankTransaction>(
                r#"
                INSERT INTO bank_transactions (
                    tenant_id, organization_id, bank_account_id, transaction_date, description,
                    reference, amount, currency_code, external_id, import_hash, created_by
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
                ON CONFLICT (bank_account_id, import_hash) DO NOTHING
                RETURNING id, tenant_id, organization_id, bank_account_id, transaction_date,
                          description, reference, amount, currency_code, external_id, status,
                          matched_amount, reconciliation_id, created_by, created_at, updated_at
                "#,
            )
            .bind(ctx.tenant_id)
            .bind(org_id)
            .bind(bank_account_id)
            .bind(item.transaction_date)
            .bind(item.description.trim())
            .bind(item.reference.as_deref().map(str::trim))
            .bind(item.amount)
            .bind(&bank_acc.currency_code)
            .bind(item.external_id.as_deref().map(str::trim))
            .bind(&hash)
            .bind(ctx.user_id)
            .fetch_optional(&mut *tx)
            .await?;

            match maybe_row {
                Some(row) => imported.push(row),
                None => duplicates += 1,
            }
        }

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "bank_transactions.imported",
                resource_type: "bank_account",
                resource_id: Some(bank_account_id),
                previous_values: None,
                new_values: Some(json!({
                    "imported_count": imported.len(),
                    "duplicate_skipped_count": duplicates
                })),
            },
        )
        .await?;

        tx.commit().await?;
        Ok(BankTransactionImportResult {
            imported_count: imported.len(),
            duplicate_skipped_count: duplicates,
            transactions: imported,
        })
    }

    pub async fn list_reconciliations(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        filter: ReconciliationFilter,
    ) -> Result<Vec<BankReconciliation>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "banking:read").await?;

        let rows = sqlx::query_as::<_, BankReconciliation>(
            r#"
            SELECT id, tenant_id, organization_id, bank_account_id, statement_start_date,
                   statement_end_date, opening_balance, statement_ending_balance,
                   cleared_balance, difference, status, notes, started_by, completed_by,
                   completed_at, created_at, updated_at
            FROM bank_reconciliations
            WHERE tenant_id = $1 AND organization_id = $2
              AND ($3::uuid IS NULL OR bank_account_id = $3)
            ORDER BY statement_end_date DESC, created_at DESC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(filter.bank_account_id)
        .fetch_all(pool)
        .await?;

        Ok(rows)
    }

    pub async fn get_reconciliation(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        reconciliation_id: Uuid,
    ) -> Result<ReconciliationDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "banking:read").await?;
        Self::fetch_reconciliation_detail(pool, ctx.tenant_id, org_id, reconciliation_id).await
    }

    pub async fn start_reconciliation(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: StartReconciliationRequest,
    ) -> Result<ReconciliationDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "banking:manage").await?;
        if req.statement_end_date < req.statement_start_date {
            return Err(AppError::Validation(
                "statement_end_date cannot be before statement_start_date".to_string(),
            ));
        }

        let bank_acc =
            Self::fetch_bank_account(pool, ctx.tenant_id, org_id, req.bank_account_id).await?;

        let mut tx = pool.begin().await?;
        let in_prog: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM bank_reconciliations WHERE bank_account_id = $1 AND status = 'in_progress' LIMIT 1",
        )
        .bind(req.bank_account_id)
        .fetch_optional(&mut *tx)
        .await?;
        if in_prog.is_some() {
            return Err(AppError::Conflict(
                "An in-progress reconciliation already exists for this bank account".to_string(),
            ));
        }

        let opening_balance = match req.opening_balance {
            Some(bal) => bal,
            None => {
                let last_ending: Option<Decimal> = sqlx::query_scalar(
                    r#"
                    SELECT statement_ending_balance
                    FROM bank_reconciliations
                    WHERE bank_account_id = $1 AND status = 'completed'
                    ORDER BY statement_end_date DESC, completed_at DESC
                    LIMIT 1
                    "#,
                )
                .bind(req.bank_account_id)
                .fetch_optional(&mut *tx)
                .await?;
                last_ending.unwrap_or(bank_acc.opening_balance)
            }
        };

        let difference = req.statement_ending_balance - opening_balance;
        let recon_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO bank_reconciliations (
                tenant_id, organization_id, bank_account_id, statement_start_date,
                statement_end_date, opening_balance, statement_ending_balance,
                cleared_balance, difference, status, notes, started_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $6, $8, 'in_progress', $9, $10)
            RETURNING id
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(req.bank_account_id)
        .bind(req.statement_start_date)
        .bind(req.statement_end_date)
        .bind(opening_balance)
        .bind(req.statement_ending_balance)
        .bind(difference)
        .bind(req.notes.as_deref().unwrap_or("").trim())
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "bank_reconciliation.started",
                resource_type: "bank_reconciliation",
                resource_id: Some(recon_id),
                previous_values: None,
                new_values: Some(json!({
                    "bank_account_id": req.bank_account_id,
                    "opening_balance": opening_balance.to_string(),
                    "statement_ending_balance": req.statement_ending_balance.to_string()
                })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::fetch_reconciliation_detail(pool, ctx.tenant_id, org_id, recon_id).await
    }

    pub async fn auto_match(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        reconciliation_id: Uuid,
    ) -> Result<ReconciliationDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "banking:manage").await?;

        let mut tx = pool.begin().await?;
        let recon =
            Self::fetch_reconciliation_tx(&mut tx, ctx.tenant_id, org_id, reconciliation_id)
                .await?;
        if recon.status != "in_progress" {
            return Err(AppError::Conflict(format!(
                "Reconciliation is '{}' and cannot be modified",
                recon.status
            )));
        }

        let bank_acc =
            Self::fetch_bank_account(pool, ctx.tenant_id, org_id, recon.bank_account_id).await?;

        let unmatched_txs = Self::fetch_unmatched_bank_tx_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            recon.bank_account_id,
            recon.statement_end_date,
        )
        .await?;
        let mut gl_candidates = Self::fetch_unreconciled_gl_lines_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            bank_acc.gl_account_id,
            &bank_acc.currency_code,
            recon.statement_end_date,
        )
        .await?;

        let mut auto_matched_count = 0usize;
        for btx in &unmatched_txs {
            if btx.matched_amount > Decimal::ZERO {
                continue;
            }
            let target_abs = btx.amount.abs();
            let btx_positive = btx.amount > Decimal::ZERO;

            // Find closest-date exact-amount unreconciled GL line of matching direction within +/- 5 days
            let mut best_idx: Option<usize> = None;
            let mut best_days = i64::MAX;

            for (idx, gl) in gl_candidates.iter().enumerate() {
                let gl_positive = gl.signed_amount > Decimal::ZERO;
                if btx_positive != gl_positive || gl.remaining_amount != target_abs {
                    continue;
                }
                let day_diff = (btx.transaction_date - gl.posting_date).num_days().abs();
                if day_diff <= 5 && day_diff < best_days {
                    best_days = day_diff;
                    best_idx = Some(idx);
                }
            }

            if let Some(idx) = best_idx {
                let gl_id = gl_candidates[idx].journal_line_id;
                gl_candidates.remove(idx);

                sqlx::query(
                    r#"
                    INSERT INTO bank_reconciliation_matches (
                        tenant_id, organization_id, reconciliation_id, bank_transaction_id,
                        journal_line_id, matched_amount, match_type, created_by
                    )
                    VALUES ($1, $2, $3, $4, $5, $6, 'auto', $7)
                    ON CONFLICT DO NOTHING
                    "#,
                )
                .bind(ctx.tenant_id)
                .bind(org_id)
                .bind(recon.id)
                .bind(btx.id)
                .bind(gl_id)
                .bind(target_abs)
                .bind(ctx.user_id)
                .execute(&mut *tx)
                .await?;

                Self::sync_bank_tx_matched_state_tx(&mut tx, btx.id, recon.id).await?;
                auto_matched_count += 1;
            }
        }

        Self::recompute_reconciliation_totals_tx(&mut tx, recon.id).await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "bank_reconciliation.auto_matched",
                resource_type: "bank_reconciliation",
                resource_id: Some(recon.id),
                previous_values: None,
                new_values: Some(json!({ "auto_matched_count": auto_matched_count })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::fetch_reconciliation_detail(pool, ctx.tenant_id, org_id, recon.id).await
    }

    pub async fn match_item(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        reconciliation_id: Uuid,
        req: MatchReconciliationRequest,
    ) -> Result<ReconciliationDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "banking:manage").await?;

        let mut tx = pool.begin().await?;
        let recon =
            Self::fetch_reconciliation_tx(&mut tx, ctx.tenant_id, org_id, reconciliation_id)
                .await?;
        if recon.status != "in_progress" {
            return Err(AppError::Conflict(format!(
                "Reconciliation is '{}' and cannot be modified",
                recon.status
            )));
        }

        let bank_acc =
            Self::fetch_bank_account(pool, ctx.tenant_id, org_id, recon.bank_account_id).await?;

        let btx: BankTransaction = sqlx::query_as(
            r#"
            SELECT id, tenant_id, organization_id, bank_account_id, transaction_date,
                   description, reference, amount, currency_code, external_id, status,
                   matched_amount, reconciliation_id, created_by, created_at, updated_at
            FROM bank_transactions
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3 AND bank_account_id = $4
            FOR UPDATE
            "#,
        )
        .bind(req.bank_transaction_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(recon.bank_account_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::NotFound("Bank transaction not found".to_string()))?;

        if btx.status == "reconciled" {
            return Err(AppError::Conflict(
                "Bank transaction is already reconciled".to_string(),
            ));
        }

        let gl_candidates = Self::fetch_unreconciled_gl_lines_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            bank_acc.gl_account_id,
            &bank_acc.currency_code,
            recon.statement_end_date,
        )
        .await?;
        let gl_line = gl_candidates
            .into_iter()
            .find(|g| g.journal_line_id == req.journal_line_id)
            .ok_or_else(|| {
                AppError::Validation(
                    "Journal line is unavailable, unposted, beyond statement end date, or belongs to another account"
                        .to_string(),
                )
            })?;

        if (btx.amount > Decimal::ZERO) != (gl_line.signed_amount > Decimal::ZERO) {
            return Err(AppError::Validation(
                "Sign mismatch: bank deposits must match GL debit lines and withdrawals must match GL credit lines"
                    .to_string(),
            ));
        }

        let bt_remaining = btx.amount.abs() - btx.matched_amount;
        if bt_remaining <= Decimal::ZERO {
            return Err(AppError::Conflict(
                "Bank transaction is already fully matched".to_string(),
            ));
        }

        let amount_to_match = req
            .amount
            .unwrap_or_else(|| bt_remaining.min(gl_line.remaining_amount));
        if amount_to_match <= Decimal::ZERO {
            return Err(AppError::Validation(
                "Matched amount must be greater than zero".to_string(),
            ));
        }
        if amount_to_match > bt_remaining || amount_to_match > gl_line.remaining_amount {
            return Err(AppError::Validation(format!(
                "Matched amount ({}) exceeds available balance (bank: {}, GL: {})",
                amount_to_match, bt_remaining, gl_line.remaining_amount
            )));
        }

        let match_type = if amount_to_match < btx.amount.abs()
            || amount_to_match < gl_line.signed_amount.abs()
        {
            "partial"
        } else {
            "manual"
        };

        sqlx::query(
            r#"
            INSERT INTO bank_reconciliation_matches (
                tenant_id, organization_id, reconciliation_id, bank_transaction_id,
                journal_line_id, matched_amount, match_type, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(recon.id)
        .bind(btx.id)
        .bind(gl_line.journal_line_id)
        .bind(amount_to_match)
        .bind(match_type)
        .bind(ctx.user_id)
        .execute(&mut *tx)
        .await?;

        Self::sync_bank_tx_matched_state_tx(&mut tx, btx.id, recon.id).await?;
        Self::recompute_reconciliation_totals_tx(&mut tx, recon.id).await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "bank_reconciliation.matched",
                resource_type: "bank_reconciliation",
                resource_id: Some(recon.id),
                previous_values: None,
                new_values: Some(json!({
                    "bank_transaction_id": btx.id,
                    "journal_line_id": gl_line.journal_line_id,
                    "matched_amount": amount_to_match.to_string(),
                    "match_type": match_type
                })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::fetch_reconciliation_detail(pool, ctx.tenant_id, org_id, recon.id).await
    }

    pub async fn unmatch_item(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        reconciliation_id: Uuid,
        match_id: Uuid,
    ) -> Result<ReconciliationDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "banking:manage").await?;

        let mut tx = pool.begin().await?;
        let recon =
            Self::fetch_reconciliation_tx(&mut tx, ctx.tenant_id, org_id, reconciliation_id)
                .await?;
        if recon.status != "in_progress" {
            return Err(AppError::Conflict(format!(
                "Reconciliation is '{}' and matches cannot be removed",
                recon.status
            )));
        }

        let bank_tx_id: Uuid = sqlx::query_scalar(
            r#"
            DELETE FROM bank_reconciliation_matches
            WHERE id = $1 AND reconciliation_id = $2 AND tenant_id = $3 AND organization_id = $4
            RETURNING bank_transaction_id
            "#,
        )
        .bind(match_id)
        .bind(recon.id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::NotFound("Match entry not found".to_string()))?;

        Self::sync_bank_tx_matched_state_tx(&mut tx, bank_tx_id, recon.id).await?;
        Self::recompute_reconciliation_totals_tx(&mut tx, recon.id).await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "bank_reconciliation.unmatched",
                resource_type: "bank_reconciliation",
                resource_id: Some(recon.id),
                previous_values: Some(json!({ "match_id": match_id })),
                new_values: None,
            },
        )
        .await?;

        tx.commit().await?;
        Self::fetch_reconciliation_detail(pool, ctx.tenant_id, org_id, recon.id).await
    }

    /// Creates & posts an auditable double-entry adjustment journal (e.g., bank charge or interest earned)
    /// without silently altering existing posted accounting entries.
    pub async fn record_adjustment(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        reconciliation_id: Uuid,
        req: RecordBankAdjustmentRequest,
    ) -> Result<ReconciliationDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "banking:manage").await?;
        RbacService::require_permission(pool, ctx, Some(org_id), "journal:post").await?;

        if req.amount == Decimal::ZERO || req.description.trim().is_empty() {
            return Err(AppError::Validation(
                "Adjustment amount must be non-zero and description is required".to_string(),
            ));
        }

        let mut tx = pool.begin().await?;
        let recon =
            Self::fetch_reconciliation_tx(&mut tx, ctx.tenant_id, org_id, reconciliation_id)
                .await?;
        if recon.status != "in_progress" {
            return Err(AppError::Conflict(format!(
                "Reconciliation is '{}' and cannot accept adjustments",
                recon.status
            )));
        }
        let bank_acc =
            Self::fetch_bank_account(pool, ctx.tenant_id, org_id, recon.bank_account_id).await?;

        let offset_acc_id = resolve_org_account_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            Some(req.offset_account_id),
            "6900",
            "Offset",
        )
        .await?;
        if offset_acc_id == bank_acc.gl_account_id {
            return Err(AppError::Validation(
                "Offset account must differ from the bank's GL account".to_string(),
            ));
        }

        let abs_amount = req.amount.abs();
        let je_lines = if req.amount < Decimal::ZERO {
            // Bank fee / charge: Debit Expense/Offset, Credit Bank GL Account
            vec![
                JournalLineInput {
                    account_id: offset_acc_id,
                    description: Some(req.description.trim().to_string()),
                    debit_amount: abs_amount,
                    credit_amount: Decimal::ZERO,
                },
                JournalLineInput {
                    account_id: bank_acc.gl_account_id,
                    description: Some(format!("Bank fee: {}", req.description.trim())),
                    debit_amount: Decimal::ZERO,
                    credit_amount: abs_amount,
                },
            ]
        } else {
            // Interest earned / bank credit: Debit Bank GL Account, Credit Income/Offset
            vec![
                JournalLineInput {
                    account_id: bank_acc.gl_account_id,
                    description: Some(format!("Bank credit: {}", req.description.trim())),
                    debit_amount: abs_amount,
                    credit_amount: Decimal::ZERO,
                },
                JournalLineInput {
                    account_id: offset_acc_id,
                    description: Some(req.description.trim().to_string()),
                    debit_amount: Decimal::ZERO,
                    credit_amount: abs_amount,
                },
            ]
        };

        let (org_fn_ccy, _): (String, i16) = sqlx::query_as(
            "SELECT o.functional_currency, c.decimal_places FROM organizations o JOIN currencies c ON c.code = o.functional_currency WHERE o.id = $1 AND o.tenant_id = $2",
        )
        .bind(org_id)
        .bind(ctx.tenant_id)
        .fetch_one(&mut *tx)
        .await?;

        let rate = if bank_acc.currency_code == org_fn_ccy {
            Decimal::ONE
        } else {
            crate::modules::currencies::service::CurrencyService::resolve_rate_internal(
                pool,
                ctx.tenant_id,
                org_id,
                &bank_acc.currency_code,
                &org_fn_ccy,
                req.adjustment_date,
            )
            .await?
            .rate
        };

        let je_id = JournalService::post_system_journal_tx(
            &mut tx,
            ctx,
            org_id,
            SystemJournalParams {
                transaction_date: req.adjustment_date,
                posting_date: req.adjustment_date,
                currency_code: bank_acc.currency_code.clone(),
                exchange_rate: rate,
                exchange_rate_date: Some(req.adjustment_date),
                exchange_rate_source: "bank_reconciliation".to_string(),
                reference_number: req.reference.clone(),
                description: format!("Bank reconciliation adjustment: {}", req.description.trim()),
                source_type: "bank_reconciliation".to_string(),
                source_id: recon.id,
                lines: je_lines,
            },
        )
        .await?;

        let bank_gl_line_id: Uuid = sqlx::query_scalar(
            "SELECT id FROM journal_lines WHERE journal_entry_id = $1 AND account_id = $2 LIMIT 1",
        )
        .bind(je_id)
        .bind(bank_acc.gl_account_id)
        .fetch_one(&mut *tx)
        .await?;

        if let Some(btx_id) = req.bank_transaction_id {
            sqlx::query(
                r#"
                INSERT INTO bank_reconciliation_matches (
                    tenant_id, organization_id, reconciliation_id, bank_transaction_id,
                    journal_line_id, matched_amount, match_type, created_by
                )
                VALUES ($1, $2, $3, $4, $5, $6, 'adjustment', $7)
                "#,
            )
            .bind(ctx.tenant_id)
            .bind(org_id)
            .bind(recon.id)
            .bind(btx_id)
            .bind(bank_gl_line_id)
            .bind(abs_amount)
            .bind(ctx.user_id)
            .execute(&mut *tx)
            .await?;

            Self::sync_bank_tx_matched_state_tx(&mut tx, btx_id, recon.id).await?;
        }

        Self::recompute_reconciliation_totals_tx(&mut tx, recon.id).await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "bank_reconciliation.adjustment_posted",
                resource_type: "bank_reconciliation",
                resource_id: Some(recon.id),
                previous_values: None,
                new_values: Some(json!({
                    "journal_entry_id": je_id,
                    "amount": req.amount.to_string(),
                    "bank_transaction_id": req.bank_transaction_id
                })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::fetch_reconciliation_detail(pool, ctx.tenant_id, org_id, recon.id).await
    }

    pub async fn complete_reconciliation(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        reconciliation_id: Uuid,
    ) -> Result<ReconciliationDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "banking:manage").await?;

        let mut tx = pool.begin().await?;
        let recon =
            Self::fetch_reconciliation_tx(&mut tx, ctx.tenant_id, org_id, reconciliation_id)
                .await?;
        if recon.status != "in_progress" {
            return Err(AppError::Conflict(format!(
                "Reconciliation is already '{}'",
                recon.status
            )));
        }

        let (cleared_balance, difference) =
            Self::recompute_reconciliation_totals_tx(&mut tx, recon.id).await?;
        if difference != Decimal::ZERO {
            return Err(AppError::Conflict(format!(
                "Reconciliation difference must be 0.00 before completing (cleared: {}, statement ending: {}, difference: {})",
                cleared_balance, recon.statement_ending_balance, difference
            )));
        }

        sqlx::query(
            r#"
            UPDATE bank_transactions
            SET status = 'reconciled', reconciliation_id = $2
            WHERE id IN (
                SELECT bank_transaction_id FROM bank_reconciliation_matches WHERE reconciliation_id = $2
            )
              AND tenant_id = $1
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(recon.id)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            r#"
            UPDATE bank_reconciliations
            SET status = 'completed', completed_by = $2, completed_at = NOW()
            WHERE id = $1
            "#,
        )
        .bind(recon.id)
        .bind(ctx.user_id)
        .execute(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "bank_reconciliation.completed",
                resource_type: "bank_reconciliation",
                resource_id: Some(recon.id),
                previous_values: Some(json!({ "status": "in_progress" })),
                new_values: Some(json!({
                    "status": "completed",
                    "cleared_balance": cleared_balance.to_string()
                })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::fetch_reconciliation_detail(pool, ctx.tenant_id, org_id, recon.id).await
    }

    async fn sync_bank_tx_matched_state_tx(
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        bank_tx_id: Uuid,
        recon_id: Uuid,
    ) -> Result<(), AppError> {
        let total_matched: Decimal = sqlx::query_scalar(
            "SELECT COALESCE(SUM(matched_amount), 0) FROM bank_reconciliation_matches WHERE bank_transaction_id = $1",
        )
        .bind(bank_tx_id)
        .fetch_one(&mut **tx)
        .await?;

        if total_matched > Decimal::ZERO {
            sqlx::query(
                "UPDATE bank_transactions SET matched_amount = $2, status = 'matched', reconciliation_id = $3 WHERE id = $1",
            )
            .bind(bank_tx_id)
            .bind(total_matched)
            .bind(recon_id)
            .execute(&mut **tx)
            .await?;
        } else {
            sqlx::query(
                "UPDATE bank_transactions SET matched_amount = 0, status = 'unmatched', reconciliation_id = NULL WHERE id = $1",
            )
            .bind(bank_tx_id)
            .execute(&mut **tx)
            .await?;
        }
        Ok(())
    }

    async fn recompute_reconciliation_totals_tx(
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        recon_id: Uuid,
    ) -> Result<(Decimal, Decimal), AppError> {
        let (opening_balance, statement_ending_balance): (Decimal, Decimal) = sqlx::query_as(
            "SELECT opening_balance, statement_ending_balance FROM bank_reconciliations WHERE id = $1",
        )
        .bind(recon_id)
        .fetch_one(&mut **tx)
        .await?;

        let signed_cleared: Decimal = sqlx::query_scalar(
            r#"
            SELECT COALESCE(SUM(
                CASE WHEN bt.amount > 0 THEN m.matched_amount ELSE -m.matched_amount END
            ), 0)
            FROM bank_reconciliation_matches m
            JOIN bank_transactions bt ON bt.id = m.bank_transaction_id
            WHERE m.reconciliation_id = $1
            "#,
        )
        .bind(recon_id)
        .fetch_one(&mut **tx)
        .await?;

        let cleared_balance = opening_balance + signed_cleared;
        let difference = statement_ending_balance - cleared_balance;

        sqlx::query(
            "UPDATE bank_reconciliations SET cleared_balance = $2, difference = $3 WHERE id = $1",
        )
        .bind(recon_id)
        .bind(cleared_balance)
        .bind(difference)
        .execute(&mut **tx)
        .await?;

        Ok((cleared_balance, difference))
    }

    async fn fetch_bank_account(
        pool: &PgPool,
        tenant_id: Uuid,
        org_id: Uuid,
        bank_account_id: Uuid,
    ) -> Result<BankAccount, AppError> {
        sqlx::query_as::<_, BankAccount>(
            r#"
            SELECT ba.id, ba.tenant_id, ba.organization_id, ba.account_name, ba.account_code,
                   ba.bank_name, ba.account_number_last4, ba.currency_code, ba.gl_account_id,
                   coa.code AS gl_account_code, coa.name AS gl_account_name,
                   ba.opening_balance, ba.is_active, ba.created_by, ba.created_at, ba.updated_at
            FROM bank_accounts ba
            JOIN chart_of_accounts coa ON coa.id = ba.gl_account_id
            WHERE ba.id = $1 AND ba.tenant_id = $2 AND ba.organization_id = $3
            "#,
        )
        .bind(bank_account_id)
        .bind(tenant_id)
        .bind(org_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Bank account not found".to_string()))
    }

    async fn fetch_reconciliation_tx(
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        tenant_id: Uuid,
        org_id: Uuid,
        recon_id: Uuid,
    ) -> Result<BankReconciliation, AppError> {
        sqlx::query_as::<_, BankReconciliation>(
            r#"
            SELECT id, tenant_id, organization_id, bank_account_id, statement_start_date,
                   statement_end_date, opening_balance, statement_ending_balance,
                   cleared_balance, difference, status, notes, started_by, completed_by,
                   completed_at, created_at, updated_at
            FROM bank_reconciliations
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            FOR UPDATE
            "#,
        )
        .bind(recon_id)
        .bind(tenant_id)
        .bind(org_id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(|| AppError::NotFound("Bank reconciliation not found".to_string()))
    }

    async fn fetch_unmatched_bank_tx_tx(
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        tenant_id: Uuid,
        org_id: Uuid,
        bank_account_id: Uuid,
        up_to_date: NaiveDate,
    ) -> Result<Vec<BankTransaction>, AppError> {
        let rows = sqlx::query_as::<_, BankTransaction>(
            r#"
            SELECT id, tenant_id, organization_id, bank_account_id, transaction_date,
                   description, reference, amount, currency_code, external_id, status,
                   matched_amount, reconciliation_id, created_by, created_at, updated_at
            FROM bank_transactions
            WHERE tenant_id = $1 AND organization_id = $2 AND bank_account_id = $3
              AND status <> 'reconciled'
              AND ABS(amount) > matched_amount
              AND transaction_date <= $4
            ORDER BY transaction_date ASC, created_at ASC
            "#,
        )
        .bind(tenant_id)
        .bind(org_id)
        .bind(bank_account_id)
        .bind(up_to_date)
        .fetch_all(&mut **tx)
        .await?;
        Ok(rows)
    }

    async fn fetch_unreconciled_gl_lines_tx(
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        tenant_id: Uuid,
        org_id: Uuid,
        gl_account_id: Uuid,
        bank_currency: &str,
        up_to_date: NaiveDate,
    ) -> Result<Vec<UnreconciledGlLine>, AppError> {
        let rows = sqlx::query_as::<_, UnreconciledGlLine>(
            r#"
            SELECT
                jl.id AS journal_line_id,
                je.id AS journal_entry_id,
                je.journal_number,
                je.posting_date,
                COALESCE(NULLIF(jl.description, ''), je.description) AS description,
                je.reference_number,
                (CASE WHEN jl.currency_code = $4 THEN (jl.debit_amount - jl.credit_amount)
                      ELSE (jl.functional_debit - jl.functional_credit) END) AS signed_amount,
                COALESCE(SUM(m.matched_amount), 0) AS already_matched_amount,
                ABS(CASE WHEN jl.currency_code = $4 THEN (jl.debit_amount - jl.credit_amount)
                         ELSE (jl.functional_debit - jl.functional_credit) END) - COALESCE(SUM(m.matched_amount), 0) AS remaining_amount
            FROM journal_lines jl
            JOIN journal_entries je ON je.id = jl.journal_entry_id
            LEFT JOIN bank_reconciliation_matches m ON m.journal_line_id = jl.id
            WHERE jl.tenant_id = $1 AND jl.organization_id = $2 AND jl.account_id = $3
              AND je.status = 'posted'
              AND je.posting_date <= $5
            GROUP BY jl.id, je.id, je.journal_number, je.posting_date, je.description, je.reference_number
            HAVING ABS(CASE WHEN jl.currency_code = $4 THEN (jl.debit_amount - jl.credit_amount)
                            ELSE (jl.functional_debit - jl.functional_credit) END) > COALESCE(SUM(m.matched_amount), 0)
            ORDER BY je.posting_date ASC, je.journal_number ASC
            "#,
        )
        .bind(tenant_id)
        .bind(org_id)
        .bind(gl_account_id)
        .bind(bank_currency)
        .bind(up_to_date)
        .fetch_all(&mut **tx)
        .await?;
        Ok(rows)
    }

    async fn fetch_reconciliation_detail(
        pool: &PgPool,
        tenant_id: Uuid,
        org_id: Uuid,
        recon_id: Uuid,
    ) -> Result<ReconciliationDetail, AppError> {
        let reconciliation = sqlx::query_as::<_, BankReconciliation>(
            r#"
            SELECT id, tenant_id, organization_id, bank_account_id, statement_start_date,
                   statement_end_date, opening_balance, statement_ending_balance,
                   cleared_balance, difference, status, notes, started_by, completed_by,
                   completed_at, created_at, updated_at
            FROM bank_reconciliations
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            "#,
        )
        .bind(recon_id)
        .bind(tenant_id)
        .bind(org_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Bank reconciliation not found".to_string()))?;

        let bank_account =
            Self::fetch_bank_account(pool, tenant_id, org_id, reconciliation.bank_account_id)
                .await?;

        let matches = sqlx::query_as::<_, BankReconciliationMatchView>(
            r#"
            SELECT m.id, m.reconciliation_id, m.bank_transaction_id,
                   bt.transaction_date AS bank_transaction_date, bt.description AS bank_description,
                   bt.amount AS bank_amount, m.journal_line_id, je.id AS journal_entry_id,
                   je.journal_number, je.posting_date,
                   COALESCE(NULLIF(jl.description, ''), je.description) AS journal_description,
                   m.matched_amount, m.match_type, m.created_at
            FROM bank_reconciliation_matches m
            JOIN bank_transactions bt ON bt.id = m.bank_transaction_id
            JOIN journal_lines jl ON jl.id = m.journal_line_id
            JOIN journal_entries je ON je.id = jl.journal_entry_id
            WHERE m.reconciliation_id = $1
            ORDER BY bt.transaction_date ASC, m.created_at ASC
            "#,
        )
        .bind(recon_id)
        .fetch_all(pool)
        .await?;

        let mut tx = pool.begin().await?;
        let unmatched_bank_transactions = Self::fetch_unmatched_bank_tx_tx(
            &mut tx,
            tenant_id,
            org_id,
            reconciliation.bank_account_id,
            reconciliation.statement_end_date,
        )
        .await?;
        let unreconciled_gl_lines = Self::fetch_unreconciled_gl_lines_tx(
            &mut tx,
            tenant_id,
            org_id,
            bank_account.gl_account_id,
            &bank_account.currency_code,
            reconciliation.statement_end_date,
        )
        .await?;
        tx.commit().await?;

        Ok(ReconciliationDetail {
            reconciliation,
            bank_account,
            matches,
            unmatched_bank_transactions,
            unreconciled_gl_lines,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_csv_statement_and_computes_deterministic_duplicate_hashes() {
        let csv = "\
date,description,amount,reference,external_id
2026-12-10,\"Customer Wire, Acme\",1500.00,WIRE-1,ext-100
2026-12-11,Monthly Hosting,-200.50,ACH-9,
";
        let rows = parse_bank_statement_csv(csv).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].amount, Decimal::new(150000, 2));
        assert_eq!(rows[1].amount, Decimal::new(-20050, 2));

        let bank_id = Uuid::new_v4();
        let h1 = compute_import_hash(bank_id, &rows[0]);
        let h2 = compute_import_hash(bank_id, &rows[0]);
        assert_eq!(h1, h2);

        let dc_csv = "\
date,description,debit,credit,reference
2026-12-12,Bank Fee,15.00,,FEE-12
2026-12-13,Interest,,25.50,INT-12
";
        let dc_rows = parse_bank_statement_csv(dc_csv).unwrap();
        assert_eq!(dc_rows[0].amount, Decimal::new(-1500, 2));
        assert_eq!(dc_rows[1].amount, Decimal::new(2550, 2));
    }
}
