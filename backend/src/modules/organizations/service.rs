use chrono::{Datelike, Utc};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;
use validator::Validate;

use crate::common::{
    context::AuthContext,
    error::AppError,
    pagination::{PaginatedResponse, PaginationParams},
};
use crate::modules::{
    accounting_periods::service::AccountingPeriodService,
    audit::{model::AuditEvent, service::AuditService},
    chart_of_accounts::service::ChartOfAccountsService,
    organizations::model::{
        CreateOrganizationRequest, Currency, Organization, OrganizationDetail, OrganizationFilter,
        OrganizationSettings, UpdateOrganizationRequest, UpdateOrganizationSettingsRequest,
    },
    rbac::service::RbacService,
    taxation::service::TaxationService,
};

pub struct OrganizationService;

impl OrganizationService {
    pub async fn list_currencies(pool: &PgPool) -> Result<Vec<Currency>, AppError> {
        let currencies = sqlx::query_as::<_, Currency>(
            r#"
            SELECT code, name, symbol, decimal_places, is_active
            FROM currencies
            WHERE is_active = TRUE
            ORDER BY code ASC
            "#,
        )
        .fetch_all(pool)
        .await?;
        Ok(currencies)
    }

    pub async fn list(
        pool: &PgPool,
        ctx: &AuthContext,
        filter: OrganizationFilter,
        pagination: PaginationParams,
    ) -> Result<PaginatedResponse<Organization>, AppError> {
        RbacService::require_permission(pool, ctx, None, "organization:list").await?;

        let (page, per_page, offset) = pagination.normalized();
        let search_pattern = filter.search.as_ref().map(|s| format!("%{}%", s.trim()));
        let allowed_ids = ctx.allowed_organization_ids.as_deref();

        let total: (i64,) = sqlx::query_as(
            r#"
            SELECT COUNT(*)
            FROM organizations
            WHERE tenant_id = $1
              AND ($2::text IS NULL OR status = $2)
              AND ($3::text IS NULL OR name ILIKE $3 OR code ILIKE $3 OR legal_name ILIKE $3)
              AND ($4::uuid[] IS NULL OR id = ANY($4))
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(&filter.status)
        .bind(&search_pattern)
        .bind(allowed_ids)
        .fetch_one(pool)
        .await?;

        let items = sqlx::query_as::<_, Organization>(
            r#"
            SELECT id, tenant_id, name, code, legal_name, tax_id, country_code,
                   functional_currency, status, archived_at, created_by, created_at, updated_at
            FROM organizations
            WHERE tenant_id = $1
              AND ($2::text IS NULL OR status = $2)
              AND ($3::text IS NULL OR name ILIKE $3 OR code ILIKE $3 OR legal_name ILIKE $3)
              AND ($4::uuid[] IS NULL OR id = ANY($4))
            ORDER BY created_at DESC
            LIMIT $5 OFFSET $6
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(&filter.status)
        .bind(&search_pattern)
        .bind(allowed_ids)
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
    ) -> Result<OrganizationDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "organization:read").await?;

        let organization = Self::fetch_org(pool, ctx.tenant_id, org_id).await?;
        let settings = Self::fetch_settings(pool, ctx.tenant_id, org_id).await?;

        Ok(OrganizationDetail {
            organization,
            settings,
        })
    }

    pub async fn create(
        pool: &PgPool,
        ctx: &AuthContext,
        req: CreateOrganizationRequest,
    ) -> Result<OrganizationDetail, AppError> {
        req.validate()?;
        RbacService::require_permission(pool, ctx, None, "organization:create").await?;

        let coa_template = match req
            .coa_template
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(raw) if raw.eq_ignore_ascii_case("none") => None,
            Some(raw) => {
                let tpl = raw.to_lowercase();
                if !matches!(tpl.as_str(), "ifrs_standard" | "us_gaap_standard") {
                    return Err(AppError::Validation(
                        "coa_template must be 'ifrs_standard', 'us_gaap_standard', or 'none'"
                            .to_string(),
                    ));
                }
                RbacService::require_permission(pool, ctx, None, "account:create").await?;
                Some(tpl)
            }
            None => {
                if RbacService::require_permission(pool, ctx, None, "account:create")
                    .await
                    .is_ok()
                {
                    let fw = req
                        .accounting_framework
                        .as_deref()
                        .map(|s| s.trim().to_ascii_lowercase())
                        .unwrap_or_else(|| "ifrs".to_string());
                    if fw == "us_gaap" {
                        Some("us_gaap_standard".to_string())
                    } else {
                        Some("ifrs_standard".to_string())
                    }
                } else {
                    None
                }
            }
        };
        let generate_fiscal_year = match req.generate_fiscal_year {
            Some(fy) => {
                RbacService::require_permission(pool, ctx, None, "period:manage").await?;
                Some(fy)
            }
            None => {
                if RbacService::require_permission(pool, ctx, None, "period:manage")
                    .await
                    .is_ok()
                {
                    Some(Utc::now().year())
                } else {
                    None
                }
            }
        };

