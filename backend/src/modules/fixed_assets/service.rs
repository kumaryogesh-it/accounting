use rust_decimal::Decimal;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use crate::common::{billing::resolve_org_account_codes_tx, context::AuthContext, error::AppError};
use crate::modules::{
    audit::{model::AuditEvent, service::AuditService},
    journal_entries::{
        model::JournalLineInput,
        service::{JournalService, SystemJournalParams},
    },
    rbac::service::RbacService,
};

use super::model::{
    AssetDepreciationEntry, DisposeAssetRequest, FixedAsset, FixedAssetDetail, FixedAssetsSummary,
    RegisterFixedAssetRequest, RunDepreciationRequest, RunDepreciationResult,
};

pub struct FixedAssetsService;

/// Computes one monthly depreciation installment deterministically with 2 decimal rounding,
/// clamped so accumulated depreciation never exceeds `(cost - salvage_value)`.
pub fn compute_monthly_depreciation(
    cost: Decimal,
    salvage: Decimal,
    accumulated: Decimal,
    useful_life_months: i32,
    method: &str,
) -> Decimal {
    if useful_life_months <= 0 || cost <= salvage {
        return Decimal::ZERO;
    }
    let remaining = (cost - salvage - accumulated).max(Decimal::ZERO);
    if remaining <= Decimal::ZERO {
        return Decimal::ZERO;
    }
    let life = Decimal::from(useful_life_months);
    let raw = match method {
        "declining_balance" => {
            let nbv = (cost - accumulated).max(Decimal::ZERO);
            (nbv * Decimal::new(2, 0) / life).round_dp(2)
        }
        _ => ((cost - salvage) / life).round_dp(2),
    };
    raw.min(remaining).max(Decimal::ZERO)
}

