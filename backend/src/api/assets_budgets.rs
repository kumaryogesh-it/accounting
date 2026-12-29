use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use serde::Deserialize;
use utoipa::IntoParams;
use uuid::Uuid;

use crate::common::error::AppError;
use crate::middleware::auth::{AppState, AuthenticatedUser};
use crate::modules::{
    budgets::{
        model::{Budget, BudgetDetail, BudgetVsActualReport, CreateBudgetRequest},
        service::BudgetsService,
    },
    fixed_assets::{
        model::{
            DisposeAssetRequest, FixedAsset, FixedAssetDetail, FixedAssetsSummary,
            RegisterFixedAssetRequest, RunDepreciationRequest, RunDepreciationResult,
        },
        service::FixedAssetsService,
    },
};

#[derive(Debug, Default, Deserialize, IntoParams)]
pub struct BudgetVsActualQuery {
    pub through_month: Option<i32>,
}

// =============================================================================
// Fixed Assets
// =============================================================================

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/fixed-assets",
    tag = "Fixed Assets",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path)),
    responses((status = 200, description = "Fixed assets register", body = Vec<FixedAsset>))
)]
pub async fn list_assets(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Vec<FixedAsset>>, AppError> {
    let res = FixedAssetsService::list_assets(&state.pool, &ctx, org_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/fixed-assets",
    tag = "Fixed Assets",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path)),
    request_body = RegisterFixedAssetRequest,
    responses((status = 201, description = "Fixed asset registered", body = FixedAssetDetail))
)]
pub async fn register_asset(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<RegisterFixedAssetRequest>,
) -> Result<(StatusCode, Json<FixedAssetDetail>), AppError> {
    let res = FixedAssetsService::register_asset(&state.pool, &ctx, org_id, req).await?;
    Ok((StatusCode::CREATED, Json(res)))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/fixed-assets/{asset_id}",
    tag = "Fixed Assets",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("asset_id" = Uuid, Path)),
    responses((status = 200, description = "Fixed asset detail & depreciation history", body = FixedAssetDetail))
)]
pub async fn get_asset(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, asset_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<FixedAssetDetail>, AppError> {
    let res = FixedAssetsService::get_asset(&state.pool, &ctx, org_id, asset_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/fixed-assets/depreciate",
    tag = "Fixed Assets",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path)),
    request_body = RunDepreciationRequest,
    responses((status = 200, description = "Monthly depreciation batch posted", body = RunDepreciationResult))
)]
pub async fn run_depreciation(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<RunDepreciationRequest>,
) -> Result<Json<RunDepreciationResult>, AppError> {
    let res = FixedAssetsService::run_depreciation(&state.pool, &ctx, org_id, req).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/fixed-assets/{asset_id}/dispose",
    tag = "Fixed Assets",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("asset_id" = Uuid, Path)),
    request_body = DisposeAssetRequest,
    responses((status = 200, description = "Fixed asset disposed & gain/loss posted", body = FixedAssetDetail))
)]
pub async fn dispose_asset(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, asset_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<DisposeAssetRequest>,
) -> Result<Json<FixedAssetDetail>, AppError> {
    let res = FixedAssetsService::dispose_asset(&state.pool, &ctx, org_id, asset_id, req).await?;
    Ok(Json(res))
}

// =============================================================================
// Budgets & Budget vs Actual
// =============================================================================

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/budgets",
    tag = "Budgets",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path)),
    responses((status = 200, description = "Organization budgets", body = Vec<Budget>))
)]
pub async fn list_budgets(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Vec<Budget>>, AppError> {
    let res = BudgetsService::list_budgets(&state.pool, &ctx, org_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/budgets",
    tag = "Budgets",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path)),
    request_body = CreateBudgetRequest,
    responses((status = 201, description = "Budget created", body = BudgetDetail))
)]
pub async fn create_budget(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<CreateBudgetRequest>,
) -> Result<(StatusCode, Json<BudgetDetail>), AppError> {
    let res = BudgetsService::create_budget(&state.pool, &ctx, org_id, req).await?;
    Ok((StatusCode::CREATED, Json(res)))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/budgets/{budget_id}",
    tag = "Budgets",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("budget_id" = Uuid, Path)),
    responses((status = 200, description = "Budget detail", body = BudgetDetail))
)]
pub async fn get_budget(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, budget_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<BudgetDetail>, AppError> {
    let res = BudgetsService::get_budget(&state.pool, &ctx, org_id, budget_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/budgets/{budget_id}/vs-actual",
    tag = "Budgets",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("budget_id" = Uuid, Path), BudgetVsActualQuery),
    responses((status = 200, description = "Budget vs Actual Variance Report", body = BudgetVsActualReport))
)]
pub async fn budget_vs_actual(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, budget_id)): Path<(Uuid, Uuid)>,
    Query(query): Query<BudgetVsActualQuery>,
) -> Result<Json<BudgetVsActualReport>, AppError> {
    let res =
        BudgetsService::budget_vs_actual(&state.pool, &ctx, org_id, budget_id, query.through_month)
            .await?;
    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/fixed-assets/summary",
    tag = "Fixed Assets",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path)),
    responses((status = 200, description = "Fixed assets KPI summary", body = FixedAssetsSummary))
)]
pub async fn get_assets_summary(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
) -> Result<Json<FixedAssetsSummary>, AppError> {
    let res = FixedAssetsService::get_summary(&state.pool, &ctx, org_id).await?;
    Ok(Json(res))
}
