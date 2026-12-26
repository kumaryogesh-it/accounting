use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct Budget {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub name: String,
    pub fiscal_year: i32,
    pub currency_code: String,
    pub status: String,
    pub notes: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct BudgetLine {
    pub id: Uuid,
    pub budget_id: Uuid,
    pub account_id: Uuid,
    pub account_code: String,
    pub account_name: String,
    pub account_type: String,
    pub month_index: i32,
    pub budget_amount: Decimal,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct BudgetDetail {
    pub budget: Budget,
    pub lines: Vec<BudgetLine>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct BudgetLineInput {
    pub account_id: Uuid,
    pub month_index: i32,
    pub budget_amount: Decimal,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CreateBudgetRequest {
    pub name: String,
    pub fiscal_year: i32,
    pub notes: Option<String>,
    pub lines: Vec<BudgetLineInput>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct BudgetVarianceRow {
    pub account_id: Uuid,
    pub account_code: String,
    pub account_name: String,
    pub account_type: String,
    pub budget_amount: Decimal,
    pub actual_amount: Decimal,
    pub variance_amount: Decimal,
    pub variance_percent: Option<Decimal>,
    pub favorable: bool,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct BudgetVsActualReport {
    pub budget_id: Uuid,
    pub budget_name: String,
    pub fiscal_year: i32,
    pub through_month: i32,
    pub currency_code: String,
    pub total_budget_revenue: Decimal,
    pub total_actual_revenue: Decimal,
    pub total_budget_expense: Decimal,
    pub total_actual_expense: Decimal,
    pub rows: Vec<BudgetVarianceRow>,
}
