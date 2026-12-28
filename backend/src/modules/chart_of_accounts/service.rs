use std::collections::HashMap;

use rust_decimal::Decimal;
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
    audit::{model::AuditEvent, service::AuditService},
    chart_of_accounts::model::{
        Account, AccountBalance, AccountFilter, AccountHierarchyNode, CreateAccountRequest,
        UpdateAccountRequest,
    },
    rbac::service::RbacService,
};

pub struct ChartOfAccountsService;

/// Derives the canonical normal balance (`debit` or `credit`) for an account category.
pub fn normal_balance_for_type(account_type: &str) -> Result<&'static str, AppError> {
    match account_type {
        "assets" | "expenses" | "cost_of_goods_sold" | "other_expenses" => Ok("debit"),
        "liabilities" | "equity" | "revenue" | "other_income" => Ok("credit"),
        _ => Err(AppError::Validation(format!(
            "Invalid account_type '{}'",
            account_type
        ))),
    }
}

/// Computes signed net balance respecting the account's normal balance side.
pub fn compute_net_balance(
    normal_balance: &str,
    opening: Decimal,
    debits: Decimal,
    credits: Decimal,
) -> Decimal {
    if normal_balance == "debit" {
        opening + debits - credits
    } else {
        opening + credits - debits
    }
}