        let currency_code = req.functional_currency.to_uppercase();
        let country_code = req.country_code.to_uppercase();
        let code = req.code.trim().to_uppercase();
        let accounting_basis = req
            .accounting_basis
            .unwrap_or_else(|| "accrual".to_string())
            .to_lowercase();
        let accounting_framework = req
            .accounting_framework
            .unwrap_or_else(|| "ifrs".to_string())
            .to_lowercase();

        validate_accounting_basis(&accounting_basis)?;
        validate_accounting_framework(&accounting_framework)?;

        let mut tx = pool.begin().await?;

        let currency_exists: Option<String> =
            sqlx::query_scalar("SELECT code FROM currencies WHERE code = $1 AND is_active = TRUE")
                .bind(&currency_code)
                .fetch_optional(&mut *tx)
                .await?;
        if currency_exists.is_none() {
            return Err(AppError::Validation(format!(
                "Unsupported functional currency '{}'",
                currency_code
            )));
        }

        let code_exists: Option<Uuid> =
            sqlx::query_scalar("SELECT id FROM organizations WHERE tenant_id = $1 AND code = $2")
                .bind(ctx.tenant_id)
                .bind(&code)
                .fetch_optional(&mut *tx)
                .await?;
        if code_exists.is_some() {
            return Err(AppError::Conflict(format!(
                "Organization code '{}' already exists in this tenant",
                code
            )));
        }

        let organization = sqlx::query_as::<_, Organization>(
            r#"
            INSERT INTO organizations (
                tenant_id, name, code, legal_name, tax_id, country_code, functional_currency, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            RETURNING id, tenant_id, name, code, legal_name, tax_id, country_code,
                      functional_currency, status, archived_at, created_by, created_at, updated_at
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(req.name.trim())
        .bind(&code)
        .bind(req.legal_name.trim())
        .bind(req.tax_id.as_deref().map(str::trim))
        .bind(&country_code)
        .bind(&currency_code)
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        let settings = sqlx::query_as::<_, OrganizationSettings>(
            r#"
            INSERT INTO organization_settings (
                organization_id, tenant_id, default_language, timezone,
                fiscal_year_start_month, accounting_basis, accounting_framework, reporting_currency
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            RETURNING organization_id, tenant_id, default_language, timezone, date_format,
                      number_format, reporting_currency, decimal_separator, thousands_separator,
                      currency_symbol_position, first_day_of_week, fiscal_year_start_month,
                      accounting_basis, accounting_framework, require_journal_approval,
                      extra_settings, created_at, updated_at
            "#,
        )
        .bind(organization.id)
        .bind(ctx.tenant_id)
        .bind(req.default_language.unwrap_or_else(|| "en".to_string()))
        .bind(req.timezone.unwrap_or_else(|| "UTC".to_string()))
        .bind(req.fiscal_year_start_month.unwrap_or(1))
        .bind(&accounting_basis)
        .bind(&accounting_framework)
        .bind(&currency_code)
        .fetch_one(&mut *tx)
        .await?;

        sqlx::query(
            r#"
            INSERT INTO organization_currencies (tenant_id, organization_id, currency_code, is_reporting, is_active)
            VALUES ($1, $2, $3, TRUE, TRUE)
            ON CONFLICT (organization_id, currency_code) DO NOTHING
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(organization.id)
        .bind(&currency_code)
        .execute(&mut *tx)
        .await?;

        if let Some(ref tpl) = coa_template {
            ChartOfAccountsService::apply_template_tx(&mut tx, ctx, organization.id, tpl).await?;
        }
        TaxationService::bootstrap_country_taxes_tx(&mut tx, ctx, organization.id, None).await?;

        if let Some(fy) = generate_fiscal_year {
            AccountingPeriodService::generate_fiscal_year_tx(
                &mut tx,
                ctx,
                organization.id,
                fy,
                settings.fiscal_year_start_month,
            )
            .await?;
        }

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(organization.id),
                action: "organization.created",
                resource_type: "organization",
                resource_id: Some(organization.id),
                previous_values: None,
                new_values: Some(json!({
                    "name": organization.name,
                    "code": organization.code,
                    "functional_currency": organization.functional_currency,
                    "country_code": organization.country_code,
                    "accounting_basis": settings.accounting_basis,
                    "accounting_framework": settings.accounting_framework,
                    "coa_template": coa_template,
                    "generate_fiscal_year": generate_fiscal_year
                })),
            },
        )
        .await?;

        tx.commit().await?;

        Ok(OrganizationDetail {
            organization,
            settings,
        })
    }

    pub async fn update(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: UpdateOrganizationRequest,
    ) -> Result<Organization, AppError> {
        req.validate()?;
        RbacService::require_permission(pool, ctx, Some(org_id), "organization:update").await?;

        let mut tx = pool.begin().await?;

        let previous = sqlx::query_as::<_, Organization>(
            r#"
            SELECT id, tenant_id, name, code, legal_name, tax_id, country_code,
                   functional_currency, status, archived_at, created_by, created_at, updated_at
            FROM organizations
            WHERE id = $1 AND tenant_id = $2
            FOR UPDATE
            "#,
        )
        .bind(org_id)
        .bind(ctx.tenant_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::NotFound("Organization not found".to_string()))?;

        if previous.status == "archived" {
            return Err(AppError::Conflict(
                "Archived organizations cannot be modified".to_string(),
            ));
        }

        let name = req
            .name
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|| previous.name.clone());
        let legal_name = req
            .legal_name
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|| previous.legal_name.clone());
        let tax_id = req.tax_id.or_else(|| previous.tax_id.clone());
        let country_code = req
            .country_code
            .map(|c| c.to_uppercase())
            .unwrap_or_else(|| previous.country_code.clone());
        let functional_currency = match req.functional_currency {
            Some(ref c) => {
                let normalized = c.trim().to_uppercase();
                let exists: Option<String> = sqlx::query_scalar(
                    "SELECT code FROM currencies WHERE code = $1 AND is_active = TRUE",
                )
                .bind(&normalized)
                .fetch_optional(&mut *tx)
                .await?;
                if exists.is_none() {
                    return Err(AppError::Validation(format!(
                        "Unsupported functional currency '{}'",
                        normalized
                    )));
                }
                normalized
            }
            None => previous.functional_currency.clone(),
        };

