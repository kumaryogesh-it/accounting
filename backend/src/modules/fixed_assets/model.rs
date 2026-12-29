use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct FixedAsset {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub asset_code: String,
    pub name: String,
    pub category: String,
    pub purchase_date: NaiveDate,
    pub in_service_date: NaiveDate,
    pub purchase_cost: Decimal,
    pub salvage_value: Decimal,
    pub useful_life_months: i32,
    pub depreciation_method: String,
    pub accumulated_depreciation: Decimal,
    pub net_book_value: Decimal,
    pub asset_account_id: Uuid,
    pub depreciation_expense_account_id: Uuid,
    pub accumulated_depreciation_account_id: Uuid,
    pub status: String,
    pub disposal_date: Option<NaiveDate>,
    pub disposal_proceeds: Option<Decimal>,
    pub disposal_journal_entry_id: Option<Uuid>,
    pub last_depreciation_date: Option<NaiveDate>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
pub struct AssetDepreciationEntry {
    pub id: Uuid,
    pub asset_id: Uuid,
    pub depreciation_date: NaiveDate,
    pub amount: Decimal,
    pub accumulated_after: Decimal,
    pub book_value_after: Decimal,
    pub journal_entry_id: Uuid,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct FixedAssetDetail {
    pub asset: FixedAsset,
    pub depreciation_entries: Vec<AssetDepreciationEntry>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct RegisterFixedAssetRequest {
    pub asset_code: String,
    pub name: String,
    pub category: Option<String>,
    pub purchase_date: NaiveDate,
    pub in_service_date: Option<NaiveDate>,
    pub purchase_cost: Decimal,
    pub salvage_value: Option<Decimal>,
    pub useful_life_months: i32,
    pub depreciation_method: Option<String>,
    pub asset_account_id: Option<Uuid>,
    pub depreciation_expense_account_id: Option<Uuid>,
    pub accumulated_depreciation_account_id: Option<Uuid>,
    /// Optional funding/offset account (e.g. Cash 1010 or AP 2010) to post acquisition journal.
    pub acquisition_offset_account_id: Option<Uuid>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct RunDepreciationRequest {
    pub depreciation_date: NaiveDate,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct RunDepreciationResult {
    pub depreciation_date: NaiveDate,
    pub processed_count: usize,
    pub total_depreciation: Decimal,
    pub journal_entry_ids: Vec<Uuid>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct DisposeAssetRequest {
    pub disposal_date: NaiveDate,
    pub proceeds: Decimal,
    pub proceeds_account_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct FixedAssetsSummary {
    pub total_assets_count: i64,
    pub active_assets_count: i64,
    #[schema(value_type = String)]
    pub total_purchase_cost: Decimal,
    #[schema(value_type = String)]
    pub total_accumulated_depreciation: Decimal,
    #[schema(value_type = String)]
    pub total_net_book_value: Decimal,
}
