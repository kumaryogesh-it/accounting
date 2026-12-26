use chrono::{NaiveDate, Utc};
use rust_decimal::Decimal;
use serde_json::json;
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;
use validator::Validate;

use crate::common::{context::AuthContext, error::AppError};
use crate::modules::{
    audit::{model::AuditEvent, service::AuditService},
    chart_of_accounts::service::normal_balance_for_type,
    currencies::model::{
        ConvertCurrencyRequest, ConvertCurrencyResponse, CurrencyRevaluation, ExchangeRate,
        ExchangeRateFilter, ResolvedExchangeRate, RevalueCurrencyRequest, SetExchangeRateRequest,
    },
    rbac::service::RbacService,
};

pub struct CurrencyService;

impl CurrencyService {
    pub async fn list_exchange_rates(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        filter: ExchangeRateFilter,
    ) -> Result<Vec<ExchangeRate>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "currency:read").await?;

        let from = filter.from_currency.map(|c| c.to_uppercase());
        let to = filter.to_currency.map(|c| c.to_uppercase());

        let rates = sqlx::query_as::<_, ExchangeRate>(
            r#"
            SELECT id, tenant_id, organization_id, from_currency, to_currency,
                   rate, effective_date, rate_type, source, created_by, created_at
            FROM exchange_rates
            WHERE tenant_id = $1
              AND (organization_id IS NULL OR organization_id = $2)
              AND ($3::text IS NULL OR from_currency = $3)
              AND ($4::text IS NULL OR to_currency = $4)
            ORDER BY effective_date DESC, created_at DESC
            LIMIT 200
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(from)
        .bind(to)
        .fetch_all(pool)
        .await?;

        Ok(rates)
    }

    pub async fn set_exchange_rate(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: SetExchangeRateRequest,
    ) -> Result<ExchangeRate, AppError> {
        req.validate()?;
        RbacService::require_permission(pool, ctx, Some(org_id), "currency:manage").await?;

        let from = req.from_currency.to_uppercase();
        let to = req.to_currency.to_uppercase();
        if from == to {
            return Err(AppError::Validation(
                "from_currency and to_currency must differ".to_string(),
            ));
        }
        if req.rate <= Decimal::ZERO {
            return Err(AppError::Validation(
                "Exchange rate must be positive".to_string(),
            ));
        }

        let rate_type = req
            .rate_type
            .unwrap_or_else(|| "spot".to_string())
            .to_lowercase();
        if !matches!(
            rate_type.as_str(),
            "spot" | "daily" | "monthly" | "manual" | "closing"
        ) {
            return Err(AppError::Validation(
                "rate_type must be spot, daily, monthly, manual, or closing".to_string(),
            ));
        }
        let source = req.source.unwrap_or_else(|| "manual".to_string());

        let mut tx = pool.begin().await?;
        for c in [&from, &to] {
            let exists: Option<String> = sqlx::query_scalar(
                "SELECT code FROM currencies WHERE code = $1 AND is_active = TRUE",
            )
            .bind(c)
            .fetch_optional(&mut *tx)
            .await?;
            if exists.is_none() {
                return Err(AppError::Validation(format!(
                    "Unsupported currency '{}'",
                    c
                )));
            }
        }

        let inserted = sqlx::query_as::<_, ExchangeRate>(
            r#"
            INSERT INTO exchange_rates (
                tenant_id, organization_id, from_currency, to_currency, rate,
                effective_date, rate_type, source, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
            RETURNING id, tenant_id, organization_id, from_currency, to_currency,
                      rate, effective_date, rate_type, source, created_by, created_at
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&from)
        .bind(&to)
        .bind(req.rate)
        .bind(req.effective_date)
        .bind(&rate_type)
        .bind(&source)
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "currency.exchange_rate_updated",
                resource_type: "exchange_rate",
                resource_id: Some(inserted.id),
                previous_values: None,
                new_values: Some(json!({
                    "from_currency": inserted.from_currency,
                    "to_currency": inserted.to_currency,
                    "rate": inserted.rate.to_string(),
                    "effective_date": inserted.effective_date
                })),
            },
        )
        .await?;

        tx.commit().await?;
        Ok(inserted)
    }

    pub async fn get_exchange_rate(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        from_currency: &str,
        to_currency: &str,
        as_of_date: Option<NaiveDate>,
    ) -> Result<ResolvedExchangeRate, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "currency:read").await?;
        let date = as_of_date.unwrap_or_else(|| Utc::now().date_naive());
        Self::resolve_rate_internal(
            pool,
            ctx.tenant_id,
            org_id,
            from_currency,
            to_currency,
            date,
        )
        .await
    }

    /// Resolves a currency exchange rate on or before `as_of_date`, falling back to inverse rate.
    pub async fn resolve_rate_internal(
        pool: &PgPool,
        tenant_id: Uuid,
        org_id: Uuid,
        from_currency: &str,
        to_currency: &str,
        as_of_date: NaiveDate,
    ) -> Result<ResolvedExchangeRate, AppError> {
        let from = from_currency.to_uppercase();
        let to = to_currency.to_uppercase();
        if from == to {
            return Ok(ResolvedExchangeRate {
                from_currency: from,
                to_currency: to,
                rate: Decimal::ONE,
                effective_date: as_of_date,
                source: "identity".to_string(),
                is_inverse: false,
            });
        }

        // Direct lookup (prefer org-specific over tenant-wide, most recent effective_date)
        let direct: Option<(Decimal, NaiveDate, String)> = sqlx::query_as(
            r#"
            SELECT rate, effective_date, source
            FROM exchange_rates
            WHERE tenant_id = $1
              AND (organization_id = $2 OR organization_id IS NULL)
              AND from_currency = $3 AND to_currency = $4
              AND effective_date <= $5
            ORDER BY (organization_id IS NOT NULL) DESC, effective_date DESC, created_at DESC
            LIMIT 1
            "#,
        )
        .bind(tenant_id)
        .bind(org_id)
        .bind(&from)
        .bind(&to)
        .bind(as_of_date)
        .fetch_optional(pool)
        .await?;

        if let Some((rate, eff_date, source)) = direct {
            return Ok(ResolvedExchangeRate {
                from_currency: from,
                to_currency: to,
                rate,
                effective_date: eff_date,
                source,
                is_inverse: false,
            });
        }

        // Inverse lookup
        let inverse: Option<(Decimal, NaiveDate, String)> = sqlx::query_as(
            r#"
            SELECT rate, effective_date, source
            FROM exchange_rates
            WHERE tenant_id = $1
              AND (organization_id = $2 OR organization_id IS NULL)
              AND from_currency = $4 AND to_currency = $3
              AND effective_date <= $5
            ORDER BY (organization_id IS NOT NULL) DESC, effective_date DESC, created_at DESC
            LIMIT 1
            "#,
        )
        .bind(tenant_id)
        .bind(org_id)
        .bind(&from)
        .bind(&to)
        .bind(as_of_date)
        .fetch_optional(pool)
        .await?;

        if let Some((rev_rate, eff_date, source)) = inverse {
            let rate = (Decimal::ONE / rev_rate).round_dp(10);
            return Ok(ResolvedExchangeRate {
                from_currency: from,
                to_currency: to,
                rate,
                effective_date: eff_date,
                source,
                is_inverse: true,
            });
        }

        Err(AppError::NotFound(format!(
            "No exchange rate found for {} -> {} on or before {}",
            from, to, as_of_date
        )))
    }

    pub async fn convert(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: ConvertCurrencyRequest,
    ) -> Result<ConvertCurrencyResponse, AppError> {
        req.validate()?;
        RbacService::require_permission(pool, ctx, Some(org_id), "currency:read").await?;

        let to = req.to_currency.to_uppercase();
        let dec_places: i16 = sqlx::query_scalar(
            "SELECT decimal_places FROM currencies WHERE code = $1 AND is_active = TRUE",
        )
        .bind(&to)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::Validation(format!("Unsupported currency '{}'", to)))?;

        let date = req.as_of_date.unwrap_or_else(|| Utc::now().date_naive());
        let resolved =
            Self::resolve_rate_internal(pool, ctx.tenant_id, org_id, &req.from_currency, &to, date)
                .await?;

        let converted_amount = (req.amount * resolved.rate).round_dp(dec_places as u32);

        Ok(ConvertCurrencyResponse {
            original_amount: req.amount,
            from_currency: resolved.from_currency,
            converted_amount,
            to_currency: resolved.to_currency,
            rate_used: resolved.rate,
            effective_date: resolved.effective_date,
            source: resolved.source,
        })
    }

    /// Computes and posts unrealized FX gain/loss revaluation journal entry for open foreign-currency balances.
    pub async fn revalue(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: RevalueCurrencyRequest,
    ) -> Result<CurrencyRevaluation, AppError> {
        req.validate()?;
        RbacService::require_permission(pool, ctx, Some(org_id), "currency:manage").await?;
        RbacService::require_permission(pool, ctx, Some(org_id), "journal:post").await?;

        let foreign_ccy = req.foreign_currency.to_uppercase();
        let (functional_ccy, decimal_places): (String, i16) = sqlx::query_as(
            r#"
            SELECT o.functional_currency, c.decimal_places
            FROM organizations o
            JOIN currencies c ON c.code = o.functional_currency
            WHERE o.id = $1 AND o.tenant_id = $2
            "#,
        )
        .bind(org_id)
        .bind(ctx.tenant_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Organization not found".to_string()))?;

        if foreign_ccy == functional_ccy {
            return Err(AppError::Validation(
                "Cannot revalue the organization's own functional currency".to_string(),
            ));
        }

        let closing_rate = match req.closing_rate {
            Some(r) if r > Decimal::ZERO => r,
            Some(_) => {
                return Err(AppError::Validation(
                    "closing_rate must be positive".to_string(),
                ))
            }
            None => {
                Self::resolve_rate_internal(
                    pool,
                    ctx.tenant_id,
                    org_id,
                    &foreign_ccy,
                    &functional_ccy,
                    req.revaluation_date,
                )
                .await?
                .rate
            }
        };

        // Find open foreign-currency monetary balances (assets & liabilities) up to revaluation_date
        let open_rows: Vec<(Uuid, String, Decimal, Decimal)> = sqlx::query_as(
            r#"
            SELECT coa.id,
                   coa.account_type,
                   COALESCE(SUM(jl.debit_amount - jl.credit_amount), 0) AS foreign_net_debit,
                   COALESCE(SUM(jl.functional_debit - jl.functional_credit), 0) AS functional_net_debit
            FROM journal_lines jl
            JOIN journal_entries je ON je.id = jl.journal_entry_id
            JOIN chart_of_accounts coa ON coa.id = jl.account_id
            WHERE jl.tenant_id = $1
              AND jl.organization_id = $2
              AND jl.currency_code = $3
              AND je.status IN ('posted', 'reversed')
              AND je.posting_date <= $4
              AND coa.account_type IN ('assets', 'liabilities')
            GROUP BY coa.id, coa.account_type
            HAVING COALESCE(SUM(jl.debit_amount - jl.credit_amount), 0) <> 0
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&foreign_ccy)
        .bind(req.revaluation_date)
        .fetch_all(pool)
        .await?;

        let mut tx = pool.begin().await?;

        // Ensure period is open for revaluation_date
        let period_id: Uuid = sqlx::query_scalar(
            r#"
            SELECT id FROM accounting_periods
            WHERE tenant_id = $1 AND organization_id = $2
              AND status = 'open'
              AND $3 BETWEEN start_date AND end_date
            LIMIT 1
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(req.revaluation_date)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| {
            AppError::Conflict(format!(
                "No open accounting period covers revaluation date '{}'",
                req.revaluation_date
            ))
        })?;

        let mut total_gain_loss = Decimal::ZERO;
        let mut adjustments: Vec<(Uuid, Decimal)> = Vec::new();

        for (account_id, _acc_type, foreign_net_debit, book_fn_net_debit) in open_rows {
            let revalued_fn = (foreign_net_debit * closing_rate).round_dp(decimal_places as u32);
            let diff = revalued_fn - book_fn_net_debit;
            if diff != Decimal::ZERO {
                total_gain_loss += diff;
                adjustments.push((account_id, diff));
            }
        }

        let journal_id = if !adjustments.is_empty() {
            let fx_gain_id = ensure_fx_account_tx(
                &mut tx,
                ctx.tenant_id,
                org_id,
                "4910",
                "Unrealized FX Gain",
                "other_income",
            )
            .await?;
            let fx_loss_id = ensure_fx_account_tx(
                &mut tx,
                ctx.tenant_id,
                org_id,
                "6910",
                "Unrealized FX Loss",
                "other_expenses",
            )
            .await?;

            let count: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM journal_entries WHERE organization_id = $1",
            )
            .bind(org_id)
            .fetch_one(&mut *tx)
            .await?;
            let je_number = format!("FX-{}-{}", req.revaluation_date.format("%Y%m%d"), count + 1);

            let total_abs: Decimal = adjustments.iter().map(|(_, d)| d.abs()).sum();
            let je_id: Uuid = sqlx::query_scalar(
                r#"
                INSERT INTO journal_entries (
                    tenant_id, organization_id, journal_number, transaction_date, posting_date,
                    period_id, currency_code, exchange_rate, exchange_rate_date, exchange_rate_source,
                    description, source_type, status, total_debit, total_credit,
                    created_by, approved_by, approved_at
                )
                VALUES (
                    $1, $2, $3, $4, $4, $5, $6, 1, $4, 'fx_revaluation',
                    $7, 'fx_revaluation', 'approved', $8, $8, $9, $9, NOW()
                )
                RETURNING id
                "#,
            )
            .bind(ctx.tenant_id)
            .bind(org_id)
            .bind(&je_number)
            .bind(req.revaluation_date)
            .bind(period_id)
            .bind(&functional_ccy)
            .bind(format!(
                "Foreign currency revaluation ({} -> {} @ {})",
                foreign_ccy, functional_ccy, closing_rate
            ))
            .bind(total_abs)
            .bind(ctx.user_id)
            .fetch_one(&mut *tx)
            .await?;

            let mut line_no = 1i32;
            for (acc_id, diff) in &adjustments {
                if *diff > Decimal::ZERO {
                    // Asset/liability debit balance increased -> Debit account, Credit FX Gain
                    insert_fx_line_tx(
                        &mut tx,
                        ctx.tenant_id,
                        org_id,
                        je_id,
                        line_no,
                        *acc_id,
                        &functional_ccy,
                        *diff,
                        Decimal::ZERO,
                        "FX revaluation upward",
                    )
                    .await?;
                    line_no += 1;
                    insert_fx_line_tx(
                        &mut tx,
                        ctx.tenant_id,
                        org_id,
                        je_id,
                        line_no,
                        fx_gain_id,
                        &functional_ccy,
                        Decimal::ZERO,
                        *diff,
                        "Unrealized FX gain",
                    )
                    .await?;
                    line_no += 1;
                } else {
                    let abs_diff = diff.abs();
                    // Asset/liability debit balance decreased -> Debit FX Loss, Credit account
                    insert_fx_line_tx(
                        &mut tx,
                        ctx.tenant_id,
                        org_id,
                        je_id,
                        line_no,
                        fx_loss_id,
                        &functional_ccy,
                        abs_diff,
                        Decimal::ZERO,
                        "Unrealized FX loss",
                    )
                    .await?;
                    line_no += 1;
                    insert_fx_line_tx(
                        &mut tx,
                        ctx.tenant_id,
                        org_id,
                        je_id,
                        line_no,
                        *acc_id,
                        &functional_ccy,
                        Decimal::ZERO,
                        abs_diff,
                        "FX revaluation downward",
                    )
                    .await?;
                    line_no += 1;
                }
            }

            sqlx::query(
                "UPDATE journal_entries SET status = 'posted', posted_by = $2, posted_at = NOW() WHERE id = $1",
            )
            .bind(je_id)
            .bind(ctx.user_id)
            .execute(&mut *tx)
            .await?;

            Some(je_id)
        } else {
            None
        };

        let record = sqlx::query_as::<_, CurrencyRevaluation>(
            r#"
            INSERT INTO currency_revaluations (
                tenant_id, organization_id, revaluation_date, foreign_currency, functional_currency,
                closing_rate, unrealized_gain_loss, journal_entry_id, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
            RETURNING id, tenant_id, organization_id, revaluation_date, foreign_currency,
                      functional_currency, closing_rate, unrealized_gain_loss,
                      journal_entry_id, created_by, created_at
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(req.revaluation_date)
        .bind(&foreign_ccy)
        .bind(&functional_ccy)
        .bind(closing_rate)
        .bind(total_gain_loss)
        .bind(journal_id)
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "currency.revalued",
                resource_type: "currency_revaluation",
                resource_id: Some(record.id),
                previous_values: None,
                new_values: Some(json!({
                    "foreign_currency": record.foreign_currency,
                    "closing_rate": record.closing_rate.to_string(),
                    "unrealized_gain_loss": record.unrealized_gain_loss.to_string(),
                    "journal_entry_id": record.journal_entry_id
                })),
            },
        )
        .await?;

        tx.commit().await?;
        Ok(record)
    }

    pub async fn list_revaluations(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
    ) -> Result<Vec<CurrencyRevaluation>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "currency:read").await?;
        let rows = sqlx::query_as::<_, CurrencyRevaluation>(
            r#"
            SELECT id, tenant_id, organization_id, revaluation_date, foreign_currency,
                   functional_currency, closing_rate, unrealized_gain_loss,
                   journal_entry_id, created_by, created_at
            FROM currency_revaluations
            WHERE tenant_id = $1 AND organization_id = $2
            ORDER BY revaluation_date DESC, created_at DESC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }
}