        let updated = sqlx::query_as::<_, Organization>(
            r#"
            UPDATE organizations
            SET name = $3, legal_name = $4, tax_id = $5, country_code = $6, functional_currency = $7
            WHERE id = $1 AND tenant_id = $2
            RETURNING id, tenant_id, name, code, legal_name, tax_id, country_code,
                      functional_currency, status, archived_at, created_by, created_at, updated_at
            "#,
        )
        .bind(org_id)
        .bind(ctx.tenant_id)
        .bind(&name)
        .bind(&legal_name)
        .bind(&tax_id)
        .bind(&country_code)
        .bind(&functional_currency)
        .fetch_one(&mut *tx)
        .await?;

        if functional_currency != previous.functional_currency {
            sqlx::query(
                r#"
                UPDATE organization_settings
                SET reporting_currency = $3
                WHERE organization_id = $1
                  AND tenant_id = $2
                  AND (reporting_currency IS NULL OR reporting_currency = $4)
                "#,
            )
            .bind(org_id)
            .bind(ctx.tenant_id)
            .bind(&functional_currency)
            .bind(&previous.functional_currency)
            .execute(&mut *tx)
            .await?;

            sqlx::query(
                r#"
                INSERT INTO organization_currencies (tenant_id, organization_id, currency_code, is_reporting, is_active)
                VALUES ($1, $2, $3, TRUE, TRUE)
                ON CONFLICT (organization_id, currency_code)
                DO UPDATE SET is_reporting = TRUE, is_active = TRUE
                "#,
            )
            .bind(ctx.tenant_id)
            .bind(org_id)
            .bind(&functional_currency)
            .execute(&mut *tx)
            .await?;
        }

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "organization.updated",
                resource_type: "organization",
                resource_id: Some(org_id),
                previous_values: Some(json!({
                    "name": previous.name,
                    "legal_name": previous.legal_name,
                    "tax_id": previous.tax_id,
                    "country_code": previous.country_code,
                    "functional_currency": previous.functional_currency
                })),
                new_values: Some(json!({
                    "name": updated.name,
                    "legal_name": updated.legal_name,
                    "tax_id": updated.tax_id,
                    "country_code": updated.country_code,
                    "functional_currency": updated.functional_currency
                })),
            },
        )
        .await?;

        tx.commit().await?;
        Ok(updated)
    }

    pub async fn archive(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
    ) -> Result<Organization, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "organization:archive").await?;

        let mut tx = pool.begin().await?;

        let previous = sqlx::query_as::<_, Organization>(
            r#"
            SELECT id, tenant_id, name, code, legal_name, tax_id, country_code,
                   functional_currency, status, archived_at, created_by, created_at, updated_at
            FROM organizations
            WHERE id = $1 AND tenant_id = $2
            FOR UPDATE
            "#,
        )
        .bind(org_id)
        .bind(ctx.tenant_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::NotFound("Organization not found".to_string()))?;

        if previous.status == "archived" {
            return Ok(previous);
        }

        let archived = sqlx::query_as::<_, Organization>(
            r#"
            UPDATE organizations
            SET status = 'archived', archived_at = NOW()
            WHERE id = $1 AND tenant_id = $2
            RETURNING id, tenant_id, name, code, legal_name, tax_id, country_code,
                      functional_currency, status, archived_at, created_by, created_at, updated_at
            "#,
        )
        .bind(org_id)
        .bind(ctx.tenant_id)
        .fetch_one(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "organization.archived",
                resource_type: "organization",
                resource_id: Some(org_id),
                previous_values: Some(json!({ "status": previous.status })),
                new_values: Some(json!({ "status": archived.status })),
            },
        )
        .await?;

        tx.commit().await?;
        Ok(archived)
    }

    pub async fn get_settings(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
    ) -> Result<OrganizationSettings, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "organization:read").await?;
        Self::fetch_settings(pool, ctx.tenant_id, org_id).await
    }

    pub async fn update_settings(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: UpdateOrganizationSettingsRequest,
    ) -> Result<OrganizationSettings, AppError> {
        req.validate()?;
        RbacService::require_permission(pool, ctx, Some(org_id), "organization:update").await?;

        let mut tx = pool.begin().await?;

        let previous = sqlx::query_as::<_, OrganizationSettings>(
            r#"
            SELECT organization_id, tenant_id, default_language, timezone, date_format,
                   number_format, reporting_currency, decimal_separator, thousands_separator,
                   currency_symbol_position, first_day_of_week, fiscal_year_start_month,
                   accounting_basis, accounting_framework, require_journal_approval,
                   extra_settings, created_at, updated_at
            FROM organization_settings
            WHERE organization_id = $1 AND tenant_id = $2
            FOR UPDATE
            "#,
        )
        .bind(org_id)
        .bind(ctx.tenant_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::NotFound("Organization settings not found".to_string()))?;

        let accounting_basis = req
            .accounting_basis
            .map(|s| s.to_lowercase())
            .unwrap_or_else(|| previous.accounting_basis.clone());
        let accounting_framework = req
            .accounting_framework
            .map(|s| s.to_lowercase())
            .unwrap_or_else(|| previous.accounting_framework.clone());
        let symbol_pos = req
            .currency_symbol_position
            .unwrap_or_else(|| previous.currency_symbol_position.clone());
        if !matches!(symbol_pos.as_str(), "before" | "after") {
            return Err(AppError::Validation(
                "currency_symbol_position must be 'before' or 'after'".to_string(),
            ));
        }

        validate_accounting_basis(&accounting_basis)?;
        validate_accounting_framework(&accounting_framework)?;

        let reporting_currency = match req.reporting_currency {
            Some(ref c) => {
                let normalized = c.trim().to_uppercase();
                let exists: Option<String> = sqlx::query_scalar(
                    "SELECT code FROM currencies WHERE code = $1 AND is_active = TRUE",
                )
                .bind(&normalized)
                .fetch_optional(&mut *tx)
                .await?;
                if exists.is_none() {
                    return Err(AppError::Validation(format!(
                        "Unsupported reporting currency '{}'",
                        normalized
                    )));
                }
                Some(normalized)
            }
            None => previous.reporting_currency.clone(),
        };

        let updated = sqlx::query_as::<_, OrganizationSettings>(
            r#"
            UPDATE organization_settings
            SET default_language = $3,
                timezone = $4,
                date_format = $5,
                number_format = $6,
                reporting_currency = $7,
                decimal_separator = $8,
                thousands_separator = $9,
                currency_symbol_position = $10,
                first_day_of_week = $11,
                fiscal_year_start_month = $12,
                accounting_basis = $13,
                accounting_framework = $14,
                require_journal_approval = $15,
                extra_settings = $16
            WHERE organization_id = $1 AND tenant_id = $2
            RETURNING organization_id, tenant_id, default_language, timezone, date_format,
                      number_format, reporting_currency, decimal_separator, thousands_separator,
                      currency_symbol_position, first_day_of_week, fiscal_year_start_month,
                      accounting_basis, accounting_framework, require_journal_approval,
                      extra_settings, created_at, updated_at
            "#,
        )
        .bind(org_id)
        .bind(ctx.tenant_id)
        .bind(
            req.default_language
                .unwrap_or_else(|| previous.default_language.clone()),
        )
        .bind(req.timezone.unwrap_or_else(|| previous.timezone.clone()))
        .bind(
            req.date_format
                .unwrap_or_else(|| previous.date_format.clone()),
        )
        .bind(
            req.number_format
                .unwrap_or_else(|| previous.number_format.clone()),
        )
        .bind(reporting_currency)
        .bind(
            req.decimal_separator
                .unwrap_or_else(|| previous.decimal_separator.clone()),
        )
        .bind(
            req.thousands_separator
                .unwrap_or_else(|| previous.thousands_separator.clone()),
        )
        .bind(&symbol_pos)
        .bind(req.first_day_of_week.unwrap_or(previous.first_day_of_week))
        .bind(
            req.fiscal_year_start_month
                .unwrap_or(previous.fiscal_year_start_month),
        )
        .bind(&accounting_basis)
        .bind(&accounting_framework)
        .bind(
            req.require_journal_approval
                .unwrap_or(previous.require_journal_approval),
        )
        .bind(
            req.extra_settings
                .unwrap_or_else(|| previous.extra_settings.clone()),
        )
        .fetch_one(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "organization_settings.updated",
                resource_type: "organization_settings",
                resource_id: Some(org_id),
                previous_values: Some(json!({
                    "default_language": previous.default_language,
                    "timezone": previous.timezone,
                    "fiscal_year_start_month": previous.fiscal_year_start_month,
                    "accounting_basis": previous.accounting_basis,
                    "accounting_framework": previous.accounting_framework,
                    "require_journal_approval": previous.require_journal_approval
                })),
                new_values: Some(json!({
                    "default_language": updated.default_language,
                    "timezone": updated.timezone,
                    "fiscal_year_start_month": updated.fiscal_year_start_month,
                    "accounting_basis": updated.accounting_basis,
                    "accounting_framework": updated.accounting_framework,
                    "require_journal_approval": updated.require_journal_approval
                })),
            },
        )
        .await?;

        tx.commit().await?;
        Ok(updated)
    }

    async fn fetch_org(
        pool: &PgPool,
        tenant_id: Uuid,
        org_id: Uuid,
    ) -> Result<Organization, AppError> {
        sqlx::query_as::<_, Organization>(
            r#"
            SELECT id, tenant_id, name, code, legal_name, tax_id, country_code,
                   functional_currency, status, archived_at, created_by, created_at, updated_at
            FROM organizations
            WHERE id = $1 AND tenant_id = $2
            "#,
        )
        .bind(org_id)
        .bind(tenant_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Organization not found".to_string()))
    }

    async fn fetch_settings(
        pool: &PgPool,
        tenant_id: Uuid,
        org_id: Uuid,
    ) -> Result<OrganizationSettings, AppError> {
        sqlx::query_as::<_, OrganizationSettings>(
            r#"
            SELECT organization_id, tenant_id, default_language, timezone, date_format,
                   number_format, reporting_currency, decimal_separator, thousands_separator,
                   currency_symbol_position, first_day_of_week, fiscal_year_start_month,
                   accounting_basis, accounting_framework, require_journal_approval,
                   extra_settings, created_at, updated_at
            FROM organization_settings
            WHERE organization_id = $1 AND tenant_id = $2
            "#,
        )
        .bind(org_id)
        .bind(tenant_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Organization settings not found".to_string()))
    }
}

fn validate_accounting_basis(basis: &str) -> Result<(), AppError> {
    if matches!(basis, "accrual" | "cash") {
        Ok(())
    } else {
        Err(AppError::Validation(
            "accounting_basis must be 'accrual' or 'cash'".to_string(),
        ))
    }
}

fn validate_accounting_framework(framework: &str) -> Result<(), AppError> {
    if matches!(framework, "ifrs" | "ifrs_sme" | "us_gaap" | "local") {
        Ok(())
    } else {
        Err(AppError::Validation(
            "accounting_framework must be 'ifrs', 'ifrs_sme', 'us_gaap', or 'local'".to_string(),
        ))
    }
}