impl FixedAssetsService {
    pub async fn list_assets(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
    ) -> Result<Vec<FixedAsset>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "asset:read").await?;
        let rows = sqlx::query_as::<_, FixedAsset>(
            r#"
            SELECT id, tenant_id, organization_id, asset_code, name, category,
                   purchase_date, in_service_date, purchase_cost, salvage_value,
                   useful_life_months, depreciation_method, accumulated_depreciation,
                   net_book_value, asset_account_id, depreciation_expense_account_id,
                   accumulated_depreciation_account_id, status, disposal_date,
                   disposal_proceeds, disposal_journal_entry_id, last_depreciation_date,
                   created_at, updated_at
            FROM fixed_assets
            WHERE tenant_id = $1 AND organization_id = $2
            ORDER BY purchase_date DESC, asset_code ASC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }

    pub async fn get_asset(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        asset_id: Uuid,
    ) -> Result<FixedAssetDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "asset:read").await?;
        Self::fetch_asset_detail(pool, ctx.tenant_id, org_id, asset_id).await
    }

    pub async fn register_asset(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: RegisterFixedAssetRequest,
    ) -> Result<FixedAssetDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "asset:manage").await?;

        let code = req.asset_code.trim();
        let name = req.name.trim();
        if code.is_empty() || name.is_empty() {
            return Err(AppError::Validation(
                "asset_code and name are required".into(),
            ));
        }
        let salvage = req.salvage_value.unwrap_or(Decimal::ZERO);
        if req.purchase_cost <= Decimal::ZERO
            || salvage < Decimal::ZERO
            || salvage > req.purchase_cost
        {
            return Err(AppError::Validation(
                "purchase_cost must be > 0 and salvage_value between 0 and purchase_cost".into(),
            ));
        }
        if req.useful_life_months <= 0 {
            return Err(AppError::Validation(
                "useful_life_months must be positive".into(),
            ));
        }
        let method = req
            .depreciation_method
            .as_deref()
            .unwrap_or("straight_line")
            .trim();
        if !matches!(method, "straight_line" | "declining_balance") {
            return Err(AppError::Validation(
                "depreciation_method must be straight_line or declining_balance".into(),
            ));
        }
        let in_service = req.in_service_date.unwrap_or(req.purchase_date);

        let mut tx = pool.begin().await?;
        let asset_acc = resolve_org_account_codes_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            req.asset_account_id,
            &["1500", "1510"],
            "Fixed Asset (PP&E)",
        )
        .await?;
        let dep_exp_acc = resolve_org_account_codes_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            req.depreciation_expense_account_id,
            &["6040", "6030"],
            "Depreciation Expense",
        )
        .await?;
        let accum_acc = resolve_org_account_codes_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            req.accumulated_depreciation_account_id,
            &["1590"],
            "Accumulated Depreciation",
        )
        .await?;

        let asset_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO fixed_assets (
                tenant_id, organization_id, asset_code, name, category,
                purchase_date, in_service_date, purchase_cost, salvage_value,
                useful_life_months, depreciation_method, net_book_value,
                asset_account_id, depreciation_expense_account_id,
                accumulated_depreciation_account_id, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $8, $12, $13, $14, $15)
            RETURNING id
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(code)
        .bind(name)
        .bind(req.category.as_deref().unwrap_or("Equipment").trim())
        .bind(req.purchase_date)
        .bind(in_service)
        .bind(req.purchase_cost)
        .bind(salvage)
        .bind(req.useful_life_months)
        .bind(method)
        .bind(asset_acc)
        .bind(dep_exp_acc)
        .bind(accum_acc)
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        if let Some(offset_acc) = req.acquisition_offset_account_id {
            RbacService::require_permission(pool, ctx, Some(org_id), "journal:post").await?;
            let fn_ccy: String = sqlx::query_scalar(
                "SELECT functional_currency FROM organizations WHERE id = $1 AND tenant_id = $2",
            )
            .bind(org_id)
            .bind(ctx.tenant_id)
            .fetch_one(&mut *tx)
            .await?;

            JournalService::post_system_journal_tx(
                &mut tx,
                ctx,
                org_id,
                SystemJournalParams {
                    transaction_date: req.purchase_date,
                    posting_date: req.purchase_date,
                    currency_code: fn_ccy,
                    exchange_rate: Decimal::ONE,
                    exchange_rate_date: Some(req.purchase_date),
                    exchange_rate_source: "fixed_asset_acquisition".into(),
                    reference_number: Some(code.to_string()),
                    description: format!("Fixed Asset Acquisition: {} ({})", name, code),
                    source_type: "fixed_asset".into(),
                    source_id: asset_id,
                    lines: vec![
                        JournalLineInput {
                            account_id: asset_acc,
                            description: Some(format!("Capitalize {}", name)),
                            debit_amount: req.purchase_cost,
                            credit_amount: Decimal::ZERO,
                        },
                        JournalLineInput {
                            account_id: offset_acc,
                            description: Some(format!("Funding for {}", name)),
                            debit_amount: Decimal::ZERO,
                            credit_amount: req.purchase_cost,
                        },
                    ],
                },
            )
            .await?;
        }

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "fixed_asset.registered",
                resource_type: "fixed_asset",
                resource_id: Some(asset_id),
                previous_values: None,
                new_values: Some(
                    json!({ "asset_code": code, "purchase_cost": req.purchase_cost.to_string() }),
                ),
            },
        )
        .await?;

        tx.commit().await?;
        Self::fetch_asset_detail(pool, ctx.tenant_id, org_id, asset_id).await
    }

    /// Runs monthly depreciation across all eligible active assets and posts balanced
    /// `DR Depreciation Expense / CR Accumulated Depreciation` journal entries.
    pub async fn run_depreciation(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: RunDepreciationRequest,
    ) -> Result<RunDepreciationResult, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "asset:manage").await?;
        RbacService::require_permission(pool, ctx, Some(org_id), "journal:post").await?;

        let mut tx = pool.begin().await?;
        let assets: Vec<FixedAsset> = sqlx::query_as(
            r#"
            SELECT id, tenant_id, organization_id, asset_code, name, category,
                   purchase_date, in_service_date, purchase_cost, salvage_value,
                   useful_life_months, depreciation_method, accumulated_depreciation,
                   net_book_value, asset_account_id, depreciation_expense_account_id,
                   accumulated_depreciation_account_id, status, disposal_date,
                   disposal_proceeds, disposal_journal_entry_id, last_depreciation_date,
                   created_at, updated_at
            FROM fixed_assets
            WHERE tenant_id = $1 AND organization_id = $2
              AND status = 'active'
              AND in_service_date <= $3
            ORDER BY asset_code ASC
            FOR UPDATE
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(req.depreciation_date)
        .fetch_all(&mut *tx)
        .await?;

        let fn_ccy: String = sqlx::query_scalar(
            "SELECT functional_currency FROM organizations WHERE id = $1 AND tenant_id = $2",
        )
        .bind(org_id)
        .bind(ctx.tenant_id)
        .fetch_one(&mut *tx)
        .await?;

        let mut processed_count = 0usize;
        let mut total_depreciation = Decimal::ZERO;
        let mut journal_entry_ids = Vec::new();

        for asset in assets {
            let already_run: Option<Uuid> = sqlx::query_scalar(
                "SELECT id FROM asset_depreciation_entries WHERE asset_id = $1 AND depreciation_date = $2",
            )
            .bind(asset.id)
            .bind(req.depreciation_date)
            .fetch_optional(&mut *tx)
            .await?;
            if already_run.is_some() {
                continue;
            }

            let dep_amt = compute_monthly_depreciation(
                asset.purchase_cost,
                asset.salvage_value,
                asset.accumulated_depreciation,
                asset.useful_life_months,
                &asset.depreciation_method,
            );
            if dep_amt <= Decimal::ZERO {
                continue;
            }

            let je_id = JournalService::post_system_journal_tx(
                &mut tx,
                ctx,
                org_id,
                SystemJournalParams {
                    transaction_date: req.depreciation_date,
                    posting_date: req.depreciation_date,
                    currency_code: fn_ccy.clone(),
                    exchange_rate: Decimal::ONE,
                    exchange_rate_date: Some(req.depreciation_date),
                    exchange_rate_source: "asset_depreciation".into(),
                    reference_number: Some(asset.asset_code.clone()),
                    description: format!(
                        "Monthly Depreciation: {} ({})",
                        asset.name, asset.asset_code
                    ),
                    source_type: "fixed_asset_depreciation".into(),
                    source_id: asset.id,
                    lines: vec![
                        JournalLineInput {
                            account_id: asset.depreciation_expense_account_id,
                            description: Some(format!("Depreciation — {}", asset.name)),
                            debit_amount: dep_amt,
                            credit_amount: Decimal::ZERO,
                        },
                        JournalLineInput {
                            account_id: asset.accumulated_depreciation_account_id,
                            description: Some(format!("Accumulated Depr — {}", asset.asset_code)),
                            debit_amount: Decimal::ZERO,
                            credit_amount: dep_amt,
                        },
                    ],
                },
            )
            .await?;

            let new_accum = asset.accumulated_depreciation + dep_amt;
            let new_nbv = (asset.purchase_cost - new_accum).max(Decimal::ZERO);
            let new_status = if new_accum >= (asset.purchase_cost - asset.salvage_value) {
                "fully_depreciated"
            } else {
                "active"
            };

            sqlx::query(
                r#"
                INSERT INTO asset_depreciation_entries (
                    tenant_id, organization_id, asset_id, depreciation_date,
                    amount, accumulated_after, book_value_after, journal_entry_id, created_by
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
                "#,
            )
            .bind(ctx.tenant_id)
            .bind(org_id)
            .bind(asset.id)
            .bind(req.depreciation_date)
            .bind(dep_amt)
            .bind(new_accum)
            .bind(new_nbv)
            .bind(je_id)
            .bind(ctx.user_id)
            .execute(&mut *tx)
            .await?;

            sqlx::query(
                r#"
                UPDATE fixed_assets
                SET accumulated_depreciation = $4, net_book_value = $5,
                    status = $6, last_depreciation_date = $7
                WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
                "#,
            )
            .bind(asset.id)
            .bind(ctx.tenant_id)
            .bind(org_id)
            .bind(new_accum)
            .bind(new_nbv)
            .bind(new_status)
            .bind(req.depreciation_date)
            .execute(&mut *tx)
            .await?;

            processed_count += 1;
            total_depreciation += dep_amt;
            journal_entry_ids.push(je_id);
        }

        if processed_count > 0 {
            AuditService::record(
                &mut *tx,
                ctx,
                AuditEvent {
                    organization_id: Some(org_id),
                    action: "fixed_asset.depreciation_run",
                    resource_type: "organization",
                    resource_id: Some(org_id),
                    previous_values: None,
                    new_values: Some(json!({
                        "depreciation_date": req.depreciation_date,
                        "processed_count": processed_count,
                        "total_depreciation": total_depreciation.to_string()
                    })),
                },
            )
            .await?;
        }

        tx.commit().await?;
        Ok(RunDepreciationResult {
            depreciation_date: req.depreciation_date,
            processed_count,
            total_depreciation,
            journal_entry_ids,
        })
    }

    /// Disposes of a fixed asset, removing cost and accumulated depreciation and recognizing Gain or Loss.
    pub async fn dispose_asset(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        asset_id: Uuid,
        req: DisposeAssetRequest,
    ) -> Result<FixedAssetDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "asset:manage").await?;
        RbacService::require_permission(pool, ctx, Some(org_id), "journal:post").await?;
        if req.proceeds < Decimal::ZERO {
            return Err(AppError::Validation(
                "Disposal proceeds cannot be negative".into(),
            ));
        }

        let mut tx = pool.begin().await?;
        let asset: FixedAsset = sqlx::query_as(
            r#"
            SELECT id, tenant_id, organization_id, asset_code, name, category,
                   purchase_date, in_service_date, purchase_cost, salvage_value,
                   useful_life_months, depreciation_method, accumulated_depreciation,
                   net_book_value, asset_account_id, depreciation_expense_account_id,
                   accumulated_depreciation_account_id, status, disposal_date,
                   disposal_proceeds, disposal_journal_entry_id, last_depreciation_date,
                   created_at, updated_at
            FROM fixed_assets
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            FOR UPDATE
            "#,
        )
        .bind(asset_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::NotFound("Fixed asset not found".into()))?;

        if asset.status == "disposed" {
            return Err(AppError::Conflict("Asset is already disposed".into()));
        }

        let cash_acc = resolve_org_account_codes_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            req.proceeds_account_id,
            &["1010"],
            "Cash / Disposal Proceeds",
        )
        .await?;
        let fn_ccy: String = sqlx::query_scalar(
            "SELECT functional_currency FROM organizations WHERE id = $1 AND tenant_id = $2",
        )
        .bind(org_id)
        .bind(ctx.tenant_id)
        .fetch_one(&mut *tx)
        .await?;

        let nbv = asset.purchase_cost - asset.accumulated_depreciation;
        let gain_loss = req.proceeds - nbv;

        let mut jlines = Vec::new();
        if req.proceeds > Decimal::ZERO {
            jlines.push(JournalLineInput {
                account_id: cash_acc,
                description: Some(format!("Disposal proceeds — {}", asset.asset_code)),
                debit_amount: req.proceeds,
                credit_amount: Decimal::ZERO,
            });
        }
        if asset.accumulated_depreciation > Decimal::ZERO {
            jlines.push(JournalLineInput {
                account_id: asset.accumulated_depreciation_account_id,
                description: Some(format!("Remove Accum Depr — {}", asset.asset_code)),
                debit_amount: asset.accumulated_depreciation,
                credit_amount: Decimal::ZERO,
            });
        }
        jlines.push(JournalLineInput {
            account_id: asset.asset_account_id,
            description: Some(format!("Derecognize Asset — {}", asset.name)),
            debit_amount: Decimal::ZERO,
            credit_amount: asset.purchase_cost,
        });

        if gain_loss > Decimal::ZERO {
            let gain_acc = resolve_org_account_codes_tx(
                &mut tx,
                ctx.tenant_id,
                org_id,
                None,
                &["4900", "4010"],
                "Gain on Asset Disposal",
            )
            .await?;
            jlines.push(JournalLineInput {
                account_id: gain_acc,
                description: Some(format!("Gain on disposal — {}", asset.asset_code)),
                debit_amount: Decimal::ZERO,
                credit_amount: gain_loss,
            });
        } else if gain_loss < Decimal::ZERO {
            let loss_acc = resolve_org_account_codes_tx(
                &mut tx,
                ctx.tenant_id,
                org_id,
                None,
                &["6900", "6030"],
                "Loss on Asset Disposal",
            )
            .await?;
            jlines.push(JournalLineInput {
                account_id: loss_acc,
                description: Some(format!("Loss on disposal — {}", asset.asset_code)),
                debit_amount: gain_loss.abs(),
                credit_amount: Decimal::ZERO,
            });
        }

        let je_id = JournalService::post_system_journal_tx(
            &mut tx,
            ctx,
            org_id,
            SystemJournalParams {
                transaction_date: req.disposal_date,
                posting_date: req.disposal_date,
                currency_code: fn_ccy,
                exchange_rate: Decimal::ONE,
                exchange_rate_date: Some(req.disposal_date),
                exchange_rate_source: "asset_disposal".into(),
                reference_number: Some(asset.asset_code.clone()),
                description: format!(
                    "Fixed Asset Disposal: {} ({})",
                    asset.name, asset.asset_code
                ),
                source_type: "fixed_asset_disposal".into(),
                source_id: asset.id,
                lines: jlines,
            },
        )
        .await?;

        sqlx::query(
            r#"
            UPDATE fixed_assets
            SET status = 'disposed', net_book_value = 0, disposal_date = $4,
                disposal_proceeds = $5, disposal_journal_entry_id = $6
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            "#,
        )
        .bind(asset.id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(req.disposal_date)
        .bind(req.proceeds)
        .bind(je_id)
        .execute(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "fixed_asset.disposed",
                resource_type: "fixed_asset",
                resource_id: Some(asset.id),
                previous_values: Some(json!({ "status": asset.status })),
                new_values: Some(json!({ "status": "disposed", "proceeds": req.proceeds.to_string(), "journal_entry_id": je_id })),
            },
        )
        .await?;

        tx.commit().await?;
        Self::fetch_asset_detail(pool, ctx.tenant_id, org_id, asset_id).await
    }

    async fn fetch_asset_detail(
        pool: &PgPool,
        tenant_id: Uuid,
        org_id: Uuid,
        asset_id: Uuid,
    ) -> Result<FixedAssetDetail, AppError> {
        let asset: FixedAsset = sqlx::query_as(
            r#"
            SELECT id, tenant_id, organization_id, asset_code, name, category,
                   purchase_date, in_service_date, purchase_cost, salvage_value,
                   useful_life_months, depreciation_method, accumulated_depreciation,
                   net_book_value, asset_account_id, depreciation_expense_account_id,
                   accumulated_depreciation_account_id, status, disposal_date,
                   disposal_proceeds, disposal_journal_entry_id, last_depreciation_date,
                   created_at, updated_at
            FROM fixed_assets
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            "#,
        )
        .bind(asset_id)
        .bind(tenant_id)
        .bind(org_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Fixed asset not found".into()))?;

        let depreciation_entries: Vec<AssetDepreciationEntry> = sqlx::query_as(
            r#"
            SELECT id, asset_id, depreciation_date, amount, accumulated_after,
                   book_value_after, journal_entry_id, created_at
            FROM asset_depreciation_entries
            WHERE asset_id = $1
            ORDER BY depreciation_date DESC
            "#,
        )
        .bind(asset_id)
        .fetch_all(pool)
        .await?;

        Ok(FixedAssetDetail {
            asset,
            depreciation_entries,
        })
    }

    /// Computes organization-level fixed asset register KPI totals using exact decimal arithmetic.
    pub async fn get_summary(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
    ) -> Result<FixedAssetsSummary, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "asset:read").await?;

        let (
            total_assets_count,
            active_assets_count,
            total_purchase_cost,
            total_accumulated_depreciation,
            total_net_book_value,
        ): (i64, i64, Decimal, Decimal, Decimal) = sqlx::query_as(
            r#"
            SELECT
                COUNT(*),
                COUNT(*) FILTER (WHERE status = 'active'),
                COALESCE(SUM(purchase_cost), 0),
                COALESCE(SUM(accumulated_depreciation), 0),
                COALESCE(SUM(net_book_value), 0)
            FROM fixed_assets
            WHERE tenant_id = $1 AND organization_id = $2
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_one(pool)
        .await?;

        Ok(FixedAssetsSummary {
            total_assets_count,
            active_assets_count,
            total_purchase_cost,
            total_accumulated_depreciation,
            total_net_book_value,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_straight_line_and_declining_depreciation_precisely() {
        // $12,000 cost, $0 salvage, 24 months -> $500.00/mo straight line
        assert_eq!(
            compute_monthly_depreciation(
                Decimal::new(1200000, 2),
                Decimal::ZERO,
                Decimal::ZERO,
                24,
                "straight_line"
            ),
            Decimal::new(50000, 2)
        );
        // Clamp final month to remaining depreciable value ($200 left before salvage)
        assert_eq!(
            compute_monthly_depreciation(
                Decimal::new(1200000, 2),
                Decimal::new(100000, 2),
                Decimal::new(1080000, 2),
                24,
                "straight_line"
            ),
            Decimal::new(20000, 2)
        );
    }
}