async fn ensure_fx_account_tx(
    tx: &mut Transaction<'_, Postgres>,
    tenant_id: Uuid,
    org_id: Uuid,
    code: &str,
    name: &str,
    account_type: &str,
) -> Result<Uuid, AppError> {
    if let Some(id) = sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM chart_of_accounts WHERE organization_id = $1 AND code = $2",
    )
    .bind(org_id)
    .bind(code)
    .fetch_optional(&mut **tx)
    .await?
    {
        return Ok(id);
    }

    let normal_balance = normal_balance_for_type(account_type)?;
    let id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO chart_of_accounts (
            tenant_id, organization_id, code, name, account_type, normal_balance, is_system
        )
        VALUES ($1, $2, $3, $4, $5, $6, TRUE)
        RETURNING id
        "#,
    )
    .bind(tenant_id)
    .bind(org_id)
    .bind(code)
    .bind(name)
    .bind(account_type)
    .bind(normal_balance)
    .fetch_one(&mut **tx)
    .await?;

    Ok(id)
}

#[allow(clippy::too_many_arguments)]
async fn insert_fx_line_tx(
    tx: &mut Transaction<'_, Postgres>,
    tenant_id: Uuid,
    org_id: Uuid,
    journal_entry_id: Uuid,
    line_number: i32,
    account_id: Uuid,
    currency_code: &str,
    debit: Decimal,
    credit: Decimal,
    desc: &str,
) -> Result<(), AppError> {
    sqlx::query(
        r#"
        INSERT INTO journal_lines (
            tenant_id, organization_id, journal_entry_id, line_number, account_id,
            description, currency_code, debit_amount, credit_amount,
            functional_debit, functional_credit
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $8, $9)
        "#,
    )
    .bind(tenant_id)
    .bind(org_id)
    .bind(journal_entry_id)
    .bind(line_number)
    .bind(account_id)
    .bind(desc)
    .bind(currency_code)
    .bind(debit)
    .bind(credit)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
