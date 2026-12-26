use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use uuid::Uuid;

use crate::common::error::AppError;
use crate::middleware::auth::{AppState, AuthenticatedUser};
use crate::modules::accounting_periods::{
    model::{AccountingPeriod, CreatePeriodRequest, GenerateFiscalYearRequest, PeriodFilter},
    service::AccountingPeriodService,
};

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/periods",
    tag = "Accounting Periods",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), PeriodFilter),
    responses((status = 200, description = "Accounting periods", body = [AccountingPeriod]))
)]
pub async fn list(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Query(filter): Query<PeriodFilter>,
) -> Result<Json<Vec<AccountingPeriod>>, AppError> {
    let res = AccountingPeriodService::list(&state.pool, &ctx, org_id, filter).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/periods",
    tag = "Accounting Periods",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path)),
    request_body = CreatePeriodRequest,
    responses((status = 201, description = "Accounting period created", body = AccountingPeriod))
)]
pub async fn create(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<CreatePeriodRequest>,
) -> Result<(StatusCode, Json<AccountingPeriod>), AppError> {
    let res = AccountingPeriodService::create(&state.pool, &ctx, org_id, req).await?;
    Ok((StatusCode::CREATED, Json(res)))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/periods/generate-fiscal-year",
    tag = "Accounting Periods",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path)),
    request_body = GenerateFiscalYearRequest,
    responses((status = 201, description = "Monthly fiscal year periods generated", body = [AccountingPeriod]))
)]
pub async fn generate_fiscal_year(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<GenerateFiscalYearRequest>,
) -> Result<(StatusCode, Json<Vec<AccountingPeriod>>), AppError> {
    let res = AccountingPeriodService::generate_fiscal_year(&state.pool, &ctx, org_id, req).await?;
    Ok((StatusCode::CREATED, Json(res)))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/periods/{period_id}/lock",
    tag = "Accounting Periods",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("period_id" = Uuid, Path)),
    responses((status = 200, description = "Period locked", body = AccountingPeriod))
)]
pub async fn lock(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, period_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<AccountingPeriod>, AppError> {
    let res = AccountingPeriodService::lock(&state.pool, &ctx, org_id, period_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/periods/{period_id}/close",
    tag = "Accounting Periods",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("period_id" = Uuid, Path)),
    responses((status = 200, description = "Period closed", body = AccountingPeriod))
)]
pub async fn close(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, period_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<AccountingPeriod>, AppError> {
    let res = AccountingPeriodService::close(&state.pool, &ctx, org_id, period_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/periods/{period_id}/reopen",
    tag = "Accounting Periods",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("period_id" = Uuid, Path)),
    responses((status = 200, description = "Period reopened", body = AccountingPeriod))
)]
pub async fn reopen(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, period_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<AccountingPeriod>, AppError> {
    let res = AccountingPeriodService::reopen(&state.pool, &ctx, org_id, period_id).await?;
    Ok(Json(res))
}
