use chrono::{Datelike, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde_json::json;
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::common::{billing::resolve_org_account_codes_tx, context::AuthContext, error::AppError};
use crate::modules::{
    audit::{model::AuditEvent, service::AuditService},
    journal_entries::{
        model::JournalLineInput,
        service::{JournalService, SystemJournalParams},
    },
    rbac::service::RbacService,
    taxation::{
        model::{
            AddTaxRateVersionRequest, CalculateTaxRequest, CalculateTaxResponse,
            CalculatedTaxComponent, CountryTaxRegimeInfo, CreateTaxCodeRequest,
            GenerateTaxReturnRequest, OrganizationTaxProfile, SettleTaxReturnRequest, TaxCode,
            TaxCodeDetail, TaxCodeWithRate, TaxComponentSpec, TaxRateVersion, TaxReturn,
            TaxReturnBox, TaxSummary,
        },
        templates::{regime_for_country, supported_regimes},
    },
};

/// Pure deterministic decimal tax calculator supporting exclusive, inclusive, and GST intra/inter-state split.
#[allow(clippy::too_many_arguments)]
pub fn calculate_tax_pure(
    tax_id: Uuid,
    tax_code: &str,
    tax_name: &str,
    country_code: &str,
    effective_from: NaiveDate,
    rate: Decimal,
    amount: Decimal,
    is_tax_inclusive: bool,
    is_reverse_charge: bool,
    raw_components: &[TaxComponentSpec],
    supply_scope: Option<&str>,
    dp: u32,
) -> Result<CalculateTaxResponse, AppError> {
    if amount < Decimal::ZERO {
        return Err(AppError::Validation("amount cannot be negative".into()));
    }
    if rate < Decimal::ZERO || rate > Decimal::new(100, 0) {
        return Err(AppError::Validation(
            "tax rate must be between 0 and 100".into(),
        ));
    }

    let hundred = Decimal::new(100, 0);
    let (net_amount, tax_amount, gross_amount) = if rate == Decimal::ZERO {
        (amount.round_dp(dp), Decimal::ZERO, amount.round_dp(dp))
    } else if is_tax_inclusive {
        let divisor = hundred + rate;
        let net = (amount * hundred / divisor).round_dp(dp);
        let gross = amount.round_dp(dp);
        let tax = (gross - net).round_dp(dp);
        (net, tax, gross)
    } else {
        let net = amount.round_dp(dp);
        let tax = (net * rate / hundred).round_dp(dp);
        (net, tax, net + tax)
    };

    // For India GST (IN), allow switching between CGST+SGST (intra_state) and IGST (inter_state)
    let active_specs: Vec<TaxComponentSpec> = if country_code.eq_ignore_ascii_case("IN")
        && supply_scope
            .map(|s| s.eq_ignore_ascii_case("inter_state"))
            .unwrap_or(false)
        && rate > Decimal::ZERO
        && !tax_code.to_ascii_uppercase().contains("TDS")
    {
        vec![TaxComponentSpec {
            code: "IGST".to_string(),
            name: "Integrated GST".to_string(),
            rate,
        }]
    } else if raw_components.is_empty() {
        vec![TaxComponentSpec {
            code: tax_code.to_string(),
            name: tax_name.to_string(),
            rate,
        }]
    } else {
        raw_components.to_vec()
    };

    let mut calculated_components = Vec::with_capacity(active_specs.len());
    if rate == Decimal::ZERO || tax_amount == Decimal::ZERO {
        for sp in &active_specs {
            calculated_components.push(CalculatedTaxComponent {
                code: sp.code.clone(),
                name: sp.name.clone(),
                rate: sp.rate,
                amount: Decimal::ZERO,
            });
        }
    } else {
        let mut allocated = Decimal::ZERO;
        let len = active_specs.len();
        for (idx, sp) in active_specs.iter().enumerate() {
            let amt = if idx + 1 == len {
                (tax_amount - allocated).round_dp(dp)
            } else {
                let part = (tax_amount * sp.rate / rate).round_dp(dp);
                allocated += part;
                part
            };
            calculated_components.push(CalculatedTaxComponent {
                code: sp.code.clone(),
                name: sp.name.clone(),
                rate: sp.rate,
                amount: amt,
            });
        }
    }

    Ok(CalculateTaxResponse {
        tax_id,
        tax_code: tax_code.to_string(),
        tax_name: tax_name.to_string(),
        country_code: country_code.to_string(),
        effective_from,
        rate,
        net_amount,
        tax_amount,
        gross_amount,
        is_reverse_charge,
        components: calculated_components,
    })
}

pub struct TaxationService;

impl TaxationService {
    pub fn list_country_templates() -> Vec<CountryTaxRegimeInfo> {
        supported_regimes()
    }

    pub async fn get_org_regime_info(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
    ) -> Result<OrganizationTaxProfile, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "tax:read").await?;

        let (org_name, country_code, tax_id, currency_code): (
            String,
            String,
            Option<String>,
            String,
        ) = sqlx::query_as(
            r#"
                SELECT name, country_code, tax_id, functional_currency
                FROM organizations
                WHERE id = $1 AND tenant_id = $2
                "#,
        )
        .bind(org_id)
        .bind(ctx.tenant_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Organization not found".into()))?;

        let active_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM taxes WHERE tenant_id = $1 AND organization_id = $2 AND is_active = TRUE",
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_one(pool)
        .await?;

        Ok(OrganizationTaxProfile {
            organization_id: org_id,
            organization_name: org_name,
            country_code: country_code.trim().to_string(),
            tax_id,
            currency_code,
            regime_info: regime_for_country(&country_code),
            active_tax_codes: active_count as usize,
        })
    }

    pub async fn list_tax_codes(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        country_code: Option<&str>,
        active_only: Option<bool>,
    ) -> Result<Vec<TaxCodeWithRate>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "tax:read").await?;
        let today = Utc::now().date_naive();
        let active_flag = active_only.unwrap_or(false);
        let cc_filter = country_code.map(|c| c.trim().to_ascii_uppercase());

        let taxes = sqlx::query_as::<_, TaxCode>(
            r#"
            SELECT id, tenant_id, organization_id, code, name, tax_type, country_code,
                   applies_to, is_reverse_charge, is_compound, hsn_sac_category, description,
                   output_account_id, input_account_id, is_active, created_by, created_at, updated_at
            FROM taxes
            WHERE tenant_id = $1 AND organization_id = $2
              AND ($3::bool = FALSE OR is_active = TRUE)
              AND ($4::text IS NULL OR country_code = $4)
            ORDER BY code ASC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(active_flag)
        .bind(cc_filter.as_deref())
        .fetch_all(pool)
        .await?;

        let rates = sqlx::query_as::<_, TaxRateVersion>(
            r#"
            SELECT id, tenant_id, organization_id, tax_id, rate, components,
                   effective_from, effective_to, notes, created_by, created_at
            FROM tax_rates
            WHERE tenant_id = $1 AND organization_id = $2
              AND effective_from <= $3
              AND (effective_to IS NULL OR effective_to >= $3)
            ORDER BY effective_from DESC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(today)
        .fetch_all(pool)
        .await?;

        let result = taxes
            .into_iter()
            .map(|tax| {
                let matched = rates.iter().find(|r| r.tax_id == tax.id);
                TaxCodeWithRate {
                    tax,
                    current_rate: matched.map(|r| r.rate),
                    current_components: matched.map(|r| r.components.clone()),
                    current_effective_from: matched.map(|r| r.effective_from),
                }
            })
            .collect();

        Ok(result)
    }

    pub async fn get_tax_code(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        tax_id: Uuid,
    ) -> Result<TaxCodeDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "tax:read").await?;

        let tax = sqlx::query_as::<_, TaxCode>(
            r#"
            SELECT id, tenant_id, organization_id, code, name, tax_type, country_code,
                   applies_to, is_reverse_charge, is_compound, hsn_sac_category, description,
                   output_account_id, input_account_id, is_active, created_by, created_at, updated_at
            FROM taxes
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            "#,
        )
        .bind(tax_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Tax code not found".into()))?;

        let rates = sqlx::query_as::<_, TaxRateVersion>(
            r#"
            SELECT id, tenant_id, organization_id, tax_id, rate, components,
                   effective_from, effective_to, notes, created_by, created_at
            FROM tax_rates
            WHERE tax_id = $1
            ORDER BY effective_from DESC
            "#,
        )
        .bind(tax.id)
        .fetch_all(pool)
        .await?;

        Ok(TaxCodeDetail { tax, rates })
    }

    pub async fn create_tax_code(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: CreateTaxCodeRequest,
    ) -> Result<TaxCodeDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "tax:manage").await?;

        let code = req.code.trim().to_ascii_uppercase();
        let name = req.name.trim().to_string();
        if code.is_empty() || name.is_empty() {
            return Err(AppError::Validation("code and name are required".into()));
        }
        let tax_type = req.tax_type.trim().to_ascii_lowercase();
        if !matches!(
            tax_type.as_str(),
            "gst" | "vat" | "sales_tax" | "withholding" | "zero_rated" | "exempt"
        ) {
            return Err(AppError::Validation(
                "tax_type must be one of gst, vat, sales_tax, withholding, zero_rated, exempt"
                    .into(),
            ));
        }
        let applies_to = req
            .applies_to
            .as_deref()
            .unwrap_or("both")
            .trim()
            .to_ascii_lowercase();
        if !matches!(applies_to.as_str(), "sales" | "purchases" | "both") {
            return Err(AppError::Validation(
                "applies_to must be sales, purchases, or both".into(),
            ));
        }
        if req.rate < Decimal::ZERO || req.rate > Decimal::new(100, 0) {
            return Err(AppError::Validation(
                "rate must be between 0 and 100".into(),
            ));
        }

        let mut tx = pool.begin().await?;
        let org_cc: String = sqlx::query_scalar(
            "SELECT country_code FROM organizations WHERE id = $1 AND tenant_id = $2",
        )
        .bind(org_id)
        .bind(ctx.tenant_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::NotFound("Organization not found".into()))?;

        let country_code = req
            .country_code
            .as_deref()
            .unwrap_or(&org_cc)
            .trim()
            .to_ascii_uppercase();

        let out_acc = resolve_org_account_codes_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            req.output_account_id,
            &["2200", "2100"],
            "output tax payable",
        )
        .await
        .ok();
        let in_acc = resolve_org_account_codes_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            req.input_account_id,
            &["2200", "1300"],
            "input tax credit",
        )
        .await
        .ok();

        let effective_from = req
            .effective_from
            .unwrap_or_else(|| NaiveDate::from_ymd_opt(2020, 1, 1).unwrap());
        let comps = req.components.unwrap_or_else(|| {
            vec![TaxComponentSpec {
                code: code.clone(),
                name: name.clone(),
                rate: req.rate,
            }]
        });

        let exists: Option<Uuid> =
            sqlx::query_scalar("SELECT id FROM taxes WHERE organization_id = $1 AND code = $2")
                .bind(org_id)
                .bind(&code)
                .fetch_optional(&mut *tx)
                .await?;
        if exists.is_some() {
            return Err(AppError::Conflict(format!(
                "Tax code '{}' already exists in this organization",
                code
            )));
        }

        let tax = sqlx::query_as::<_, TaxCode>(
            r#"
            INSERT INTO taxes (
                tenant_id, organization_id, code, name, tax_type, country_code,
                applies_to, is_reverse_charge, is_compound, hsn_sac_category,
                description, output_account_id, input_account_id, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
            RETURNING id, tenant_id, organization_id, code, name, tax_type, country_code,
                      applies_to, is_reverse_charge, is_compound, hsn_sac_category, description,
                      output_account_id, input_account_id, is_active, created_by, created_at, updated_at
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&code)
        .bind(&name)
        .bind(&tax_type)
        .bind(&country_code)
        .bind(&applies_to)
        .bind(req.is_reverse_charge.unwrap_or(false))
        .bind(req.is_compound.unwrap_or(false))
        .bind(req.hsn_sac_category.unwrap_or_default().trim())
        .bind(req.description.unwrap_or_default().trim())
        .bind(out_acc)
        .bind(in_acc)
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        let rate_row = sqlx::query_as::<_, TaxRateVersion>(
            r#"
            INSERT INTO tax_rates (
                tenant_id, organization_id, tax_id, rate, components, effective_from, notes, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, 'Initial version', $7)
            RETURNING id, tenant_id, organization_id, tax_id, rate, components,
                      effective_from, effective_to, notes, created_by, created_at
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(tax.id)
        .bind(req.rate)
        .bind(serde_json::to_value(&comps).unwrap_or_else(|_| json!([])))
        .bind(effective_from)
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "tax.code_create",
                resource_type: "tax",
                resource_id: Some(tax.id),
                previous_values: None,
                new_values: Some(json!({
                    "code": tax.code,
                    "country_code": tax.country_code,
                    "rate": req.rate,
                    "effective_from": effective_from
                })),
            },
        )
        .await?;

        tx.commit().await?;
        Ok(TaxCodeDetail {
            tax,
            rates: vec![rate_row],
        })
    }

    pub async fn add_rate_version(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        tax_id: Uuid,
        req: AddTaxRateVersionRequest,
    ) -> Result<TaxCodeDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "tax:manage").await?;
        if req.rate < Decimal::ZERO || req.rate > Decimal::new(100, 0) {
            return Err(AppError::Validation(
                "rate must be between 0 and 100".into(),
            ));
        }

        let mut tx = pool.begin().await?;
        let tax = sqlx::query_as::<_, TaxCode>(
            r#"
            SELECT id, tenant_id, organization_id, code, name, tax_type, country_code,
                   applies_to, is_reverse_charge, is_compound, hsn_sac_category, description,
                   output_account_id, input_account_id, is_active, created_by, created_at, updated_at
            FROM taxes
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            FOR UPDATE
            "#,
        )
        .bind(tax_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::NotFound("Tax code not found".into()))?;

        // Close out any open-ended previous rate strictly before `effective_from`
        if let Some(prev_end) = req.effective_from.pred_opt() {
            sqlx::query(
                r#"
                UPDATE tax_rates
                SET effective_to = $1
                WHERE tax_id = $2 AND effective_from < $3 AND (effective_to IS NULL OR effective_to >= $3)
                "#,
            )
            .bind(prev_end)
            .bind(tax.id)
            .bind(req.effective_from)
            .execute(&mut *tx)
            .await?;
        }

        let dup: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM tax_rates WHERE tax_id = $1 AND effective_from = $2",
        )
        .bind(tax.id)
        .bind(req.effective_from)
        .fetch_optional(&mut *tx)
        .await?;
        if dup.is_some() {
            return Err(AppError::Conflict(format!(
                "A rate version starting {} already exists for {}",
                req.effective_from, tax.code
            )));
        }

        let comps = req.components.unwrap_or_else(|| {
            vec![TaxComponentSpec {
                code: tax.code.clone(),
                name: tax.name.clone(),
                rate: req.rate,
            }]
        });

        let rate_row = sqlx::query_as::<_, TaxRateVersion>(
            r#"
            INSERT INTO tax_rates (
                tenant_id, organization_id, tax_id, rate, components, effective_from, notes, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            RETURNING id, tenant_id, organization_id, tax_id, rate, components,
                      effective_from, effective_to, notes, created_by, created_at
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(tax.id)
        .bind(req.rate)
        .bind(serde_json::to_value(&comps).unwrap_or_else(|_| json!([])))
        .bind(req.effective_from)
        .bind(req.notes.unwrap_or_else(|| "Rate revision".to_string()))
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "tax.rate_version_add",
                resource_type: "tax_rate",
                resource_id: Some(rate_row.id),
                previous_values: None,
                new_values: Some(json!({
                    "tax_code": tax.code,
                    "rate": req.rate,
                    "effective_from": req.effective_from
                })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::get_tax_code(pool, ctx, org_id, tax_id).await
    }

    /// Provisions default GST / VAT / Sales Tax codes for the specified country (or org's country_code).
    pub async fn bootstrap_country_taxes_tx(
        tx: &mut Transaction<'_, Postgres>,
        ctx: &AuthContext,
        org_id: Uuid,
        country_code_override: Option<&str>,
    ) -> Result<Vec<TaxCode>, AppError> {
        let org_cc: String = sqlx::query_scalar(
            "SELECT country_code FROM organizations WHERE id = $1 AND tenant_id = $2",
        )
        .bind(org_id)
        .bind(ctx.tenant_id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(|| AppError::NotFound("Organization not found".into()))?;

        let cc = country_code_override
            .unwrap_or(&org_cc)
            .trim()
            .to_ascii_uppercase();
        let regime = regime_for_country(&cc);

        let tax_acc = resolve_org_account_codes_tx(
            tx,
            ctx.tenant_id,
            org_id,
            None,
            &["2200", "2100"],
            "tax payable",
        )
        .await
        .ok();

        let default_effective = NaiveDate::from_ymd_opt(2020, 1, 1).unwrap();
        let mut created = Vec::new();

        for spec in regime.default_codes {
            let inserted = sqlx::query_as::<_, TaxCode>(
                r#"
                INSERT INTO taxes (
                    tenant_id, organization_id, code, name, tax_type, country_code,
                    applies_to, is_reverse_charge, is_compound, hsn_sac_category,
                    description, output_account_id, input_account_id, created_by
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, FALSE, $9, $10, $11, $11, $12)
                ON CONFLICT (organization_id, code) DO NOTHING
                RETURNING id, tenant_id, organization_id, code, name, tax_type, country_code,
                          applies_to, is_reverse_charge, is_compound, hsn_sac_category, description,
                          output_account_id, input_account_id, is_active, created_by, created_at, updated_at
                "#,
            )
            .bind(ctx.tenant_id)
            .bind(org_id)
            .bind(&spec.code)
            .bind(&spec.name)
            .bind(&spec.tax_type)
            .bind(&regime.country_code)
            .bind(&spec.applies_to)
            .bind(spec.is_reverse_charge)
            .bind(&spec.hsn_sac_category)
            .bind(&spec.description)
            .bind(tax_acc)
            .bind(ctx.user_id)
            .fetch_optional(&mut **tx)
            .await?;

            if let Some(tax) = inserted {
                sqlx::query(
                    r#"
                    INSERT INTO tax_rates (
                        tenant_id, organization_id, tax_id, rate, components, effective_from, notes, created_by
                    )
                    VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
                    ON CONFLICT (tax_id, effective_from) DO NOTHING
                    "#,
                )
                .bind(ctx.tenant_id)
                .bind(org_id)
                .bind(tax.id)
                .bind(spec.rate)
                .bind(serde_json::to_value(&spec.components).unwrap_or_else(|_| json!([])))
                .bind(default_effective)
                .bind(format!("Country template ({})", regime.country_code))
                .bind(ctx.user_id)
                .execute(&mut **tx)
                .await?;
                created.push(tax);
            }
        }

        Ok(created)
    }

    pub async fn bootstrap_country_taxes(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        country_code: Option<&str>,
    ) -> Result<Vec<TaxCode>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "tax:manage").await?;
        let mut tx = pool.begin().await?;
        let created = Self::bootstrap_country_taxes_tx(&mut tx, ctx, org_id, country_code).await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "tax.country_bootstrap",
                resource_type: "tax",
                resource_id: None,
                previous_values: None,
                new_values: Some(json!({
                    "country_code": country_code,
                    "created_count": created.len()
                })),
            },
        )
        .await?;

        tx.commit().await?;
        Ok(created)
    }

    /// Resolves effective rate (and optional custom tax account) inside an active transaction for Invoices/Bills.
    pub async fn resolve_effective_rate_tx(
        tx: &mut Transaction<'_, Postgres>,
        tenant_id: Uuid,
        org_id: Uuid,
        tax_code_id: Uuid,
        as_of_date: NaiveDate,
        is_output_tax: bool,
    ) -> Result<(Decimal, Option<Uuid>), AppError> {
        let row: Option<(Uuid, Option<Uuid>, Option<Uuid>, bool)> = sqlx::query_as(
            r#"
            SELECT id, output_account_id, input_account_id, is_active
            FROM taxes
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            "#,
        )
        .bind(tax_code_id)
        .bind(tenant_id)
        .bind(org_id)
        .fetch_optional(&mut **tx)
        .await?;

        let (_, out_acc, in_acc, is_active) = row.ok_or_else(|| {
            AppError::Validation("Selected tax_code_id does not belong to organization".into())
        })?;
        if !is_active {
            return Err(AppError::Validation("Selected tax code is inactive".into()));
        }

        let rate: Option<Decimal> = sqlx::query_scalar(
            r#"
            SELECT rate
            FROM tax_rates
            WHERE tax_id = $1 AND effective_from <= $2 AND (effective_to IS NULL OR effective_to >= $2)
            ORDER BY effective_from DESC
            LIMIT 1
            "#,
        )
        .bind(tax_code_id)
        .bind(as_of_date)
        .fetch_optional(&mut **tx)
        .await?;

        let resolved_rate = rate.ok_or_else(|| {
            AppError::Validation(format!(
                "No effective tax rate configured for tax_code_id {} on {}",
                tax_code_id, as_of_date
            ))
        })?;

        let account = if is_output_tax { out_acc } else { in_acc };
        Ok((resolved_rate, account))
    }

    pub async fn calculate_tax(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: CalculateTaxRequest,
    ) -> Result<CalculateTaxResponse, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "tax:read").await?;

        let dp: i16 = sqlx::query_scalar(
            r#"
            SELECT c.decimal_places
            FROM organizations o
            JOIN currencies c ON c.code = o.functional_currency
            WHERE o.id = $1 AND o.tenant_id = $2
            "#,
        )
        .bind(org_id)
        .bind(ctx.tenant_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Organization not found".into()))?;

        let tax = if let Some(tid) = req.tax_code_id {
            sqlx::query_as::<_, TaxCode>(
                r#"
                SELECT id, tenant_id, organization_id, code, name, tax_type, country_code,
                       applies_to, is_reverse_charge, is_compound, hsn_sac_category, description,
                       output_account_id, input_account_id, is_active, created_by, created_at, updated_at
                FROM taxes
                WHERE id = $1 AND tenant_id = $2 AND organization_id = $3 AND is_active = TRUE
                "#,
            )
            .bind(tid)
            .bind(ctx.tenant_id)
            .bind(org_id)
            .fetch_optional(pool)
            .await?
        } else if let Some(ref code) = req.tax_code {
            sqlx::query_as::<_, TaxCode>(
                r#"
                SELECT id, tenant_id, organization_id, code, name, tax_type, country_code,
                       applies_to, is_reverse_charge, is_compound, hsn_sac_category, description,
                       output_account_id, input_account_id, is_active, created_by, created_at, updated_at
                FROM taxes
                WHERE tenant_id = $1 AND organization_id = $2 AND UPPER(code) = UPPER($3) AND is_active = TRUE
                "#,
            )
            .bind(ctx.tenant_id)
            .bind(org_id)
            .bind(code.trim())
            .fetch_optional(pool)
            .await?
        } else {
            return Err(AppError::Validation(
                "Either tax_code_id or tax_code is required".into(),
            ));
        }
        .ok_or_else(|| AppError::NotFound("Active tax code not found".into()))?;

        let as_of = req
            .transaction_date
            .unwrap_or_else(|| Utc::now().date_naive());
        let rate_row = sqlx::query_as::<_, TaxRateVersion>(
            r#"
            SELECT id, tenant_id, organization_id, tax_id, rate, components,
                   effective_from, effective_to, notes, created_by, created_at
            FROM tax_rates
            WHERE tax_id = $1 AND effective_from <= $2 AND (effective_to IS NULL OR effective_to >= $2)
            ORDER BY effective_from DESC
            LIMIT 1
            "#,
        )
        .bind(tax.id)
        .bind(as_of)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| {
            AppError::Validation(format!(
                "No effective rate defined for {} on {}",
                tax.code, as_of
            ))
        })?;

        let specs: Vec<TaxComponentSpec> =
            serde_json::from_value(rate_row.components).unwrap_or_default();

        calculate_tax_pure(
            tax.id,
            &tax.code,
            &tax.name,
            &tax.country_code,
            rate_row.effective_from,
            rate_row.rate,
            req.amount,
            req.is_tax_inclusive.unwrap_or(false),
            tax.is_reverse_charge,
            &specs,
            req.supply_scope.as_deref(),
            dp as u32,
        )
    }

    async fn next_return_number_tx(
        tx: &mut Transaction<'_, Postgres>,
        org_id: Uuid,
        year: i32,
    ) -> Result<String, AppError> {
        let prefix = format!("TAX-{}-", year);
        let like = format!("{}%", prefix);
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM tax_returns WHERE organization_id = $1 AND return_number LIKE $2",
        )
        .bind(org_id)
        .bind(&like)
        .fetch_one(&mut **tx)
        .await?;
        Ok(format!("{}{:05}", prefix, count + 1))
    }

    pub async fn list_returns(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
    ) -> Result<Vec<TaxReturn>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "tax:read").await?;
        let rows = sqlx::query_as::<_, TaxReturn>(
            r#"
            SELECT id, tenant_id, organization_id, return_number, country_code, regime, form_name,
                   period_start, period_end, currency_code, status, taxable_sales_total,
                   output_tax_total, taxable_purchases_total, input_tax_total,
                   reverse_charge_tax_total, net_tax_payable, return_boxes, tax_account_id,
                   cash_account_id, settlement_journal_entry_id, notes, created_by, filed_by,
                   filed_at, paid_at, created_at, updated_at
            FROM tax_returns
            WHERE tenant_id = $1 AND organization_id = $2
            ORDER BY period_end DESC, created_at DESC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }

    pub async fn get_return(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        return_id: Uuid,
    ) -> Result<TaxReturn, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "tax:read").await?;
        sqlx::query_as::<_, TaxReturn>(
            r#"
            SELECT id, tenant_id, organization_id, return_number, country_code, regime, form_name,
                   period_start, period_end, currency_code, status, taxable_sales_total,
                   output_tax_total, taxable_purchases_total, input_tax_total,
                   reverse_charge_tax_total, net_tax_payable, return_boxes, tax_account_id,
                   cash_account_id, settlement_journal_entry_id, notes, created_by, filed_by,
                   filed_at, paid_at, created_at, updated_at
            FROM tax_returns
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            "#,
        )
        .bind(return_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Tax return not found".into()))
    }

    pub async fn generate_return(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: GenerateTaxReturnRequest,
    ) -> Result<TaxReturn, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "tax:manage").await?;
        if req.period_end < req.period_start {
            return Err(AppError::Validation(
                "period_end must be on or after period_start".into(),
            ));
        }

        let mut tx = pool.begin().await?;
        let (country_code, fn_ccy, dp): (String, String, i16) = sqlx::query_as(
            r#"
            SELECT o.country_code, o.functional_currency, c.decimal_places
            FROM organizations o
            JOIN currencies c ON c.code = o.functional_currency
            WHERE o.id = $1 AND o.tenant_id = $2
            "#,
        )
        .bind(org_id)
        .bind(ctx.tenant_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::NotFound("Organization not found".into()))?;

        let regime = regime_for_country(&country_code);
        let dp_u32 = dp as u32;

        // Aggregate posted/approved sales invoice lines converted to functional currency
        let sales_rows: Vec<(Decimal, Decimal, Decimal, Decimal, Option<bool>)> = sqlx::query_as(
            r#"
            SELECT il.line_subtotal, il.tax_amount, il.tax_rate, i.exchange_rate, t.is_reverse_charge
            FROM invoice_lines il
            JOIN invoices i ON i.id = il.invoice_id
            LEFT JOIN taxes t ON t.id = il.tax_code_id
            WHERE i.tenant_id = $1 AND i.organization_id = $2
              AND i.status IN ('approved', 'sent', 'partially_paid', 'paid')
              AND i.issue_date >= $3 AND i.issue_date <= $4
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(req.period_start)
        .bind(req.period_end)
        .fetch_all(&mut *tx)
        .await?;

        let mut taxable_sales = Decimal::ZERO;
        let mut zero_rated_sales = Decimal::ZERO;
        let mut output_tax = Decimal::ZERO;
        for (sub, tax_amt, tax_rate, fx, _) in sales_rows {
            let fn_sub = (sub * fx).round_dp(dp_u32);
            let fn_tax = (tax_amt * fx).round_dp(dp_u32);
            if tax_rate > Decimal::ZERO || fn_tax > Decimal::ZERO {
                taxable_sales += fn_sub;
                output_tax += fn_tax;
            } else {
                zero_rated_sales += fn_sub;
            }
        }

        // Aggregate posted/approved supplier bill lines converted to functional currency
        let purchase_rows: Vec<(Decimal, Decimal, Decimal, Decimal, Option<bool>)> = sqlx::query_as(
            r#"
            SELECT bl.line_subtotal, bl.tax_amount, bl.tax_rate, b.exchange_rate, t.is_reverse_charge
            FROM bill_lines bl
            JOIN bills b ON b.id = bl.bill_id
            LEFT JOIN taxes t ON t.id = bl.tax_code_id
            WHERE b.tenant_id = $1 AND b.organization_id = $2
              AND b.status IN ('approved', 'partially_paid', 'paid')
              AND b.issue_date >= $3 AND b.issue_date <= $4
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(req.period_start)
        .bind(req.period_end)
        .fetch_all(&mut *tx)
        .await?;

        let mut taxable_purchases = Decimal::ZERO;
        let mut zero_rated_purchases = Decimal::ZERO;
        let mut input_tax = Decimal::ZERO;
        let mut reverse_charge_tax = Decimal::ZERO;
        for (sub, tax_amt, tax_rate, fx, is_rc) in purchase_rows {
            let fn_sub = (sub * fx).round_dp(dp_u32);
            let fn_tax = (tax_amt * fx).round_dp(dp_u32);
            if is_rc.unwrap_or(false) {
                reverse_charge_tax += fn_tax;
            }
            if tax_rate > Decimal::ZERO || fn_tax > Decimal::ZERO {
                taxable_purchases += fn_sub;
                input_tax += fn_tax;
            } else {
                zero_rated_purchases += fn_sub;
            }
        }

        let net_tax_payable = (output_tax - input_tax).round_dp(dp_u32);
        let boxes = build_country_return_boxes(
            &regime.country_code,
            taxable_sales,
            zero_rated_sales,
            output_tax,
            taxable_purchases + zero_rated_purchases,
            input_tax,
            reverse_charge_tax,
            net_tax_payable,
        );

        let ret_num = Self::next_return_number_tx(&mut tx, org_id, req.period_end.year()).await?;
        let ret = sqlx::query_as::<_, TaxReturn>(
            r#"
            INSERT INTO tax_returns (
                tenant_id, organization_id, return_number, country_code, regime, form_name,
                period_start, period_end, currency_code, status, taxable_sales_total,
                output_tax_total, taxable_purchases_total, input_tax_total,
                reverse_charge_tax_total, net_tax_payable, return_boxes, notes, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, 'draft', $10, $11, $12, $13, $14, $15, $16, $17, $18)
            RETURNING id, tenant_id, organization_id, return_number, country_code, regime, form_name,
                      period_start, period_end, currency_code, status, taxable_sales_total,
                      output_tax_total, taxable_purchases_total, input_tax_total,
                      reverse_charge_tax_total, net_tax_payable, return_boxes, tax_account_id,
                      cash_account_id, settlement_journal_entry_id, notes, created_by, filed_by,
                      filed_at, paid_at, created_at, updated_at
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&ret_num)
        .bind(&regime.country_code)
        .bind(&regime.regime)
        .bind(&regime.return_form_name)
        .bind(req.period_start)
        .bind(req.period_end)
        .bind(&fn_ccy)
        .bind(taxable_sales)
        .bind(output_tax)
        .bind(taxable_purchases + zero_rated_purchases)
        .bind(input_tax)
        .bind(reverse_charge_tax)
        .bind(net_tax_payable)
        .bind(serde_json::to_value(&boxes).unwrap_or_else(|_| json!([])))
        .bind(req.notes.unwrap_or_default())
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "tax.return_generate",
                resource_type: "tax_return",
                resource_id: Some(ret.id),
                previous_values: None,
                new_values: Some(json!({
                    "return_number": ret.return_number,
                    "country_code": ret.country_code,
                    "output_tax_total": output_tax,
                    "input_tax_total": input_tax,
                    "net_tax_payable": net_tax_payable
                })),
            },
        )
        .await?;

        tx.commit().await?;
        Ok(ret)
    }

    pub async fn file_return(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        return_id: Uuid,
    ) -> Result<TaxReturn, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "tax:file").await?;
        let mut tx = pool.begin().await?;
        let ret = sqlx::query_as::<_, TaxReturn>(
            r#"
            SELECT id, tenant_id, organization_id, return_number, country_code, regime, form_name,
                   period_start, period_end, currency_code, status, taxable_sales_total,
                   output_tax_total, taxable_purchases_total, input_tax_total,
                   reverse_charge_tax_total, net_tax_payable, return_boxes, tax_account_id,
                   cash_account_id, settlement_journal_entry_id, notes, created_by, filed_by,
                   filed_at, paid_at, created_at, updated_at
            FROM tax_returns
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            FOR UPDATE
            "#,
        )
        .bind(return_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::NotFound("Tax return not found".into()))?;

        if ret.status != "draft" {
            return Err(AppError::Conflict(format!(
                "Only draft tax returns can be filed (current status '{}')",
                ret.status
            )));
        }

        let updated = sqlx::query_as::<_, TaxReturn>(
            r#"
            UPDATE tax_returns
            SET status = 'filed', filed_by = $1, filed_at = NOW()
            WHERE id = $2
            RETURNING id, tenant_id, organization_id, return_number, country_code, regime, form_name,
                      period_start, period_end, currency_code, status, taxable_sales_total,
                      output_tax_total, taxable_purchases_total, input_tax_total,
                      reverse_charge_tax_total, net_tax_payable, return_boxes, tax_account_id,
                      cash_account_id, settlement_journal_entry_id, notes, created_by, filed_by,
                      filed_at, paid_at, created_at, updated_at
            "#,
        )
        .bind(ctx.user_id)
        .bind(ret.id)
        .fetch_one(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "tax.return_file",
                resource_type: "tax_return",
                resource_id: Some(ret.id),
                previous_values: Some(json!({ "status": "draft" })),
                new_values: Some(json!({ "status": "filed" })),
            },
        )
        .await?;

        tx.commit().await?;
        Ok(updated)
    }

    pub async fn settle_return(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        return_id: Uuid,
        req: SettleTaxReturnRequest,
    ) -> Result<TaxReturn, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "tax:file").await?;
        let mut tx = pool.begin().await?;
        let ret = sqlx::query_as::<_, TaxReturn>(
            r#"
            SELECT id, tenant_id, organization_id, return_number, country_code, regime, form_name,
                   period_start, period_end, currency_code, status, taxable_sales_total,
                   output_tax_total, taxable_purchases_total, input_tax_total,
                   reverse_charge_tax_total, net_tax_payable, return_boxes, tax_account_id,
                   cash_account_id, settlement_journal_entry_id, notes, created_by, filed_by,
                   filed_at, paid_at, created_at, updated_at
            FROM tax_returns
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            FOR UPDATE
            "#,
        )
        .bind(return_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::NotFound("Tax return not found".into()))?;

        if ret.status != "filed" {
            return Err(AppError::Conflict(format!(
                "Only filed tax returns can be settled (current status '{}')",
                ret.status
            )));
        }

        let tax_acc = resolve_org_account_codes_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            req.tax_account_id,
            &["2200", "2100"],
            "tax payable",
        )
        .await?;
        let cash_acc = resolve_org_account_codes_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            req.cash_account_id,
            &["1010"],
            "cash",
        )
        .await?;

        let settle_date = req
            .settlement_date
            .unwrap_or_else(|| Utc::now().date_naive());
        let je_id = if ret.net_tax_payable > Decimal::ZERO {
            Some(
                JournalService::post_system_journal_tx(
                    &mut tx,
                    ctx,
                    org_id,
                    SystemJournalParams {
                        transaction_date: settle_date,
                        posting_date: settle_date,
                        currency_code: ret.currency_code.clone(),
                        exchange_rate: Decimal::ONE,
                        exchange_rate_date: Some(settle_date),
                        exchange_rate_source: "functional".into(),
                        reference_number: Some(format!("{}-PAY", ret.return_number)),
                        description: format!(
                            "{} {} Tax Settlement ({})",
                            ret.country_code, ret.regime, ret.return_number
                        ),
                        source_type: "tax_settlement".into(),
                        source_id: ret.id,
                        lines: vec![
                            JournalLineInput {
                                account_id: tax_acc,
                                description: Some(format!(
                                    "Settle {} liability",
                                    ret.return_number
                                )),
                                debit_amount: ret.net_tax_payable,
                                credit_amount: Decimal::ZERO,
                            },
                            JournalLineInput {
                                account_id: cash_acc,
                                description: Some(format!(
                                    "Tax authority payment {}",
                                    ret.return_number
                                )),
                                debit_amount: Decimal::ZERO,
                                credit_amount: ret.net_tax_payable,
                            },
                        ],
                    },
                )
                .await?,
            )
        } else if ret.net_tax_payable < Decimal::ZERO {
            let refund = ret.net_tax_payable.abs();
            Some(
                JournalService::post_system_journal_tx(
                    &mut tx,
                    ctx,
                    org_id,
                    SystemJournalParams {
                        transaction_date: settle_date,
                        posting_date: settle_date,
                        currency_code: ret.currency_code.clone(),
                        exchange_rate: Decimal::ONE,
                        exchange_rate_date: Some(settle_date),
                        exchange_rate_source: "functional".into(),
                        reference_number: Some(format!("{}-REF", ret.return_number)),
                        description: format!(
                            "{} {} Tax Refund ({})",
                            ret.country_code, ret.regime, ret.return_number
                        ),
                        source_type: "tax_settlement".into(),
                        source_id: ret.id,
                        lines: vec![
                            JournalLineInput {
                                account_id: cash_acc,
                                description: Some(format!(
                                    "Tax refund received {}",
                                    ret.return_number
                                )),
                                debit_amount: refund,
                                credit_amount: Decimal::ZERO,
                            },
                            JournalLineInput {
                                account_id: tax_acc,
                                description: Some(format!(
                                    "Clear input tax credit {}",
                                    ret.return_number
                                )),
                                debit_amount: Decimal::ZERO,
                                credit_amount: refund,
                            },
                        ],
                    },
                )
                .await?,
            )
        } else {
            None
        };

        let updated = sqlx::query_as::<_, TaxReturn>(
            r#"
            UPDATE tax_returns
            SET status = 'paid', tax_account_id = $1, cash_account_id = $2,
                settlement_journal_entry_id = $3, paid_at = NOW()
            WHERE id = $4
            RETURNING id, tenant_id, organization_id, return_number, country_code, regime, form_name,
                      period_start, period_end, currency_code, status, taxable_sales_total,
                      output_tax_total, taxable_purchases_total, input_tax_total,
                      reverse_charge_tax_total, net_tax_payable, return_boxes, tax_account_id,
                      cash_account_id, settlement_journal_entry_id, notes, created_by, filed_by,
                      filed_at, paid_at, created_at, updated_at
            "#,
        )
        .bind(tax_acc)
        .bind(cash_acc)
        .bind(je_id)
        .bind(ret.id)
        .fetch_one(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "tax.return_settle",
                resource_type: "tax_return",
                resource_id: Some(ret.id),
                previous_values: Some(json!({ "status": "filed" })),
                new_values: Some(json!({ "status": "paid", "settlement_journal_entry_id": je_id })),
            },
        )
        .await?;

        tx.commit().await?;
        Ok(updated)
    }

    /// Computes organization-level tax KPI totals on the backend using exact decimal arithmetic.
    pub async fn get_summary(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
    ) -> Result<TaxSummary, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "tax:read").await?;

        let (output_tax_total, input_tax_total, net_tax_payable, filed_returns_count): (
            Decimal,
            Decimal,
            Decimal,
            i64,
        ) = sqlx::query_as(
            r#"
            SELECT
                COALESCE(SUM(output_tax_total), 0),
                COALESCE(SUM(input_tax_total), 0),
                COALESCE(SUM(net_tax_payable), 0),
                COUNT(*) FILTER (WHERE status IN ('filed', 'paid'))
            FROM tax_returns
            WHERE tenant_id = $1 AND organization_id = $2 AND status <> 'cancelled'
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_one(pool)
        .await?;

        let active_codes_count: i64 = sqlx::query_scalar(
            r#"
            SELECT COUNT(*)
            FROM taxes
            WHERE tenant_id = $1 AND organization_id = $2 AND is_active = TRUE
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_one(pool)
        .await?;

        Ok(TaxSummary {
            output_tax_total,
            input_tax_total,
            net_tax_payable,
            active_codes_count,
            filed_returns_count,
        })
    }
}

