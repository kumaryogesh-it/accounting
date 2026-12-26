use chrono::Datelike;
use rust_decimal::Decimal;
use serde_json::json;
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::common::{billing::resolve_org_account_codes_tx, context::AuthContext, error::AppError};
use crate::modules::{
    audit::{model::AuditEvent, service::AuditService},
    inventory::model::{
        CreateInventoryItemRequest, InventoryFilter, InventoryItem, InventoryMovement,
        InventoryValuationSummary, RecordStockMovementRequest,
    },
    journal_entries::{
        model::JournalLineInput,
        service::{JournalService, SystemJournalParams},
    },
    rbac::service::RbacService,
};

pub struct InventoryService;

/// Computes perpetual weighted-average valuation state after a stock movement.
pub fn compute_weighted_avg_update(
    old_qty: Decimal,
    old_total_value: Decimal,
    old_unit_cost: Decimal,
    is_inbound: bool,
    qty: Decimal,
    inbound_unit_cost: Option<Decimal>,
) -> Result<(Decimal, Decimal, Decimal, Decimal), AppError> {
    if qty <= Decimal::ZERO {
        return Err(AppError::Validation(
            "Movement quantity must be positive".into(),
        ));
    }

    if is_inbound {
        let unit_cost = inbound_unit_cost.unwrap_or(old_unit_cost);
        if unit_cost < Decimal::ZERO {
            return Err(AppError::Validation("Unit cost cannot be negative".into()));
        }
        let move_cost = (qty * unit_cost).round_dp(4);
        let new_qty = old_qty + qty;
        let new_val = (old_total_value + move_cost).round_dp(4);
        let new_avg = if new_qty > Decimal::ZERO {
            (new_val / new_qty).round_dp(4)
        } else {
            Decimal::ZERO
        };
        Ok((move_cost, new_qty, new_avg, new_val))
    } else {
        if qty > old_qty {
            return Err(AppError::Conflict(format!(
                "Insufficient stock on hand: requested {}, available {}",
                qty, old_qty
            )));
        }
        let unit_cost = inbound_unit_cost.unwrap_or(old_unit_cost);
        if unit_cost < Decimal::ZERO {
            return Err(AppError::Validation("Unit cost cannot be negative".into()));
        }
        let move_cost = (qty * unit_cost).round_dp(4);
        let new_qty = old_qty - qty;
        let new_val = if new_qty == Decimal::ZERO {
            Decimal::ZERO
        } else {
            (old_total_value - move_cost).max(Decimal::ZERO).round_dp(4)
        };
        let new_avg = if new_qty == Decimal::ZERO {
            old_unit_cost
        } else {
            (new_val / new_qty).round_dp(4)
        };
        Ok((move_cost, new_qty, new_avg, new_val))
    }
}