impl ChartOfAccountsService {
    pub async fn list(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        filter: AccountFilter,
        pagination: PaginationParams,
    ) -> Result<PaginatedResponse<Account>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "account:read").await?;
        let (page, per_page, offset) = pagination.normalized();
        let search_pattern = filter.search.as_ref().map(|s| format!("%{}%", s.trim()));

        let total: (i64,) = sqlx::query_as(
            r#"
            SELECT COUNT(*)
            FROM chart_of_accounts
            WHERE tenant_id = $1 AND organization_id = $2
              AND ($3::text IS NULL OR account_type = $3)
              AND ($4::boolean IS NULL OR is_active = $4)
              AND ($5::text IS NULL OR code ILIKE $5 OR name ILIKE $5)
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&filter.account_type)
        .bind(filter.is_active)
        .bind(&search_pattern)
        .fetch_one(pool)
        .await?;

        let items = sqlx::query_as::<_, Account>(
            r#"
            SELECT id, tenant_id, organization_id, parent_id, code, name, account_type,
                   normal_balance, currency_code, tax_classification, reporting_classification,
                   description, opening_balance, is_active, is_system, archived_at, created_at, updated_at
            FROM chart_of_accounts
            WHERE tenant_id = $1 AND organization_id = $2
              AND ($3::text IS NULL OR account_type = $3)
              AND ($4::boolean IS NULL OR is_active = $4)
              AND ($5::text IS NULL OR code ILIKE $5 OR name ILIKE $5)
            ORDER BY code ASC
            LIMIT $6 OFFSET $7
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&filter.account_type)
        .bind(filter.is_active)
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
        account_id: Uuid,
    ) -> Result<Account, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "account:read").await?;
        Self::fetch_account(pool, ctx.tenant_id, org_id, account_id).await
    }

    pub async fn get_hierarchy(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
    ) -> Result<Vec<AccountHierarchyNode>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "account:read").await?;

        let accounts = sqlx::query_as::<_, Account>(
            r#"
            SELECT id, tenant_id, organization_id, parent_id, code, name, account_type,
                   normal_balance, currency_code, tax_classification, reporting_classification,
                   description, opening_balance, is_active, is_system, archived_at, created_at, updated_at
            FROM chart_of_accounts
            WHERE tenant_id = $1 AND organization_id = $2 AND is_active = TRUE
            ORDER BY code ASC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;

        let mut children_map: HashMap<Option<Uuid>, Vec<Account>> = HashMap::new();
        for acc in accounts {
            children_map.entry(acc.parent_id).or_default().push(acc);
        }

        fn build_tree(
            parent_id: Option<Uuid>,
            map: &mut HashMap<Option<Uuid>, Vec<Account>>,
        ) -> Vec<AccountHierarchyNode> {
            let nodes = map.remove(&parent_id).unwrap_or_default();
            nodes
                .into_iter()
                .map(|acc| {
                    let id = acc.id;
                    let children = build_tree(Some(id), map);
                    AccountHierarchyNode {
                        account: acc,
                        children,
                    }
                })
                .collect()
        }

        Ok(build_tree(None, &mut children_map))
    }

    pub async fn get_balance(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        account_id: Uuid,
    ) -> Result<AccountBalance, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "account:read").await?;
        let acc = Self::fetch_account(pool, ctx.tenant_id, org_id, account_id).await?;

        let totals: (Decimal, Decimal) = sqlx::query_as(
            r#"
            SELECT COALESCE(SUM(jl.functional_debit), 0),
                   COALESCE(SUM(jl.functional_credit), 0)
            FROM journal_lines jl
            JOIN journal_entries je ON je.id = jl.journal_entry_id
            WHERE jl.tenant_id = $1
              AND jl.organization_id = $2
              AND jl.account_id = $3
              AND je.status IN ('posted', 'reversed')
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(account_id)
        .fetch_one(pool)
        .await?;

        let net_balance =
            compute_net_balance(&acc.normal_balance, acc.opening_balance, totals.0, totals.1);

        Ok(AccountBalance {
            account_id: acc.id,
            code: acc.code,
            name: acc.name,
            account_type: acc.account_type,
            normal_balance: acc.normal_balance,
            opening_balance: acc.opening_balance,
            debit_total: totals.0,
            credit_total: totals.1,
            net_balance,
        })
    }

    pub async fn create(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: CreateAccountRequest,
    ) -> Result<Account, AppError> {
        req.validate()?;
        RbacService::require_permission(pool, ctx, Some(org_id), "account:create").await?;

        let account_type = req.account_type.trim().to_lowercase();
        let normal_balance = normal_balance_for_type(&account_type)?;
        let code = req.code.trim().to_uppercase();
        let currency_code = req.currency_code.map(|c| c.to_uppercase());

        let mut tx = pool.begin().await?;

        // Verify organization ownership
        let org_exists: Option<Uuid> =
            sqlx::query_scalar("SELECT id FROM organizations WHERE id = $1 AND tenant_id = $2")
                .bind(org_id)
                .bind(ctx.tenant_id)
                .fetch_optional(&mut *tx)
                .await?;
        if org_exists.is_none() {
            return Err(AppError::NotFound("Organization not found".to_string()));
        }

        if let Some(pid) = req.parent_id {
            let parent_exists: Option<Uuid> = sqlx::query_scalar(
                "SELECT id FROM chart_of_accounts WHERE id = $1 AND tenant_id = $2 AND organization_id = $3",
            )
            .bind(pid)
            .bind(ctx.tenant_id)
            .bind(org_id)
            .fetch_optional(&mut *tx)
            .await?;
            if parent_exists.is_none() {
                return Err(AppError::Validation(
                    "Parent account does not exist in this organization".to_string(),
                ));
            }
        }

        let dup: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM chart_of_accounts WHERE organization_id = $1 AND code = $2",
        )
        .bind(org_id)
        .bind(&code)
        .fetch_optional(&mut *tx)
        .await?;
        if dup.is_some() {
            return Err(AppError::Conflict(format!(
                "Account code '{}' already exists in this organization",
                code
            )));
        }

        let account = sqlx::query_as::<_, Account>(
            r#"
            INSERT INTO chart_of_accounts (
                tenant_id, organization_id, parent_id, code, name, account_type, normal_balance,
                currency_code, tax_classification, reporting_classification, description, opening_balance
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
            RETURNING id, tenant_id, organization_id, parent_id, code, name, account_type,
                      normal_balance, currency_code, tax_classification, reporting_classification,
                      description, opening_balance, is_active, is_system, archived_at, created_at, updated_at
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(req.parent_id)
        .bind(&code)
        .bind(req.name.trim())
        .bind(&account_type)
        .bind(normal_balance)
        .bind(&currency_code)
        .bind(req.tax_classification.as_deref())
        .bind(req.reporting_classification.as_deref())
        .bind(req.description.as_deref().unwrap_or(""))
        .bind(req.opening_balance.unwrap_or(Decimal::ZERO))
        .fetch_one(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "account.created",
                resource_type: "chart_of_account",
                resource_id: Some(account.id),
                previous_values: None,
                new_values: Some(json!({
                    "code": account.code,
                    "name": account.name,
                    "account_type": account.account_type,
                    "normal_balance": account.normal_balance
                })),
            },
        )
        .await?;

        tx.commit().await?;
        Ok(account)
    }

    pub async fn update(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        account_id: Uuid,
        req: UpdateAccountRequest,
    ) -> Result<Account, AppError> {
        req.validate()?;
        RbacService::require_permission(pool, ctx, Some(org_id), "account:update").await?;

        let mut tx = pool.begin().await?;
        let prev = sqlx::query_as::<_, Account>(
            r#"
            SELECT id, tenant_id, organization_id, parent_id, code, name, account_type,
                   normal_balance, currency_code, tax_classification, reporting_classification,
                   description, opening_balance, is_active, is_system, archived_at, created_at, updated_at
            FROM chart_of_accounts
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            FOR UPDATE
            "#,
        )
        .bind(account_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::NotFound("Account not found".to_string()))?;

        if let Some(pid) = req.parent_id {
            if pid == account_id {
                return Err(AppError::Validation(
                    "An account cannot be its own parent".to_string(),
                ));
            }
        }

        let updated = sqlx::query_as::<_, Account>(
            r#"
            UPDATE chart_of_accounts
            SET parent_id = $4,
                name = $5,
                tax_classification = $6,
                reporting_classification = $7,
                description = $8,
                is_active = $9
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            RETURNING id, tenant_id, organization_id, parent_id, code, name, account_type,
                      normal_balance, currency_code, tax_classification, reporting_classification,
                      description, opening_balance, is_active, is_system, archived_at, created_at, updated_at
            "#,
        )
        .bind(account_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(req.parent_id.or(prev.parent_id))
        .bind(req.name.as_deref().map(str::trim).unwrap_or(&prev.name))
        .bind(req.tax_classification.or(prev.tax_classification.clone()))
        .bind(req.reporting_classification.or(prev.reporting_classification.clone()))
        .bind(req.description.unwrap_or_else(|| prev.description.clone()))
        .bind(req.is_active.unwrap_or(prev.is_active))
        .fetch_one(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "account.updated",
                resource_type: "chart_of_account",
                resource_id: Some(account_id),
                previous_values: Some(json!({ "name": prev.name, "is_active": prev.is_active })),
                new_values: Some(json!({ "name": updated.name, "is_active": updated.is_active })),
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
        account_id: Uuid,
    ) -> Result<Account, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "account:archive").await?;

        let mut tx = pool.begin().await?;
        let prev = Self::fetch_account_tx(&mut tx, ctx.tenant_id, org_id, account_id).await?;

        let used_count: (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM journal_lines WHERE account_id = $1 AND organization_id = $2",
        )
        .bind(account_id)
        .bind(org_id)
        .fetch_one(&mut *tx)
        .await?;

        if used_count.0 > 0 {
            return Err(AppError::Conflict(
                "Cannot archive an account that has journal transactions; deactivate it instead"
                    .to_string(),
            ));
        }

        let archived = sqlx::query_as::<_, Account>(
            r#"
            UPDATE chart_of_accounts
            SET is_active = FALSE, archived_at = NOW()
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            RETURNING id, tenant_id, organization_id, parent_id, code, name, account_type,
                      normal_balance, currency_code, tax_classification, reporting_classification,
                      description, opening_balance, is_active, is_system, archived_at, created_at, updated_at
            "#,
        )
        .bind(account_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_one(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "account.archived",
                resource_type: "chart_of_account",
                resource_id: Some(account_id),
                previous_values: Some(json!({ "is_active": prev.is_active })),
                new_values: Some(json!({ "is_active": false })),
            },
        )
        .await?;

        tx.commit().await?;
        Ok(archived)
    }

    /// Applies a default IFRS or US GAAP Chart of Accounts template idempotently.
    pub async fn apply_template(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        template: &str,
    ) -> Result<Vec<Account>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "account:create").await?;
        let mut tx = pool.begin().await?;
        let created = Self::apply_template_tx(&mut tx, ctx, org_id, template).await?;
        tx.commit().await?;
        Ok(created)
    }

    /// Applies a default IFRS or US GAAP Chart of Accounts template inside an existing transaction.
    pub(crate) async fn apply_template_tx(
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        ctx: &AuthContext,
        org_id: Uuid,
        template: &str,
    ) -> Result<Vec<Account>, AppError> {
        if !matches!(template, "ifrs_standard" | "us_gaap_standard") {
            return Err(AppError::Validation(
                "template must be 'ifrs_standard' or 'us_gaap_standard'".to_string(),
            ));
        }

        struct TemplateRow {
            code: &'static str,
            parent_code: Option<&'static str>,
            name: &'static str,
            account_type: &'static str,
            reporting_class: &'static str,
        }

        let rows: Vec<TemplateRow> = vec![
            TemplateRow {
                code: "1000",
                parent_code: None,
                name: "Assets",
                account_type: "assets",
                reporting_class: "assets",
            },
            TemplateRow {
                code: "1010",
                parent_code: Some("1000"),
                name: "Cash and Cash Equivalents",
                account_type: "assets",
                reporting_class: "current_assets",
            },
            TemplateRow {
                code: "1100",
                parent_code: Some("1000"),
                name: "Accounts Receivable",
                account_type: "assets",
                reporting_class: "current_assets",
            },
            TemplateRow {
                code: "1200",
                parent_code: Some("1000"),
                name: "Inventory",
                account_type: "assets",
                reporting_class: "current_assets",
            },
            TemplateRow {
                code: "1300",
                parent_code: Some("1000"),
                name: "Prepaid Expenses",
                account_type: "assets",
                reporting_class: "current_assets",
            },
            TemplateRow {
                code: "1500",
                parent_code: Some("1000"),
                name: "Property, Plant & Equipment",
                account_type: "assets",
                reporting_class: "non_current_assets",
            },
            TemplateRow {
                code: "1590",
                parent_code: Some("1000"),
                name: "Accumulated Depreciation",
                account_type: "assets",
                reporting_class: "non_current_assets",
            },
            TemplateRow {
                code: "2000",
                parent_code: None,
                name: "Liabilities",
                account_type: "liabilities",
                reporting_class: "liabilities",
            },
            TemplateRow {
                code: "2010",
                parent_code: Some("2000"),
                name: "Accounts Payable",
                account_type: "liabilities",
                reporting_class: "current_liabilities",
            },
            TemplateRow {
                code: "2100",
                parent_code: Some("2000"),
                name: "Accrued Expenses",
                account_type: "liabilities",
                reporting_class: "current_liabilities",
            },
            TemplateRow {
                code: "2200",
                parent_code: Some("2000"),
                name: if template == "ifrs_standard" {
                    "VAT / Output Tax Payable"
                } else {
                    "Sales Tax Payable"
                },
                account_type: "liabilities",
                reporting_class: "current_liabilities",
            },
            TemplateRow {
                code: "2500",
                parent_code: Some("2000"),
                name: "Long-Term Debt",
                account_type: "liabilities",
                reporting_class: "non_current_liabilities",
            },
            TemplateRow {
                code: "3000",
                parent_code: None,
                name: "Equity",
                account_type: "equity",
                reporting_class: "equity",
            },
            TemplateRow {
                code: "3010",
                parent_code: Some("3000"),
                name: if template == "ifrs_standard" {
                    "Share Capital"
                } else {
                    "Common Stock"
                },
                account_type: "equity",
                reporting_class: "equity",
            },
            TemplateRow {
                code: "3100",
                parent_code: Some("3000"),
                name: "Retained Earnings",
                account_type: "equity",
                reporting_class: "equity",
            },
            TemplateRow {
                code: "4000",
                parent_code: None,
                name: "Revenue",
                account_type: "revenue",
                reporting_class: "revenue",
            },
            TemplateRow {
                code: "4010",
                parent_code: Some("4000"),
                name: "Product Sales Revenue",
                account_type: "revenue",
                reporting_class: "operating_revenue",
            },
            TemplateRow {
                code: "4020",
                parent_code: Some("4000"),
                name: "Consulting & Service Revenue",
                account_type: "revenue",
                reporting_class: "operating_revenue",
            },
            TemplateRow {
                code: "4900",
                parent_code: None,
                name: "Other Income",
                account_type: "other_income",
                reporting_class: "other_income",
            },
            TemplateRow {
                code: "5000",
                parent_code: None,
                name: "Cost of Goods Sold",
                account_type: "cost_of_goods_sold",
                reporting_class: "cogs",
            },
            TemplateRow {
                code: "5010",
                parent_code: Some("5000"),
                name: "Direct Materials & Fulfillment",
                account_type: "cost_of_goods_sold",
                reporting_class: "cogs",
            },
            TemplateRow {
                code: "6000",
                parent_code: None,
                name: "Operating Expenses",
                account_type: "expenses",
                reporting_class: "operating_expenses",
            },
            TemplateRow {
                code: "6010",
                parent_code: Some("6000"),
                name: "Payroll & Salaries Expense",
                account_type: "expenses",
                reporting_class: "operating_expenses",
            },
            TemplateRow {
                code: "6020",
                parent_code: Some("6000"),
                name: "Rent & Office Utilities",
                account_type: "expenses",
                reporting_class: "operating_expenses",
            },
            TemplateRow {
                code: "6030",
                parent_code: Some("6000"),
                name: "Cloud & Software Subscriptions",
                account_type: "expenses",
                reporting_class: "operating_expenses",
            },
            TemplateRow {
                code: "6040",
                parent_code: Some("6000"),
                name: "Professional & Legal Fees",
                account_type: "expenses",
                reporting_class: "operating_expenses",
            },
            TemplateRow {
                code: "6900",
                parent_code: None,
                name: "Finance & Bank Charges",
                account_type: "other_expenses",
                reporting_class: "finance_costs",
            },
        ];

        let mut code_to_id: HashMap<String, Uuid> = HashMap::new();
        let mut accounts = Vec::new();
        let mut newly_created: usize = 0;

        for row in rows {
            let existing = sqlx::query_as::<_, Account>(
                r#"
                SELECT id, tenant_id, organization_id, parent_id, code, name, account_type,
                       normal_balance, currency_code, tax_classification, reporting_classification,
                       description, opening_balance, is_active, is_system, archived_at, created_at, updated_at
                FROM chart_of_accounts
                WHERE organization_id = $1 AND code = $2
                "#,
            )
            .bind(org_id)
            .bind(row.code)
            .fetch_optional(&mut **tx)
            .await?;

            if let Some(acc) = existing {
                code_to_id.insert(row.code.to_string(), acc.id);
                accounts.push(acc);
                continue;
            }

            let parent_id = row.parent_code.and_then(|pc| code_to_id.get(pc).copied());
            let normal_balance = normal_balance_for_type(row.account_type)?;

            let acc = sqlx::query_as::<_, Account>(
                r#"
                INSERT INTO chart_of_accounts (
                    tenant_id, organization_id, parent_id, code, name, account_type,
                    normal_balance, reporting_classification, is_system
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, TRUE)
                RETURNING id, tenant_id, organization_id, parent_id, code, name, account_type,
                          normal_balance, currency_code, tax_classification, reporting_classification,
                          description, opening_balance, is_active, is_system, archived_at, created_at, updated_at
                "#,
            )
            .bind(ctx.tenant_id)
            .bind(org_id)
            .bind(parent_id)
            .bind(row.code)
            .bind(row.name)
            .bind(row.account_type)
            .bind(normal_balance)
            .bind(row.reporting_class)
            .fetch_one(&mut **tx)
            .await?;

            code_to_id.insert(row.code.to_string(), acc.id);
            newly_created += 1;
            accounts.push(acc);
        }

        AuditService::record(
            &mut **tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "account_template.applied",
                resource_type: "chart_of_account",
                resource_id: Some(org_id),
                previous_values: None,
                new_values: Some(json!({ "template": template, "created_count": newly_created })),
            },
        )
        .await?;

        Ok(accounts)
    }

    async fn fetch_account(
        pool: &PgPool,
        tenant_id: Uuid,
        org_id: Uuid,
        account_id: Uuid,
    ) -> Result<Account, AppError> {
        sqlx::query_as::<_, Account>(
            r#"
            SELECT id, tenant_id, organization_id, parent_id, code, name, account_type,
                   normal_balance, currency_code, tax_classification, reporting_classification,
                   description, opening_balance, is_active, is_system, archived_at, created_at, updated_at
            FROM chart_of_accounts
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            "#,
        )
        .bind(account_id)
        .bind(tenant_id)
        .bind(org_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Account not found".to_string()))
    }

    async fn fetch_account_tx(
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        tenant_id: Uuid,
        org_id: Uuid,
        account_id: Uuid,
    ) -> Result<Account, AppError> {
        sqlx::query_as::<_, Account>(
            r#"
            SELECT id, tenant_id, organization_id, parent_id, code, name, account_type,
                   normal_balance, currency_code, tax_classification, reporting_classification,
                   description, opening_balance, is_active, is_system, archived_at, created_at, updated_at
            FROM chart_of_accounts
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            "#,
        )
        .bind(account_id)
        .bind(tenant_id)
        .bind(org_id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(|| AppError::NotFound("Account not found".to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_balance_and_net_balance_follow_double_entry_rules() {
        assert_eq!(normal_balance_for_type("assets").unwrap(), "debit");
        assert_eq!(normal_balance_for_type("expenses").unwrap(), "debit");
        assert_eq!(
            normal_balance_for_type("cost_of_goods_sold").unwrap(),
            "debit"
        );
        assert_eq!(normal_balance_for_type("liabilities").unwrap(), "credit");
        assert_eq!(normal_balance_for_type("equity").unwrap(), "credit");
        assert_eq!(normal_balance_for_type("revenue").unwrap(), "credit");

        let asset_net = compute_net_balance(
            "debit",
            Decimal::new(10000, 2),
            Decimal::new(25050, 2),
            Decimal::new(5000, 2),
        );
        assert_eq!(asset_net, Decimal::new(30050, 2));

        let rev_net = compute_net_balance(
            "credit",
            Decimal::ZERO,
            Decimal::new(1000, 2),
            Decimal::new(15000, 2),
        );
        assert_eq!(rev_net, Decimal::new(14000, 2));
    }
}