#[allow(clippy::too_many_arguments)]
fn build_country_return_boxes(
    country_code: &str,
    taxable_sales: Decimal,
    zero_rated_sales: Decimal,
    output_tax: Decimal,
    total_purchases: Decimal,
    input_tax: Decimal,
    reverse_charge_tax: Decimal,
    net_tax_payable: Decimal,
) -> Vec<TaxReturnBox> {
    let b = |code: &str, label: &str, amount: Decimal, cat: &str| TaxReturnBox {
        box_code: code.to_string(),
        label: label.to_string(),
        amount,
        category: cat.to_string(),
    };

    match country_code {
        "IN" => {
            let half_out = (output_tax / Decimal::new(2, 0)).round_dp(2);
            let other_half = (output_tax - half_out).round_dp(2);
            vec![
                b(
                    "3.1(a)",
                    "Outward Taxable Supplies (Excl. Tax)",
                    taxable_sales,
                    "output",
                ),
                b(
                    "3.1(b)",
                    "Outward Zero-Rated / Export Supplies",
                    zero_rated_sales,
                    "output",
                ),
                b(
                    "3.1-CGST",
                    "Output CGST Component (50% intra-state)",
                    half_out,
                    "tax_out",
                ),
                b(
                    "3.1-SGST",
                    "Output SGST Component (50% intra-state)",
                    other_half,
                    "tax_out",
                ),
                b(
                    "4(A)(5)",
                    "Eligible Input Tax Credit (ITC) from Bills",
                    input_tax,
                    "tax_in",
                ),
                b(
                    "6.1",
                    "Net GST Payable / (ITC Carryforward)",
                    net_tax_payable,
                    "net",
                ),
            ]
        }
        "GB" => vec![
            b(
                "Box 1",
                "VAT due in the period on sales and other outputs",
                output_tax,
                "tax_out",
            ),
            b(
                "Box 4",
                "VAT reclaimed on purchases and other inputs",
                input_tax,
                "tax_in",
            ),
            b(
                "Box 5",
                "Net VAT to pay to HMRC (or reclaim)",
                net_tax_payable,
                "net",
            ),
            b(
                "Box 6",
                "Total value of sales and all other outputs excl. VAT",
                taxable_sales + zero_rated_sales,
                "output",
            ),
            b(
                "Box 7",
                "Total value of purchases and all other inputs excl. VAT",
                total_purchases,
                "input",
            ),
        ],
        "AE" => vec![
            b(
                "1a",
                "Standard Rated Taxable Supplies",
                taxable_sales,
                "output",
            ),
            b(
                "1-VAT",
                "Output VAT on Standard Rated Supplies (5%)",
                output_tax,
                "tax_out",
            ),
            b(
                "3",
                "Supplies Subject to Reverse Charge (Purchases)",
                reverse_charge_tax,
                "rc",
            ),
            b("4", "Zero-Rated Supplies", zero_rated_sales, "output"),
            b(
                "9",
                "Standard Rated Expenses Excl. VAT",
                total_purchases,
                "input",
            ),
            b(
                "9-VAT",
                "Recoverable Input VAT on Expenses",
                input_tax,
                "tax_in",
            ),
            b(
                "13",
                "Net VAT Payable / (Recoverable)",
                net_tax_payable,
                "net",
            ),
        ],
        "SG" => vec![
            b(
                "Box 1",
                "Total Value of Standard-Rated Supplies",
                taxable_sales,
                "output",
            ),
            b(
                "Box 2",
                "Total Value of Zero-Rated Supplies",
                zero_rated_sales,
                "output",
            ),
            b(
                "Box 5",
                "Total Value of Taxable Purchases",
                total_purchases,
                "input",
            ),
            b("Box 6", "Output Tax Due", output_tax, "tax_out"),
            b(
                "Box 7",
                "Input Tax and Refunds Claimed",
                input_tax,
                "tax_in",
            ),
            b(
                "Box 8",
                "Net GST to be Paid to / (Claimed from) IRAS",
                net_tax_payable,
                "net",
            ),
        ],
        "US" => vec![
            b(
                "Line 1",
                "Gross Sales & Revenue",
                taxable_sales + zero_rated_sales,
                "output",
            ),
            b(
                "Line 2",
                "Exempt / Resale Sales",
                zero_rated_sales,
                "output",
            ),
            b("Line 3", "Net Taxable Sales", taxable_sales, "output"),
            b("Line 4", "Total Sales Tax Collected", output_tax, "tax_out"),
            b(
                "Line 5",
                "Creditable Tax on Taxable Purchases",
                input_tax,
                "tax_in",
            ),
            b(
                "Line 6",
                "Net Sales Tax Remittance Due",
                net_tax_payable,
                "net",
            ),
        ],
        _ => vec![
            b("T1", "Taxable Sales (Excl. Tax)", taxable_sales, "output"),
            b(
                "T2",
                "Zero-Rated / Exempt Sales",
                zero_rated_sales,
                "output",
            ),
            b("T3", "Output VAT / GST Collected", output_tax, "tax_out"),
            b("T4", "Taxable Purchases", total_purchases, "input"),
            b("T5", "Input VAT / GST Credit", input_tax, "tax_in"),
            b("T6", "Reverse Charge Tax", reverse_charge_tax, "rc"),
            b(
                "T7",
                "Net Tax Payable / (Refundable)",
                net_tax_payable,
                "net",
            ),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calculates_india_gst_intra_vs_inter_state_and_inclusive_vat() {
        let tid = Uuid::new_v4();
        let dt = NaiveDate::from_ymd_opt(2026, 12, 26).unwrap();
        let comps = vec![
            TaxComponentSpec {
                code: "CGST".into(),
                name: "Central GST".into(),
                rate: Decimal::new(9, 0),
            },
            TaxComponentSpec {
                code: "SGST".into(),
                name: "State GST".into(),
                rate: Decimal::new(9, 0),
            },
        ];

        // Intra-state 18% on 1000.00 -> CGST 90.00 + SGST 90.00 = 180.00, gross 1180.00
        let intra = calculate_tax_pure(
            tid,
            "IN-GST-18",
            "GST 18%",
            "IN",
            dt,
            Decimal::new(18, 0),
            Decimal::new(1000, 0),
            false,
            false,
            &comps,
            Some("intra_state"),
            2,
        )
        .unwrap();
        assert_eq!(intra.net_amount, Decimal::new(100000, 2));
        assert_eq!(intra.tax_amount, Decimal::new(18000, 2));
        assert_eq!(intra.gross_amount, Decimal::new(118000, 2));
        assert_eq!(intra.components.len(), 2);
        assert_eq!(intra.components[0].code, "CGST");
        assert_eq!(intra.components[0].amount, Decimal::new(9000, 2));
        assert_eq!(intra.components[1].code, "SGST");
        assert_eq!(intra.components[1].amount, Decimal::new(9000, 2));

        // Inter-state 18% on 1000.00 -> single IGST 180.00 component
        let inter = calculate_tax_pure(
            tid,
            "IN-GST-18",
            "GST 18%",
            "IN",
            dt,
            Decimal::new(18, 0),
            Decimal::new(1000, 0),
            false,
            false,
            &comps,
            Some("inter_state"),
            2,
        )
        .unwrap();
        assert_eq!(inter.components.len(), 1);
        assert_eq!(inter.components[0].code, "IGST");
        assert_eq!(inter.components[0].amount, Decimal::new(18000, 2));

        // Tax-inclusive UK VAT 20% on 120.00 gross -> net 100.00, tax 20.00
        let uk_inc = calculate_tax_pure(
            tid,
            "UK-VAT-20",
            "UK VAT 20%",
            "GB",
            dt,
            Decimal::new(20, 0),
            Decimal::new(120, 0),
            true,
            false,
            &[],
            None,
            2,
        )
        .unwrap();
        assert_eq!(uk_inc.net_amount, Decimal::new(10000, 2));
        assert_eq!(uk_inc.tax_amount, Decimal::new(2000, 2));
        assert_eq!(uk_inc.gross_amount, Decimal::new(12000, 2));
    }
}