impl InventoryService {
    async fn next_movement_number_tx(
        tx: &mut Transaction<'_, Postgres>,
        org_id: Uuid,
        year: i32,
    ) -> Result<String, AppError> {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM inventory_movements WHERE organization_id = $1",
        )
        .bind(org_id)
        .fetch_one(&mut **tx)
        .await?;
        Ok(format!("INV-MOV-{}-{:05}", year, count + 1))
    }

    pub async fn list_items(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        filter: InventoryFilter,
    ) -> Result<Vec<InventoryItem>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "inventory:read").await?;
        let search = filter.search.as_ref().map(|s| format!("%{}%", s.trim()));
        let rows = sqlx::query_as::<_, InventoryItem>(
            r#"
            SELECT id, tenant_id, organization_id, sku, name, description, unit_of_measure,
                   valuation_method, quantity_on_hand, unit_cost, total_value, sale_price,
                   reorder_point, inventory_account_id, cogs_account_id, is_active,
                   created_by, created_at, updated_at
            FROM inventory_items
            WHERE tenant_id = $1 AND organization_id = $2
              AND ($3::boolean IS NULL OR is_active = $3)
              AND ($4::text IS NULL OR sku ILIKE $4 OR name ILIKE $4)
            ORDER BY sku ASC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(filter.active_only)
        .bind(search)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }

    pub async fn get_valuation(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
    ) -> Result<InventoryValuationSummary, AppError> {
        let items = Self::list_items(
            pool,
            ctx,
            org_id,
            InventoryFilter {
                search: None,
                active_only: Some(true),
            },
        )
        .await?;

        let currency_code: String = sqlx::query_scalar(
            "SELECT functional_currency FROM organizations WHERE id = $1 AND tenant_id = $2",
        )
        .bind(org_id)
        .bind(ctx.tenant_id)
        .fetch_one(pool)
        .await?;

        let total_units: Decimal = items.iter().map(|i| i.quantity_on_hand).sum();
        let total_valuation: Decimal = items.iter().map(|i| i.total_value).sum();
        let low_stock_count = items
            .iter()
            .filter(|i| i.quantity_on_hand <= i.reorder_point)
            .count();

        Ok(InventoryValuationSummary {
            organization_id: org_id,
            currency_code,
            total_skus: items.len(),
            total_units,
            total_valuation: total_valuation.round_dp(2),
            low_stock_count,
            items,
        })
    }

    pub async fn create_item(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: CreateInventoryItemRequest,
    ) -> Result<InventoryItem, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "inventory:manage").await?;
        let sku = req.sku.trim().to_string();
        let name = req.name.trim().to_string();
        if sku.is_empty() || name.is_empty() {
            return Err(AppError::Validation(
                "SKU and item name are required".into(),
            ));
        }
        let method = req
            .valuation_method
            .as_deref()
            .unwrap_or("weighted_average")
            .trim()
            .to_ascii_lowercase();
        if !matches!(method.as_str(), "weighted_average" | "fifo") {
            return Err(AppError::Validation(
                "valuation_method must be 'weighted_average' or 'fifo'".into(),
            ));
        }

        let mut tx = pool.begin().await?;
        let inv_acc = resolve_org_account_codes_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            req.inventory_account_id,
            &["1200"],
            "inventory",
        )
        .await?;
        let cogs_acc = resolve_org_account_codes_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            req.cogs_account_id,
            &["5010", "5000"],
            "cost of goods sold",
        )
        .await?;

        let item = sqlx::query_as::<_, InventoryItem>(
            r#"
            INSERT INTO inventory_items (
                tenant_id, organization_id, sku, name, description, unit_of_measure,
                valuation_method, sale_price, reorder_point, inventory_account_id,
                cogs_account_id, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
            RETURNING id, tenant_id, organization_id, sku, name, description, unit_of_measure,
                      valuation_method, quantity_on_hand, unit_cost, total_value, sale_price,
                      reorder_point, inventory_account_id, cogs_account_id, is_active,
                      created_by, created_at, updated_at
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&sku)
        .bind(&name)
        .bind(req.description.as_deref().unwrap_or(""))
        .bind(req.unit_of_measure.as_deref().unwrap_or("EA"))
        .bind(&method)
        .bind(req.sale_price.unwrap_or(Decimal::ZERO))
        .bind(req.reorder_point.unwrap_or(Decimal::ZERO))
        .bind(inv_acc)
        .bind(cogs_acc)
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "inventory.item_create",
                resource_type: "inventory_item",
                resource_id: Some(item.id),
                previous_values: None,
                new_values: Some(json!({ "sku": item.sku, "name": item.name })),
            },
        )
        .await?;

        tx.commit().await?;
        Ok(item)
    }

    pub async fn list_movements(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        item_id: Option<Uuid>,
    ) -> Result<Vec<InventoryMovement>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "inventory:read").await?;
        let rows = sqlx::query_as::<_, InventoryMovement>(
            r#"
            SELECT id, tenant_id, organization_id, item_id, movement_number, movement_type,
                   movement_date, quantity, unit_cost, total_cost, quantity_after, avg_cost_after,
                   reference, notes, offset_account_id, journal_entry_id, created_by, created_at
            FROM inventory_movements
            WHERE tenant_id = $1 AND organization_id = $2
              AND ($3::uuid IS NULL OR item_id = $3)
            ORDER BY movement_date DESC, created_at DESC
            LIMIT 100
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(item_id)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }

    pub async fn record_movement(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        item_id: Uuid,
        req: RecordStockMovementRequest,
    ) -> Result<InventoryMovement, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "inventory:adjust").await?;
        let mut tx = pool.begin().await?;
        let movement =
            Self::record_movement_internal_tx(&mut tx, ctx, org_id, item_id, req, true, None)
                .await?;
        tx.commit().await?;
        Ok(movement)
    }

    pub async fn record_movement_tx(
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        ctx: &AuthContext,
        org_id: Uuid,
        item_id: Uuid,
        req: RecordStockMovementRequest,
    ) -> Result<InventoryMovement, AppError> {
        Self::record_movement_internal_tx(tx, ctx, org_id, item_id, req, true, None).await
    }

    pub async fn record_movement_internal_tx(
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        ctx: &AuthContext,
        org_id: Uuid,
        item_id: Uuid,
        req: RecordStockMovementRequest,
        post_gl: bool,
        existing_journal_id: Option<Uuid>,
    ) -> Result<InventoryMovement, AppError> {
        let mtype = req.movement_type.trim().to_ascii_lowercase();
        let is_inbound = match mtype.as_str() {
            "purchase_receipt" | "adjustment_in" | "opening_balance" => true,
            "sale_issue" | "adjustment_out" => false,
            _ => {
                return Err(AppError::Validation(format!(
                    "Unsupported movement_type '{}'",
                    req.movement_type
                )))
            }
        };

        let item = sqlx::query_as::<_, InventoryItem>(
            r#"
            SELECT id, tenant_id, organization_id, sku, name, description, unit_of_measure,
                   valuation_method, quantity_on_hand, unit_cost, total_value, sale_price,
                   reorder_point, inventory_account_id, cogs_account_id, is_active,
                   created_by, created_at, updated_at
            FROM inventory_items
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            FOR UPDATE
            "#,
        )
        .bind(item_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(|| AppError::NotFound("Inventory item not found".into()))?;

        let (move_cost, new_qty, new_avg, new_val) = compute_weighted_avg_update(
            item.quantity_on_hand,
            item.total_value,
            item.unit_cost,
            is_inbound,
            req.quantity,
            req.unit_cost,
        )?;
        let effective_unit_cost = (move_cost / req.quantity).round_dp(4);

        let inv_acc = resolve_org_account_codes_tx(
            tx,
            ctx.tenant_id,
            org_id,
            item.inventory_account_id,
            &["1200"],
            "inventory",
        )
        .await?;

        let offset_acc = if is_inbound {
            let fallback_codes: &[&str] = if mtype == "opening_balance" {
                &["3100", "3010", "2100"]
            } else {
                &["2010", "2100", "1010"]
            };
            resolve_org_account_codes_tx(
                tx,
                ctx.tenant_id,
                org_id,
                req.offset_account_id,
                fallback_codes,
                "inventory offset",
            )
            .await?
        } else {
            resolve_org_account_codes_tx(
                tx,
                ctx.tenant_id,
                org_id,
                req.offset_account_id.or(item.cogs_account_id),
                &["5010", "5000", "6900"],
                "cost of goods sold",
            )
            .await?
        };

        let currency_code: String = sqlx::query_scalar(
            "SELECT functional_currency FROM organizations WHERE id = $1 AND tenant_id = $2",
        )
        .bind(org_id)
        .bind(ctx.tenant_id)
        .fetch_one(&mut **tx)
        .await?;

        let movement_num =
            Self::next_movement_number_tx(tx, org_id, req.movement_date.year()).await?;
        let movement_id = Uuid::new_v4();

        let journal_id = if !post_gl {
            existing_journal_id
        } else if move_cost > Decimal::ZERO {
            let (debit_acc, credit_acc) = if is_inbound {
                (inv_acc, offset_acc)
            } else {
                (offset_acc, inv_acc)
            };
            let je_amt = move_cost.round_dp(2);
            if je_amt > Decimal::ZERO {
                let je_id = JournalService::post_system_journal_tx(
                    tx,
                    ctx,
                    org_id,
                    SystemJournalParams {
                        transaction_date: req.movement_date,
                        posting_date: req.movement_date,
                        currency_code: currency_code.clone(),
                        exchange_rate: Decimal::ONE,
                        exchange_rate_date: Some(req.movement_date),
                        exchange_rate_source: "functional".into(),
                        reference_number: Some(movement_num.clone()),
                        description: format!(
                            "Inventory {} for {} ({})",
                            mtype, item.name, item.sku
                        ),
                        source_type: "inventory".into(),
                        source_id: movement_id,
                        lines: vec![
                            JournalLineInput {
                                account_id: debit_acc,
                                description: Some(format!("{} — {}", item.sku, mtype)),
                                debit_amount: je_amt,
                                credit_amount: Decimal::ZERO,
                            },
                            JournalLineInput {
                                account_id: credit_acc,
                                description: Some(format!("{} — {}", item.sku, mtype)),
                                debit_amount: Decimal::ZERO,
                                credit_amount: je_amt,
                            },
                        ],
                    },
                )
                .await?;
                Some(je_id)
            } else {
                None
            }
        } else {
            None
        };

        let movement = sqlx::query_as::<_, InventoryMovement>(
            r#"
            INSERT INTO inventory_movements (
                id, tenant_id, organization_id, item_id, movement_number, movement_type,
                movement_date, quantity, unit_cost, total_cost, quantity_after, avg_cost_after,
                reference, notes, offset_account_id, journal_entry_id, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17)
            RETURNING id, tenant_id, organization_id, item_id, movement_number, movement_type,
                      movement_date, quantity, unit_cost, total_cost, quantity_after, avg_cost_after,
                      reference, notes, offset_account_id, journal_entry_id, created_by, created_at
            "#,
        )
        .bind(movement_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(item_id)
        .bind(&movement_num)
        .bind(&mtype)
        .bind(req.movement_date)
        .bind(req.quantity)
        .bind(effective_unit_cost)
        .bind(move_cost)
        .bind(new_qty)
        .bind(new_avg)
        .bind(req.reference.as_deref())
        .bind(req.notes.as_deref().unwrap_or(""))
        .bind(offset_acc)
        .bind(journal_id)
        .bind(ctx.user_id)
        .fetch_one(&mut **tx)
        .await?;

        sqlx::query(
            r#"
            UPDATE inventory_items
            SET quantity_on_hand = $1, unit_cost = $2, total_value = $3
            WHERE id = $4
            "#,
        )
        .bind(new_qty)
        .bind(new_avg)
        .bind(new_val)
        .bind(item_id)
        .execute(&mut **tx)
        .await?;

        AuditService::record(
            &mut **tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "inventory.movement_record",
                resource_type: "inventory_movement",
                resource_id: Some(movement.id),
                previous_values: Some(json!({
                    "quantity_on_hand": item.quantity_on_hand,
                    "unit_cost": item.unit_cost
                })),
                new_values: Some(json!({
                    "movement_type": mtype,
                    "quantity_after": new_qty,
                    "avg_cost_after": new_avg,
                    "journal_entry_id": journal_id
                })),
            },
        )
        .await?;

        Ok(movement)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn perpetual_weighted_average_and_stock_check() {
        // 10 units @ $100 = $1,000
        let (c1, q1, a1, v1) = compute_weighted_avg_update(
            Decimal::ZERO,
            Decimal::ZERO,
            Decimal::ZERO,
            true,
            Decimal::new(10, 0),
            Some(Decimal::new(100, 0)),
        )
        .unwrap();
        assert_eq!(c1, Decimal::new(1000, 0));
        assert_eq!(q1, Decimal::new(10, 0));
        assert_eq!(a1, Decimal::new(100, 0));
        assert_eq!(v1, Decimal::new(1000, 0));

        // + 10 units @ $140 = $1,400 -> 20 units @ avg $120 = $2,400
        let (c2, q2, a2, v2) = compute_weighted_avg_update(
            q1,
            v1,
            a1,
            true,
            Decimal::new(10, 0),
            Some(Decimal::new(140, 0)),
        )
        .unwrap();
        assert_eq!(c2, Decimal::new(1400, 0));
        assert_eq!(q2, Decimal::new(20, 0));
        assert_eq!(a2, Decimal::new(120, 0));
        assert_eq!(v2, Decimal::new(2400, 0));

        // Issue 5 units -> COGS = 5 * $120 = $600; 15 remaining = $1,800
        let (c3, q3, a3, v3) =
            compute_weighted_avg_update(q2, v2, a2, false, Decimal::new(5, 0), None).unwrap();
        assert_eq!(c3, Decimal::new(600, 0));
        assert_eq!(q3, Decimal::new(15, 0));
        assert_eq!(a3, Decimal::new(120, 0));
        assert_eq!(v3, Decimal::new(1800, 0));

        // Reject negative stock
        assert!(compute_weighted_avg_update(q3, v3, a3, false, Decimal::new(20, 0), None).is_err());
    }
}
