use chrono::{Datelike, NaiveDate};
use rust_decimal::Decimal;
use serde_json::json;
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;
use validator::Validate;

use crate::common::{
    context::AuthContext,
    error::AppError,
    pagination::{PaginatedResponse, PaginationParams},
};
use crate::modules::{
    audit::{model::AuditEvent, service::AuditService},
    controls::service::ControlsService,
    currencies::service::CurrencyService,
    journal_entries::model::{
        CreateJournalRequest, JournalEntry, JournalEntryDetail, JournalFilter, JournalLine,
        JournalLineInput, JournalValidationResult, ReverseJournalRequest, UpdateJournalRequest,
    },
    rbac::service::RbacService,
};

pub struct JournalService;

pub struct SystemJournalParams {
    pub transaction_date: NaiveDate,
    pub posting_date: NaiveDate,
    pub currency_code: String,
    pub exchange_rate: Decimal,
    pub exchange_rate_date: Option<NaiveDate>,
    pub exchange_rate_source: String,
    pub reference_number: Option<String>,
    pub description: String,
    pub source_type: String,
    pub source_id: Uuid,
    pub lines: Vec<JournalLineInput>,
}

pub struct ValidatedJournalTotals {
    pub total_debit: Decimal,
    pub total_credit: Decimal,
    pub functional_pairs: Vec<(Decimal, Decimal)>,
}

/// Pure deterministic double-entry validation for a set of journal lines.
pub fn validate_double_entry_lines(
    lines: &[JournalLineInput],
    exchange_rate: Decimal,
    decimal_places: u32,
) -> Result<ValidatedJournalTotals, AppError> {
    if lines.len() < 2 {
        return Err(AppError::Validation(
            "Double-entry bookkeeping requires at least 2 journal lines".to_string(),
        ));
    }
    if exchange_rate <= Decimal::ZERO {
        return Err(AppError::Validation(
            "exchange_rate must be greater than zero".to_string(),
        ));
    }

    let mut total_debit = Decimal::ZERO;
    let mut total_credit = Decimal::ZERO;
    let mut total_fn_debit = Decimal::ZERO;
    let mut total_fn_credit = Decimal::ZERO;
    let mut functional_pairs = Vec::with_capacity(lines.len());

    for (idx, line) in lines.iter().enumerate() {
        let line_no = idx + 1;
        if line.debit_amount < Decimal::ZERO || line.credit_amount < Decimal::ZERO {
            return Err(AppError::Validation(format!(
                "Line {}: amounts cannot be negative",
                line_no
            )));
        }
        let has_debit = line.debit_amount > Decimal::ZERO;
        let has_credit = line.credit_amount > Decimal::ZERO;
        if has_debit == has_credit {
            return Err(AppError::Validation(format!(
                "Line {}: specify strictly one positive debit or credit amount",
                line_no
            )));
        }

        let fn_debit = (line.debit_amount * exchange_rate).round_dp(decimal_places);
        let fn_credit = (line.credit_amount * exchange_rate).round_dp(decimal_places);

        total_debit += line.debit_amount;
        total_credit += line.credit_amount;
        total_fn_debit += fn_debit;
        total_fn_credit += fn_credit;
        functional_pairs.push((fn_debit, fn_credit));
    }

    if total_debit <= Decimal::ZERO || total_debit != total_credit {
        return Err(AppError::Validation(format!(
            "Journal entry does not balance: total debits ({}) != total credits ({})",
            total_debit, total_credit
        )));
    }

    if total_fn_debit <= Decimal::ZERO || total_fn_debit != total_fn_credit {
        return Err(AppError::Validation(format!(
            "Functional currency totals do not balance: debits ({}) != credits ({})",
            total_fn_debit, total_fn_credit
        )));
    }

    Ok(ValidatedJournalTotals {
        total_debit: total_fn_debit,
        total_credit: total_fn_credit,
        functional_pairs,
    })
}

