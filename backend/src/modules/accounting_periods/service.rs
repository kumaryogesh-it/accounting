use chrono::{Datelike, Months, NaiveDate};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;
use validator::Validate;

use crate::common::{context::AuthContext, error::AppError};
use crate::modules::{
    accounting_periods::model::{
        AccountingPeriod, CreatePeriodRequest, GenerateFiscalYearRequest, PeriodFilter,
    },
    audit::{model::AuditEvent, service::AuditService},
    rbac::service::RbacService,
};

pub struct AccountingPeriodService;

impl AccountingPeriodService {
    pub async fn list(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        filter: PeriodFilter,
    ) -> Result<Vec<AccountingPeriod>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "period:read").await?;

        let periods = sqlx::query_as::<_, AccountingPeriod>(
            r#"
            SELECT id, tenant_id, organization_id, name, period_type, fiscal_year,
                   start_date, end_date, status, closed_at, closed_by, created_at, updated_at
            FROM accounting_periods
            WHERE tenant_id = $1 AND organization_id = $2
              AND ($3::integer IS NULL OR fiscal_year = $3)
              AND ($4::text IS NULL OR status = $4)
            ORDER BY start_date ASC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(filter.fiscal_year)
        .bind(&filter.status)
        .fetch_all(pool)
        .await?;

        Ok(periods)
    }

    pub async fn create(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: CreatePeriodRequest,
    ) -> Result<AccountingPeriod, AppError> {
        req.validate()?;
        RbacService::require_permission(pool, ctx, Some(org_id), "period:manage").await?;

        let period_type = req.period_type.trim().to_lowercase();
        if !matches!(
            period_type.as_str(),
            "monthly" | "quarterly" | "annual" | "custom"
        ) {
            return Err(AppError::Validation(
                "period_type must be 'monthly', 'quarterly', 'annual', or 'custom'".to_string(),
            ));
        }

        if req.end_date < req.start_date {
            return Err(AppError::Validation(
                "end_date cannot be before start_date".to_string(),
            ));
        }

        let mut tx = pool.begin().await?;

        let dup: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM accounting_periods WHERE organization_id = $1 AND start_date = $2 AND end_date = $3",
        )
        .bind(org_id)
        .bind(req.start_date)
        .bind(req.end_date)
        .fetch_optional(&mut *tx)
        .await?;
        if dup.is_some() {
            return Err(AppError::Conflict(
                "An accounting period with these dates already exists".to_string(),
            ));
        }

        let period = sqlx::query_as::<_, AccountingPeriod>(
            r#"
            INSERT INTO accounting_periods (
                tenant_id, organization_id, name, period_type, fiscal_year, start_date, end_date
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            RETURNING id, tenant_id, organization_id, name, period_type, fiscal_year,
                      start_date, end_date, status, closed_at, closed_by, created_at, updated_at
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(req.name.trim())
        .bind(&period_type)
        .bind(req.fiscal_year)
        .bind(req.start_date)
        .bind(req.end_date)
        .fetch_one(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "accounting_period.created",
                resource_type: "accounting_period",
                resource_id: Some(period.id),
                previous_values: None,
                new_values: Some(json!({
                    "name": period.name,
                    "start_date": period.start_date,
                    "end_date": period.end_date
                })),
            },
        )
        .await?;

        tx.commit().await?;
        Ok(period)
    }

    /// Generates 12 monthly accounting periods for the given fiscal year using the organization's `fiscal_year_start_month`.
    pub async fn generate_fiscal_year(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: GenerateFiscalYearRequest,
    ) -> Result<Vec<AccountingPeriod>, AppError> {
        req.validate()?;
        RbacService::require_permission(pool, ctx, Some(org_id), "period:manage").await?;

        let start_month: i16 = sqlx::query_scalar(
            "SELECT fiscal_year_start_month FROM organization_settings WHERE organization_id = $1 AND tenant_id = $2",
        )
        .bind(org_id)
        .bind(ctx.tenant_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Organization settings not found".to_string()))?;

        let mut tx = pool.begin().await?;
        let created =
            Self::generate_fiscal_year_tx(&mut tx, ctx, org_id, req.fiscal_year, start_month)
                .await?;
        tx.commit().await?;
        Ok(created)
    }

    /// Generates 12 monthly accounting periods inside an existing transaction.
    pub(crate) async fn generate_fiscal_year_tx(
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        ctx: &AuthContext,
        org_id: Uuid,
        fiscal_year: i32,
        start_month: i16,
    ) -> Result<Vec<AccountingPeriod>, AppError> {
        if !(2000..=2100).contains(&fiscal_year) {
            return Err(AppError::Validation(
                "fiscal_year must be between 2000 and 2100".to_string(),
            ));
        }

        let mut periods = Vec::new();
        let mut newly_created: usize = 0;
        let fy_start = NaiveDate::from_ymd_opt(fiscal_year, start_month as u32, 1)
            .ok_or_else(|| AppError::Validation("Invalid fiscal year start date".to_string()))?;

        for i in 0..12u32 {
            let p_start = fy_start
                .checked_add_months(Months::new(i))
                .ok_or_else(|| AppError::Internal("Date overflow".to_string()))?;
            let next_start = p_start
                .checked_add_months(Months::new(1))
                .ok_or_else(|| AppError::Internal("Date overflow".to_string()))?;
            let p_end = next_start
                .pred_opt()
                .ok_or_else(|| AppError::Internal("Date underflow".to_string()))?;
            let name = format!(
                "{} {:04}-{:02}",
                p_start.format("%b"),
                p_start.year(),
                p_start.month()
            );

            let existing = sqlx::query_as::<_, AccountingPeriod>(
                r#"
                SELECT id, tenant_id, organization_id, name, period_type, fiscal_year,
                       start_date, end_date, status, closed_at, closed_by, created_at, updated_at
                FROM accounting_periods
                WHERE organization_id = $1 AND start_date = $2 AND end_date = $3
                "#,
            )
            .bind(org_id)
            .bind(p_start)
            .bind(p_end)
            .fetch_optional(&mut **tx)
            .await?;

            if let Some(period) = existing {
                periods.push(period);
                continue;
            }

            let period = sqlx::query_as::<_, AccountingPeriod>(
                r#"
                INSERT INTO accounting_periods (
                    tenant_id, organization_id, name, period_type, fiscal_year, start_date, end_date
                )
                VALUES ($1, $2, $3, 'monthly', $4, $5, $6)
                RETURNING id, tenant_id, organization_id, name, period_type, fiscal_year,
                          start_date, end_date, status, closed_at, closed_by, created_at, updated_at
                "#,
            )
            .bind(ctx.tenant_id)
            .bind(org_id)
            .bind(&name)
            .bind(fiscal_year)
            .bind(p_start)
            .bind(p_end)
            .fetch_one(&mut **tx)
            .await?;

            newly_created += 1;
            periods.push(period);
        }

        AuditService::record(
            &mut **tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "accounting_period.fiscal_year_generated",
                resource_type: "accounting_period",
                resource_id: Some(org_id),
                previous_values: None,
                new_values: Some(json!({ "fiscal_year": fiscal_year, "created": newly_created })),
            },
        )
        .await?;

        Ok(periods)
    }

    pub async fn lock(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        period_id: Uuid,
    ) -> Result<AccountingPeriod, AppError> {
        Self::transition_status(
            pool,
            ctx,
            org_id,
            period_id,
            "locked",
            "period:manage",
            "accounting_period.locked",
        )
        .await
    }

    pub async fn close(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        period_id: Uuid,
    ) -> Result<AccountingPeriod, AppError> {
        Self::transition_status(
            pool,
            ctx,
            org_id,
            period_id,
            "closed",
            "period:close",
            "accounting_period.closed",
        )
        .await
    }

    pub async fn reopen(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        period_id: Uuid,
    ) -> Result<AccountingPeriod, AppError> {
        Self::transition_status(
            pool,
            ctx,
            org_id,
            period_id,
            "open",
            "period:reopen",
            "accounting_period.reopened",
        )
        .await
    }

    async fn transition_status(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        period_id: Uuid,
        target_status: &str,
        permission: &str,
        audit_action: &str,
    ) -> Result<AccountingPeriod, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), permission).await?;

        let mut tx = pool.begin().await?;
        let prev = sqlx::query_as::<_, AccountingPeriod>(
            r#"
            SELECT id, tenant_id, organization_id, name, period_type, fiscal_year,
                   start_date, end_date, status, closed_at, closed_by, created_at, updated_at
            FROM accounting_periods
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            FOR UPDATE
            "#,
        )
        .bind(period_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::NotFound("Accounting period not found".to_string()))?;

        let updated = if target_status == "closed" {
            sqlx::query_as::<_, AccountingPeriod>(
                r#"
                UPDATE accounting_periods
                SET status = 'closed', closed_at = NOW(), closed_by = $4
                WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
                RETURNING id, tenant_id, organization_id, name, period_type, fiscal_year,
                          start_date, end_date, status, closed_at, closed_by, created_at, updated_at
                "#,
            )
            .bind(period_id)
            .bind(ctx.tenant_id)
            .bind(org_id)
            .bind(ctx.user_id)
            .fetch_one(&mut *tx)
            .await?
        } else {
            sqlx::query_as::<_, AccountingPeriod>(
                r#"
                UPDATE accounting_periods
                SET status = $4, closed_at = NULL, closed_by = NULL
                WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
                RETURNING id, tenant_id, organization_id, name, period_type, fiscal_year,
                          start_date, end_date, status, closed_at, closed_by, created_at, updated_at
                "#,
            )
            .bind(period_id)
            .bind(ctx.tenant_id)
            .bind(org_id)
            .bind(target_status)
            .fetch_one(&mut *tx)
            .await?
        };

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: audit_action,
                resource_type: "accounting_period",
                resource_id: Some(period_id),
                previous_values: Some(json!({ "status": prev.status })),
                new_values: Some(json!({ "status": updated.status })),
            },
        )
        .await?;

        tx.commit().await?;
        Ok(updated)
    }
}