impl JournalService {
    pub async fn list(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        filter: JournalFilter,
        pagination: PaginationParams,
    ) -> Result<PaginatedResponse<JournalEntry>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "journal:read").await?;
        let (page, per_page, offset) = pagination.normalized();
        let search_pattern = filter.search.as_ref().map(|s| format!("%{}%", s.trim()));

        let total: (i64,) = sqlx::query_as(
            r#"
            SELECT COUNT(*)
            FROM journal_entries
            WHERE tenant_id = $1 AND organization_id = $2
              AND ($3::text IS NULL OR status = $3)
              AND ($4::uuid IS NULL OR period_id = $4)
              AND ($5::text IS NULL OR journal_number ILIKE $5 OR description ILIKE $5 OR reference_number ILIKE $5)
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&filter.status)
        .bind(filter.period_id)
        .bind(&search_pattern)
        .fetch_one(pool)
        .await?;

        let items = sqlx::query_as::<_, JournalEntry>(
            r#"
            SELECT id, tenant_id, organization_id, journal_number, transaction_date, posting_date,
                   period_id, currency_code, exchange_rate, exchange_rate_date, exchange_rate_source, reference_number, description,
                   source_type, source_id, reversed_journal_id, reversed_by_journal_id,
                   status, total_debit, total_credit, created_by, approved_by, approved_at,
                   posted_by, posted_at, created_at, updated_at
            FROM journal_entries
            WHERE tenant_id = $1 AND organization_id = $2
              AND ($3::text IS NULL OR status = $3)
              AND ($4::uuid IS NULL OR period_id = $4)
              AND ($5::text IS NULL OR journal_number ILIKE $5 OR description ILIKE $5 OR reference_number ILIKE $5)
            ORDER BY posting_date DESC, created_at DESC
            LIMIT $6 OFFSET $7
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&filter.status)
        .bind(filter.period_id)
        .bind(&search_pattern)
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

    pub async fn get(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        journal_id: Uuid,
    ) -> Result<JournalEntryDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "journal:read").await?;
        let entry = Self::fetch_entry(pool, ctx.tenant_id, org_id, journal_id).await?;
        let lines = Self::fetch_lines(pool, journal_id).await?;
        Ok(JournalEntryDetail { entry, lines })
    }

    pub async fn create(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: CreateJournalRequest,
    ) -> Result<JournalEntryDetail, AppError> {
        req.validate()?;
        RbacService::require_permission(pool, ctx, Some(org_id), "journal:create").await?;

        let mut tx = pool.begin().await?;

        let (org_currency, decimal_places): (String, i16) = sqlx::query_as(
            r#"
            SELECT o.functional_currency, c.decimal_places
            FROM organizations o
            JOIN currencies c ON c.code = o.functional_currency
            WHERE o.id = $1 AND o.tenant_id = $2
            "#,
        )
        .bind(org_id)
        .bind(ctx.tenant_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::NotFound("Organization not found".to_string()))?;

        let currency_code = req
            .currency_code
            .map(|c| c.to_uppercase())
            .unwrap_or_else(|| org_currency.clone());

        let (exchange_rate, rate_date, rate_source) = if currency_code == org_currency {
            (Decimal::ONE, req.transaction_date, "functional".to_string())
        } else if let Some(manual_rate) = req.exchange_rate {
            (manual_rate, req.transaction_date, "manual".to_string())
        } else {
            let resolved = CurrencyService::resolve_rate_internal(
                pool,
                ctx.tenant_id,
                org_id,
                &currency_code,
                &org_currency,
                req.transaction_date,
            )
            .await?;
            (resolved.rate, resolved.effective_date, resolved.source)
        };

        let ValidatedJournalTotals {
            total_debit,
            total_credit,
            functional_pairs,
        } = validate_double_entry_lines(&req.lines, exchange_rate, decimal_places as u32)?;

        let posting_date = req.posting_date.unwrap_or(req.transaction_date);
        let period_id =
            Self::resolve_period_tx(&mut tx, ctx.tenant_id, org_id, posting_date, req.period_id)
                .await?;
        Self::validate_accounts_tx(&mut tx, ctx.tenant_id, org_id, &req.lines, &currency_code)
            .await?;

        let journal_number = Self::next_journal_number_tx(&mut tx, org_id, posting_date).await?;

        let entry = sqlx::query_as::<_, JournalEntry>(
            r#"
            INSERT INTO journal_entries (
                tenant_id, organization_id, journal_number, transaction_date, posting_date,
                period_id, currency_code, exchange_rate, exchange_rate_date, exchange_rate_source,
                reference_number, description, source_type, status, total_debit, total_credit, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, 'manual', 'draft', $13, $14, $15)
            RETURNING id, tenant_id, organization_id, journal_number, transaction_date, posting_date,
                      period_id, currency_code, exchange_rate, exchange_rate_date, exchange_rate_source,
                      reference_number, description, source_type, source_id, reversed_journal_id,
                      reversed_by_journal_id, status, total_debit, total_credit, created_by,
                      approved_by, approved_at, posted_by, posted_at, created_at, updated_at
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&journal_number)
        .bind(req.transaction_date)
        .bind(posting_date)
        .bind(period_id)
        .bind(&currency_code)
        .bind(exchange_rate)
        .bind(rate_date)
        .bind(&rate_source)
        .bind(req.reference_number.as_deref())
        .bind(req.description.trim())
        .bind(total_debit)
        .bind(total_credit)
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        Self::insert_lines_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            entry.id,
            &currency_code,
            &req.lines,
            &functional_pairs,
        )
        .await?;

        let lines = Self::fetch_lines_tx(&mut tx, entry.id).await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "journal.created",
                resource_type: "journal_entry",
                resource_id: Some(entry.id),
                previous_values: None,
                new_values: Some(json!({
                    "journal_number": entry.journal_number,
                    "total_debit": entry.total_debit.to_string(),
                    "total_credit": entry.total_credit.to_string(),
                    "status": entry.status
                })),
            },
        )
        .await?;

        tx.commit().await?;
        Ok(JournalEntryDetail { entry, lines })
    }

    pub async fn update(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        journal_id: Uuid,
        req: UpdateJournalRequest,
    ) -> Result<JournalEntryDetail, AppError> {
        req.validate()?;
        RbacService::require_permission(pool, ctx, Some(org_id), "journal:update").await?;

        let mut tx = pool.begin().await?;
        let prev =
            Self::fetch_entry_for_update_tx(&mut tx, ctx.tenant_id, org_id, journal_id).await?;

        if prev.status != "draft" {
            return Err(AppError::Conflict(format!(
                "Only draft journals can be edited (current status: '{}')",
                prev.status
            )));
        }

        let transaction_date = req.transaction_date.unwrap_or(prev.transaction_date);
        let posting_date = req.posting_date.unwrap_or(prev.posting_date);
        let period_id = Self::resolve_period_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            posting_date,
            req.period_id.or(Some(prev.period_id)),
        )
        .await?;

        let (total_debit, total_credit) = if let Some(ref new_lines) = req.lines {
            let decimal_places: i16 = sqlx::query_scalar(
                "SELECT c.decimal_places FROM organizations o JOIN currencies c ON c.code = o.functional_currency WHERE o.id = $1",
            )
            .bind(org_id)
            .fetch_one(&mut *tx)
            .await?;

            let validated =
                validate_double_entry_lines(new_lines, prev.exchange_rate, decimal_places as u32)?;
            Self::validate_accounts_tx(
                &mut tx,
                ctx.tenant_id,
                org_id,
                new_lines,
                &prev.currency_code,
            )
            .await?;

            sqlx::query("DELETE FROM journal_lines WHERE journal_entry_id = $1")
                .bind(journal_id)
                .execute(&mut *tx)
                .await?;

            Self::insert_lines_tx(
                &mut tx,
                ctx.tenant_id,
                org_id,
                journal_id,
                &prev.currency_code,
                new_lines,
                &validated.functional_pairs,
            )
            .await?;
            (validated.total_debit, validated.total_credit)
        } else {
            (prev.total_debit, prev.total_credit)
        };

        let entry = sqlx::query_as::<_, JournalEntry>(
            r#"
            UPDATE journal_entries
            SET transaction_date = $4,
                posting_date = $5,
                period_id = $6,
                reference_number = $7,
                description = $8,
                total_debit = $9,
                total_credit = $10
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            RETURNING id, tenant_id, organization_id, journal_number, transaction_date, posting_date,
                      period_id, currency_code, exchange_rate, exchange_rate_date, exchange_rate_source, reference_number, description,
                      source_type, source_id, reversed_journal_id, reversed_by_journal_id,
                      status, total_debit, total_credit, created_by, approved_by, approved_at,
                      posted_by, posted_at, created_at, updated_at
            "#,
        )
        .bind(journal_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(transaction_date)
        .bind(posting_date)
        .bind(period_id)
        .bind(req.reference_number.or(prev.reference_number.clone()))
        .bind(req.description.as_deref().map(str::trim).unwrap_or(&prev.description))
        .bind(total_debit)
        .bind(total_credit)
        .fetch_one(&mut *tx)
        .await?;

        let lines = Self::fetch_lines_tx(&mut tx, journal_id).await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "journal.updated",
                resource_type: "journal_entry",
                resource_id: Some(journal_id),
                previous_values: Some(json!({ "total_debit": prev.total_debit.to_string() })),
                new_values: Some(json!({ "total_debit": entry.total_debit.to_string() })),
            },
        )
        .await?;

        tx.commit().await?;
        Ok(JournalEntryDetail { entry, lines })
    }

    pub async fn validate(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        journal_id: Uuid,
    ) -> Result<JournalValidationResult, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "journal:read").await?;
        let entry = Self::fetch_entry(pool, ctx.tenant_id, org_id, journal_id).await?;
        let lines = Self::fetch_lines(pool, journal_id).await?;

        let mut errors = Vec::new();
        if lines.len() < 2 {
            errors.push("Double-entry requires at least 2 lines".to_string());
        }

        let sum_debit: Decimal = lines.iter().map(|l| l.functional_debit).sum();
        let sum_credit: Decimal = lines.iter().map(|l| l.functional_credit).sum();
        if sum_debit <= Decimal::ZERO || sum_debit != sum_credit {
            errors.push(format!(
                "Debits ({}) do not equal Credits ({})",
                sum_debit, sum_credit
            ));
        }

        let period_status: String = sqlx::query_scalar(
            "SELECT status FROM accounting_periods WHERE id = $1 AND organization_id = $2",
        )
        .bind(entry.period_id)
        .bind(org_id)
        .fetch_one(pool)
        .await?;

        if period_status != "open" {
            errors.push(format!(
                "Accounting period is '{}' and cannot accept postings",
                period_status
            ));
        }

        Ok(JournalValidationResult {
            is_valid: errors.is_empty(),
            total_debit: sum_debit,
            total_credit: sum_credit,
            line_count: lines.len(),
            errors,
        })
    }

    pub async fn submit(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        journal_id: Uuid,
    ) -> Result<JournalEntry, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "journal:submit").await?;
        let mut tx = pool.begin().await?;
        let prev =
            Self::fetch_entry_for_update_tx(&mut tx, ctx.tenant_id, org_id, journal_id).await?;

        if prev.status != "draft" {
            return Err(AppError::Conflict(format!(
                "Only draft journals can be submitted (status: '{}')",
                prev.status
            )));
        }

        let updated = sqlx::query_as::<_, JournalEntry>(
            r#"
            UPDATE journal_entries
            SET status = 'pending_approval'
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            RETURNING id, tenant_id, organization_id, journal_number, transaction_date, posting_date,
                      period_id, currency_code, exchange_rate, exchange_rate_date, exchange_rate_source, reference_number, description,
                      source_type, source_id, reversed_journal_id, reversed_by_journal_id,
                      status, total_debit, total_credit, created_by, approved_by, approved_at,
                      posted_by, posted_at, created_at, updated_at
            "#,
        )
        .bind(journal_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_one(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "journal.submitted",
                resource_type: "journal_entry",
                resource_id: Some(journal_id),
                previous_values: Some(json!({ "status": prev.status })),
                new_values: Some(json!({ "status": "pending_approval" })),
            },
        )
        .await?;

        tx.commit().await?;
        Ok(updated)
    }

    pub async fn approve(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        journal_id: Uuid,
    ) -> Result<JournalEntry, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "journal:approve").await?;
        let mut tx = pool.begin().await?;
        let prev =
            Self::fetch_entry_for_update_tx(&mut tx, ctx.tenant_id, org_id, journal_id).await?;

        if !matches!(prev.status.as_str(), "draft" | "pending_approval") {
            return Err(AppError::Conflict(format!(
                "Cannot approve journal in status '{}'",
                prev.status
            )));
        }

        let updated = sqlx::query_as::<_, JournalEntry>(
            r#"
            UPDATE journal_entries
            SET status = 'approved', approved_by = $4, approved_at = NOW()
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            RETURNING id, tenant_id, organization_id, journal_number, transaction_date, posting_date,
                      period_id, currency_code, exchange_rate, exchange_rate_date, exchange_rate_source, reference_number, description,
                      source_type, source_id, reversed_journal_id, reversed_by_journal_id,
                      status, total_debit, total_credit, created_by, approved_by, approved_at,
                      posted_by, posted_at, created_at, updated_at
            "#,
        )
        .bind(journal_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "journal.approved",
                resource_type: "journal_entry",
                resource_id: Some(journal_id),
                previous_values: Some(json!({ "status": prev.status })),
                new_values: Some(json!({ "status": "approved" })),
            },
        )
        .await?;

        tx.commit().await?;
        Ok(updated)
    }

    pub async fn post(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        journal_id: Uuid,
    ) -> Result<JournalEntryDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "journal:post").await?;
        let mut tx = pool.begin().await?;
        let prev =
            Self::fetch_entry_for_update_tx(&mut tx, ctx.tenant_id, org_id, journal_id).await?;

        if prev.status == "posted" || prev.status == "reversed" {
            return Err(AppError::Conflict(format!(
                "Journal is already '{}'",
                prev.status
            )));
        }

        let require_approval: bool = sqlx::query_scalar(
            "SELECT require_journal_approval FROM organization_settings WHERE organization_id = $1 AND tenant_id = $2",
        )
        .bind(org_id)
        .bind(ctx.tenant_id)
        .fetch_one(&mut *tx)
        .await?;

        if require_approval && prev.status != "approved" {
            return Err(AppError::Conflict(
                "Organization policy requires approval before posting this journal entry"
                    .to_string(),
            ));
        }

        // Verify open accounting period before DB trigger fires so user gets a clean 422/409
        let (period_status, p_start, p_end): (String, NaiveDate, NaiveDate) = sqlx::query_as(
            "SELECT status, start_date, end_date FROM accounting_periods WHERE id = $1 AND organization_id = $2",
        )
        .bind(prev.period_id)
        .bind(org_id)
        .fetch_one(&mut *tx)
        .await?;

        if period_status != "open" {
            return Err(AppError::Conflict(format!(
                "Cannot post into '{}' accounting period",
                period_status
            )));
        }
        if prev.posting_date < p_start || prev.posting_date > p_end {
            return Err(AppError::Validation(
                "Posting date falls outside the assigned accounting period".to_string(),
            ));
        }

        ControlsService::assert_module_unlocked_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            ControlsService::module_for_source_type(&prev.source_type),
            prev.posting_date,
        )
        .await?;

        let lines = Self::fetch_lines_tx(&mut tx, journal_id).await?;
        if lines.len() < 2 {
            return Err(AppError::Validation(
                "Double-entry requires at least 2 journal lines".to_string(),
            ));
        }
        let sum_debit: Decimal = lines.iter().map(|l| l.functional_debit).sum();
        let sum_credit: Decimal = lines.iter().map(|l| l.functional_credit).sum();
        if sum_debit <= Decimal::ZERO || sum_debit != sum_credit {
            return Err(AppError::Validation(format!(
                "Journal does not balance: debits ({}) != credits ({})",
                sum_debit, sum_credit
            )));
        }

        // PostgreSQL trigger `trigger_enforce_journal_invariants` independently verifies invariants here.
        let posted = sqlx::query_as::<_, JournalEntry>(
            r#"
            UPDATE journal_entries
            SET status = 'posted', posted_by = $4, posted_at = NOW()
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            RETURNING id, tenant_id, organization_id, journal_number, transaction_date, posting_date,
                      period_id, currency_code, exchange_rate, exchange_rate_date, exchange_rate_source, reference_number, description,
                      source_type, source_id, reversed_journal_id, reversed_by_journal_id,
                      status, total_debit, total_credit, created_by, approved_by, approved_at,
                      posted_by, posted_at, created_at, updated_at
            "#,
        )
        .bind(journal_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "journal.posted",
                resource_type: "journal_entry",
                resource_id: Some(journal_id),
                previous_values: Some(json!({ "status": prev.status })),
                new_values: Some(json!({
                    "status": "posted",
                    "journal_number": posted.journal_number,
                    "total_debit": posted.total_debit.to_string(),
                    "total_credit": posted.total_credit.to_string()
                })),
            },
        )
        .await?;

        tx.commit().await?;
        Ok(JournalEntryDetail {
            entry: posted,
            lines,
        })
    }

    /// Reverses a posted journal entry by creating and posting a balancing mirror entry.
    pub async fn reverse(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        journal_id: Uuid,
        req: ReverseJournalRequest,
    ) -> Result<JournalEntryDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "journal:reverse").await?;

        let mut tx = pool.begin().await?;
        let detail = Self::reverse_tx(&mut tx, ctx, org_id, journal_id, req).await?;
        tx.commit().await?;
        Ok(detail)
    }

    /// Reverses a posted journal entry inside an existing transaction (shared by manual reversals and AR/AP cancellations).
    pub(crate) async fn reverse_tx(
        tx: &mut Transaction<'_, Postgres>,
        ctx: &AuthContext,
        org_id: Uuid,
        journal_id: Uuid,
        req: ReverseJournalRequest,
    ) -> Result<JournalEntryDetail, AppError> {
        let orig = Self::fetch_entry_for_update_tx(tx, ctx.tenant_id, org_id, journal_id).await?;

        if orig.status != "posted" {
            return Err(AppError::Conflict(format!(
                "Only posted journals can be reversed (status: '{}')",
                orig.status
            )));
        }

        let orig_lines = Self::fetch_lines_tx(tx, journal_id).await?;
        let rev_date = req.reversal_date.unwrap_or(orig.posting_date);
        let rev_period_id =
            Self::resolve_period_tx(tx, ctx.tenant_id, org_id, rev_date, None).await?;

        let period_status: String = sqlx::query_scalar(
            "SELECT status FROM accounting_periods WHERE id = $1 AND organization_id = $2",
        )
        .bind(rev_period_id)
        .bind(org_id)
        .fetch_one(&mut **tx)
        .await?;
        if period_status != "open" {
            return Err(AppError::Conflict(format!(
                "Target reversal period is '{}' and cannot accept postings",
                period_status
            )));
        }

        let rev_number = Self::next_journal_number_tx(tx, org_id, rev_date).await?;
        let desc = match req.reason {
            Some(r) if !r.trim().is_empty() => {
                format!("Reversal of {}: {}", orig.journal_number, r.trim())
            }
            _ => format!("Reversal of {}", orig.journal_number),
        };

        // Insert reversing entry as draft first so lines exist before 'posted' trigger fires
        let rev_entry = sqlx::query_as::<_, JournalEntry>(
            r#"
            INSERT INTO journal_entries (
                tenant_id, organization_id, journal_number, transaction_date, posting_date,
                period_id, currency_code, exchange_rate, exchange_rate_date, exchange_rate_source,
                reference_number, description, source_type, reversed_journal_id, status,
                total_debit, total_credit, created_by, approved_by, approved_at
            )
            VALUES (
                $1, $2, $3, $4, $4, $5, $6, $7, $8, $9,
                $10, $11, 'reversal', $12, 'approved',
                $13, $14, $15, $15, NOW()
            )
            RETURNING id, tenant_id, organization_id, journal_number, transaction_date, posting_date,
                      period_id, currency_code, exchange_rate, exchange_rate_date, exchange_rate_source,
                      reference_number, description, source_type, source_id, reversed_journal_id,
                      reversed_by_journal_id, status, total_debit, total_credit, created_by,
                      approved_by, approved_at, posted_by, posted_at, created_at, updated_at
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&rev_number)
        .bind(rev_date)
        .bind(rev_period_id)
        .bind(&orig.currency_code)
        .bind(orig.exchange_rate)
        .bind(orig.exchange_rate_date)
        .bind(&orig.exchange_rate_source)
        .bind(&orig.reference_number)
        .bind(&desc)
        .bind(orig.id)
        .bind(orig.total_credit)
        .bind(orig.total_debit)
        .bind(ctx.user_id)
        .fetch_one(&mut **tx)
        .await?;

        // Swap debits and credits on every line
        for (idx, l) in orig_lines.iter().enumerate() {
            sqlx::query(
                r#"
                INSERT INTO journal_lines (
                    tenant_id, organization_id, journal_entry_id, line_number, account_id,
                    description, currency_code, debit_amount, credit_amount,
                    functional_debit, functional_credit
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
                "#,
            )
            .bind(ctx.tenant_id)
            .bind(org_id)
            .bind(rev_entry.id)
            .bind((idx + 1) as i32)
            .bind(l.account_id)
            .bind(format!("Reversal: {}", l.description))
            .bind(&l.currency_code)
            .bind(l.credit_amount)
            .bind(l.debit_amount)
            .bind(l.functional_credit)
            .bind(l.functional_debit)
            .execute(&mut **tx)
            .await?;
        }

        // Post reversing entry
        let rev_posted = sqlx::query_as::<_, JournalEntry>(
            r#"
            UPDATE journal_entries
            SET status = 'posted', posted_by = $4, posted_at = NOW()
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            RETURNING id, tenant_id, organization_id, journal_number, transaction_date, posting_date,
                      period_id, currency_code, exchange_rate, exchange_rate_date, exchange_rate_source, reference_number, description,
                      source_type, source_id, reversed_journal_id, reversed_by_journal_id,
                      status, total_debit, total_credit, created_by, approved_by, approved_at,
                      posted_by, posted_at, created_at, updated_at
            "#,
        )
        .bind(rev_entry.id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(ctx.user_id)
        .fetch_one(&mut **tx)
        .await?;

        // Mark original journal as reversed (allowed by trigger_enforce_journal_invariants)
        sqlx::query(
            r#"
            UPDATE journal_entries
            SET status = 'reversed', reversed_by_journal_id = $4
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            "#,
        )
        .bind(orig.id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(rev_posted.id)
        .execute(&mut **tx)
        .await?;

        let rev_lines = Self::fetch_lines_tx(tx, rev_posted.id).await?;

        AuditService::record(
            &mut **tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "journal.reversed",
                resource_type: "journal_entry",
                resource_id: Some(orig.id),
                previous_values: Some(json!({ "status": "posted" })),
                new_values: Some(json!({
                    "status": "reversed",
                    "reversal_journal_id": rev_posted.id,
                    "reversal_journal_number": rev_posted.journal_number
                })),
            },
        )
        .await?;

        Ok(JournalEntryDetail {
            entry: rev_posted,
            lines: rev_lines,
        })
    }

    /// Creates, validates, and atomically posts a double-entry system journal inside an existing transaction.
    pub(crate) async fn post_system_journal_tx(
        tx: &mut Transaction<'_, Postgres>,
        ctx: &AuthContext,
        org_id: Uuid,
        params: SystemJournalParams,
    ) -> Result<Uuid, AppError> {
        let period_id =
            Self::resolve_period_tx(tx, ctx.tenant_id, org_id, params.posting_date, None).await?;
        let period_status: String = sqlx::query_scalar(
            "SELECT status FROM accounting_periods WHERE id = $1 AND organization_id = $2",
        )
        .bind(period_id)
        .bind(org_id)
        .fetch_one(&mut **tx)
        .await?;
        if period_status != "open" {
            return Err(AppError::Conflict(format!(
                "Accounting period is '{}' and cannot accept postings",
                period_status
            )));
        }

        ControlsService::assert_module_unlocked_tx(
            tx,
            ctx.tenant_id,
            org_id,
            ControlsService::module_for_source_type(&params.source_type),
            params.posting_date,
        )
        .await?;

        Self::validate_accounts_tx(
            tx,
            ctx.tenant_id,
            org_id,
            &params.lines,
            &params.currency_code,
        )
        .await?;

        let fn_dp: i16 = sqlx::query_scalar(
            r#"
            SELECT c.decimal_places
            FROM organizations o
            JOIN currencies c ON c.code = o.functional_currency
            WHERE o.id = $1 AND o.tenant_id = $2
            "#,
        )
        .bind(org_id)
        .bind(ctx.tenant_id)
        .fetch_one(&mut **tx)
        .await?;

        let mut functional_pairs: Vec<(Decimal, Decimal)> = params
            .lines
            .iter()
            .map(|l| {
                (
                    (l.debit_amount * params.exchange_rate).round_dp(fn_dp as u32),
                    (l.credit_amount * params.exchange_rate).round_dp(fn_dp as u32),
                )
            })
            .collect();

        // Reconcile any multi-line FX rounding residual on the largest balancing line so functional debits == functional credits.
        let sum_fn_debit: Decimal = functional_pairs.iter().map(|(d, _)| *d).sum();
        let sum_fn_credit: Decimal = functional_pairs.iter().map(|(_, c)| *c).sum();
        let fn_diff = sum_fn_debit - sum_fn_credit;
        if fn_diff != Decimal::ZERO {
            if fn_diff > Decimal::ZERO {
                if let Some((idx, _)) = functional_pairs
                    .iter()
                    .enumerate()
                    .filter(|(_, (_, c))| *c > Decimal::ZERO)
                    .max_by_key(|(_, (_, c))| *c)
                {
                    functional_pairs[idx].1 += fn_diff;
                }
            } else if let Some((idx, _)) = functional_pairs
                .iter()
                .enumerate()
                .filter(|(_, (d, _))| *d > Decimal::ZERO)
                .max_by_key(|(_, (d, _))| *d)
            {
                functional_pairs[idx].0 += fn_diff.abs();
            }
        }

        let total_debit: Decimal = params.lines.iter().map(|l| l.debit_amount).sum();
        let total_credit: Decimal = params.lines.iter().map(|l| l.credit_amount).sum();
        if total_debit <= Decimal::ZERO || total_debit != total_credit {
            return Err(AppError::Validation(format!(
                "System journal does not balance: debits ({}) != credits ({})",
                total_debit, total_credit
            )));
        }

        let journal_number = Self::next_journal_number_tx(tx, org_id, params.posting_date).await?;

        let entry_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO journal_entries (
                tenant_id, organization_id, journal_number, transaction_date, posting_date,
                period_id, currency_code, exchange_rate, exchange_rate_date, exchange_rate_source,
                reference_number, description, source_type, source_id, status,
                total_debit, total_credit, created_by, approved_by, approved_at
            )
            VALUES (
                $1, $2, $3, $4, $5,
                $6, $7, $8, $9, $10,
                $11, $12, $13, $14, 'approved',
                $15, $16, $17, $17, NOW()
            )
            RETURNING id
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&journal_number)
        .bind(params.transaction_date)
        .bind(params.posting_date)
        .bind(period_id)
        .bind(&params.currency_code)
        .bind(params.exchange_rate)
        .bind(params.exchange_rate_date)
        .bind(&params.exchange_rate_source)
        .bind(&params.reference_number)
        .bind(params.description.trim())
        .bind(&params.source_type)
        .bind(params.source_id)
        .bind(total_debit)
        .bind(total_credit)
        .bind(ctx.user_id)
        .fetch_one(&mut **tx)
        .await?;

        Self::insert_lines_tx(
            tx,
            ctx.tenant_id,
            org_id,
            entry_id,
            &params.currency_code,
            &params.lines,
            &functional_pairs,
        )
        .await?;

        sqlx::query(
            "UPDATE journal_entries SET status = 'posted', posted_by = $2, posted_at = NOW() WHERE id = $1",
        )
        .bind(entry_id)
        .bind(ctx.user_id)
        .execute(&mut **tx)
        .await?;

        AuditService::record(
            &mut **tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "journal.posted",
                resource_type: "journal_entry",
                resource_id: Some(entry_id),
                previous_values: None,
                new_values: Some(json!({
                    "journal_number": journal_number,
                    "source_type": params.source_type,
                    "source_id": params.source_id,
                    "total_debit": total_debit.to_string(),
                    "total_credit": total_credit.to_string()
                })),
            },
        )
        .await?;

        Ok(entry_id)
    }

    pub async fn delete_draft(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        journal_id: Uuid,
    ) -> Result<(), AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "journal:delete_draft").await?;

        let mut tx = pool.begin().await?;
        let prev =
            Self::fetch_entry_for_update_tx(&mut tx, ctx.tenant_id, org_id, journal_id).await?;

        if prev.status != "draft" {
            return Err(AppError::Conflict(format!(
                "Only draft journals can be deleted (status: '{}')",
                prev.status
            )));
        }

        sqlx::query(
            "DELETE FROM journal_entries WHERE id = $1 AND tenant_id = $2 AND organization_id = $3",
        )
        .bind(journal_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .execute(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "journal.draft_deleted",
                resource_type: "journal_entry",
                resource_id: Some(journal_id),
                previous_values: Some(json!({ "journal_number": prev.journal_number })),
                new_values: None,
            },
        )
        .await?;

        tx.commit().await?;
        Ok(())
    }

    async fn resolve_period_tx(
        tx: &mut Transaction<'_, Postgres>,
        tenant_id: Uuid,
        org_id: Uuid,
        posting_date: NaiveDate,
        explicit_period_id: Option<Uuid>,
    ) -> Result<Uuid, AppError> {
        let period_id: Option<Uuid> = match explicit_period_id {
            Some(pid) => {
                sqlx::query_scalar(
                    r#"
                SELECT id FROM accounting_periods
                WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
                  AND $4 BETWEEN start_date AND end_date
                "#,
                )
                .bind(pid)
                .bind(tenant_id)
                .bind(org_id)
                .bind(posting_date)
                .fetch_optional(&mut **tx)
                .await?
            }
            None => {
                sqlx::query_scalar(
                    r#"
                SELECT id FROM accounting_periods
                WHERE tenant_id = $1 AND organization_id = $2
                  AND $3 BETWEEN start_date AND end_date
                ORDER BY (end_date - start_date) ASC
                LIMIT 1
                "#,
                )
                .bind(tenant_id)
                .bind(org_id)
                .bind(posting_date)
                .fetch_optional(&mut **tx)
                .await?
            }
        };

        period_id.ok_or_else(|| {
            AppError::Validation(format!(
                "No accounting period covers posting_date '{}'",
                posting_date
            ))
        })
    }

    async fn validate_accounts_tx(
        tx: &mut Transaction<'_, Postgres>,
        tenant_id: Uuid,
        org_id: Uuid,
        lines: &[JournalLineInput],
        journal_currency: &str,
    ) -> Result<(), AppError> {
        for (idx, line) in lines.iter().enumerate() {
            let row: Option<(bool, Option<String>)> = sqlx::query_as(
                r#"
                SELECT is_active, currency_code
                FROM chart_of_accounts
                WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
                "#,
            )
            .bind(line.account_id)
            .bind(tenant_id)
            .bind(org_id)
            .fetch_optional(&mut **tx)
            .await?;

            let (is_active, acc_currency) = row.ok_or_else(|| {
                AppError::Validation(format!(
                    "Line {}: account does not exist in this organization",
                    idx + 1
                ))
            })?;

            if !is_active {
                return Err(AppError::Validation(format!(
                    "Line {}: account is inactive/archived",
                    idx + 1
                )));
            }

            if let Some(req_ccy) = acc_currency {
                if req_ccy != journal_currency {
                    return Err(AppError::Validation(format!(
                        "Line {}: account is restricted to currency '{}' (got '{}')",
                        idx + 1,
                        req_ccy,
                        journal_currency
                    )));
                }
            }
        }
        Ok(())
    }

    async fn next_journal_number_tx(
        tx: &mut Transaction<'_, Postgres>,
        org_id: Uuid,
        posting_date: NaiveDate,
    ) -> Result<String, AppError> {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM journal_entries WHERE organization_id = $1 AND EXTRACT(YEAR FROM posting_date) = $2",
        )
        .bind(org_id)
        .bind(posting_date.year())
        .fetch_one(&mut **tx)
        .await?;

        let mut seq = count + 1;
        loop {
            let candidate = format!("JE-{}-{:05}", posting_date.year(), seq);
            let exists: Option<Uuid> = sqlx::query_scalar(
                "SELECT id FROM journal_entries WHERE organization_id = $1 AND journal_number = $2",
            )
            .bind(org_id)
            .bind(&candidate)
            .fetch_optional(&mut **tx)
            .await?;
            if exists.is_none() {
                return Ok(candidate);
            }
            seq += 1;
        }
    }

    async fn insert_lines_tx(
        tx: &mut Transaction<'_, Postgres>,
        tenant_id: Uuid,
        org_id: Uuid,
        journal_entry_id: Uuid,
        currency_code: &str,
        lines: &[JournalLineInput],
        functional_pairs: &[(Decimal, Decimal)],
    ) -> Result<(), AppError> {
        for (idx, (line, (fn_debit, fn_credit))) in
            lines.iter().zip(functional_pairs.iter()).enumerate()
        {
            sqlx::query(
                r#"
                INSERT INTO journal_lines (
                    tenant_id, organization_id, journal_entry_id, line_number, account_id,
                    description, currency_code, debit_amount, credit_amount,
                    functional_debit, functional_credit
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
                "#,
            )
            .bind(tenant_id)
            .bind(org_id)
            .bind(journal_entry_id)
            .bind((idx + 1) as i32)
            .bind(line.account_id)
            .bind(line.description.as_deref().unwrap_or(""))
            .bind(currency_code)
            .bind(line.debit_amount)
            .bind(line.credit_amount)
            .bind(fn_debit)
            .bind(fn_credit)
            .execute(&mut **tx)
            .await?;
        }
        Ok(())
    }

    async fn fetch_entry(
        pool: &PgPool,
        tenant_id: Uuid,
        org_id: Uuid,
        journal_id: Uuid,
    ) -> Result<JournalEntry, AppError> {
        sqlx::query_as::<_, JournalEntry>(
            r#"
            SELECT id, tenant_id, organization_id, journal_number, transaction_date, posting_date,
                   period_id, currency_code, exchange_rate, exchange_rate_date, exchange_rate_source, reference_number, description,
                   source_type, source_id, reversed_journal_id, reversed_by_journal_id,
                   status, total_debit, total_credit, created_by, approved_by, approved_at,
                   posted_by, posted_at, created_at, updated_at
            FROM journal_entries
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            "#,
        )
        .bind(journal_id)
        .bind(tenant_id)
        .bind(org_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Journal entry not found".to_string()))
    }

    async fn fetch_entry_for_update_tx(
        tx: &mut Transaction<'_, Postgres>,
        tenant_id: Uuid,
        org_id: Uuid,
        journal_id: Uuid,
    ) -> Result<JournalEntry, AppError> {
        sqlx::query_as::<_, JournalEntry>(
            r#"
            SELECT id, tenant_id, organization_id, journal_number, transaction_date, posting_date,
                   period_id, currency_code, exchange_rate, exchange_rate_date, exchange_rate_source, reference_number, description,
                   source_type, source_id, reversed_journal_id, reversed_by_journal_id,
                   status, total_debit, total_credit, created_by, approved_by, approved_at,
                   posted_by, posted_at, created_at, updated_at
            FROM journal_entries
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            FOR UPDATE
            "#,
        )
        .bind(journal_id)
        .bind(tenant_id)
        .bind(org_id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(|| AppError::NotFound("Journal entry not found".to_string()))
    }

    async fn fetch_lines(pool: &PgPool, journal_id: Uuid) -> Result<Vec<JournalLine>, AppError> {
        let lines = sqlx::query_as::<_, JournalLine>(
            r#"
            SELECT jl.id, jl.tenant_id, jl.organization_id, jl.journal_entry_id, jl.line_number,
                   jl.account_id, coa.code AS account_code, coa.name AS account_name,
                   jl.description, jl.currency_code, jl.debit_amount, jl.credit_amount,
                   jl.functional_debit, jl.functional_credit, jl.created_at
            FROM journal_lines jl
            JOIN chart_of_accounts coa ON coa.id = jl.account_id
            WHERE jl.journal_entry_id = $1
            ORDER BY jl.line_number ASC
            "#,
        )
        .bind(journal_id)
        .fetch_all(pool)
        .await?;
        Ok(lines)
    }

    async fn fetch_lines_tx(
        tx: &mut Transaction<'_, Postgres>,
        journal_id: Uuid,
    ) -> Result<Vec<JournalLine>, AppError> {
        let lines = sqlx::query_as::<_, JournalLine>(
            r#"
            SELECT jl.id, jl.tenant_id, jl.organization_id, jl.journal_entry_id, jl.line_number,
                   jl.account_id, coa.code AS account_code, coa.name AS account_name,
                   jl.description, jl.currency_code, jl.debit_amount, jl.credit_amount,
                   jl.functional_debit, jl.functional_credit, jl.created_at
            FROM journal_lines jl
            JOIN chart_of_accounts coa ON coa.id = jl.account_id
            WHERE jl.journal_entry_id = $1
            ORDER BY jl.line_number ASC
            "#,
        )
        .bind(journal_id)
        .fetch_all(&mut **tx)
        .await?;
        Ok(lines)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_single_line_and_unbalanced_journals() {
        let a1 = Uuid::new_v4();
        let a2 = Uuid::new_v4();

        // Fewer than 2 lines
        assert!(validate_double_entry_lines(
            &[JournalLineInput {
                account_id: a1,
                description: None,
                debit_amount: Decimal::new(10000, 2),
                credit_amount: Decimal::ZERO,
            }],
            Decimal::ONE,
            2
        )
        .is_err());

        // Unbalanced
        assert!(validate_double_entry_lines(
            &[
                JournalLineInput {
                    account_id: a1,
                    description: None,
                    debit_amount: Decimal::new(10000, 2),
                    credit_amount: Decimal::ZERO,
                },
                JournalLineInput {
                    account_id: a2,
                    description: None,
                    debit_amount: Decimal::ZERO,
                    credit_amount: Decimal::new(9999, 2),
                },
            ],
            Decimal::ONE,
            2
        )
        .is_err());

        // Both debit and credit on same line
        assert!(validate_double_entry_lines(
            &[
                JournalLineInput {
                    account_id: a1,
                    description: None,
                    debit_amount: Decimal::new(10000, 2),
                    credit_amount: Decimal::new(10000, 2),
                },
                JournalLineInput {
                    account_id: a2,
                    description: None,
                    debit_amount: Decimal::ZERO,
                    credit_amount: Decimal::ZERO,
                },
            ],
            Decimal::ONE,
            2
        )
        .is_err());

        // Balanced precision decimal
        let validated = validate_double_entry_lines(
            &[
                JournalLineInput {
                    account_id: a1,
                    description: None,
                    debit_amount: Decimal::new(123456, 2),
                    credit_amount: Decimal::ZERO,
                },
                JournalLineInput {
                    account_id: a2,
                    description: None,
                    debit_amount: Decimal::ZERO,
                    credit_amount: Decimal::new(123456, 2),
                },
            ],
            Decimal::ONE,
            2,
        )
        .unwrap();
        assert_eq!(validated.total_debit, Decimal::new(123456, 2));
        assert_eq!(validated.total_credit, Decimal::new(123456, 2));
    }
}
