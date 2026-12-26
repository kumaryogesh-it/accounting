use axum::{
    extract::{Path, Query, State},
    Json,
};
use uuid::Uuid;

use crate::common::{
    error::AppError,
    pagination::{PaginatedResponse, PaginationParams},
};
use crate::middleware::auth::{AppState, AuthenticatedUser};
use crate::modules::general_ledger::{
    model::{
        AccountingSummary, GeneralLedgerEntry, LedgerFilter, TrialBalanceQuery, TrialBalanceReport,
    },
    service::GeneralLedgerService,
};

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/ledger",
    tag = "General Ledger",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), LedgerFilter, PaginationParams),
    responses((status = 200, description = "General ledger transactions", body = PaginatedResponse<GeneralLedgerEntry>))
)]
pub async fn list_entries(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Query(filter): Query<LedgerFilter>,
    Query(pagination): Query<PaginationParams>,
) -> Result<Json<PaginatedResponse<GeneralLedgerEntry>>, AppError> {
    let res =
        GeneralLedgerService::list_entries(&state.pool, &ctx, org_id, filter, pagination).await?;
    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/ledger/trial-balance",
    tag = "General Ledger",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), TrialBalanceQuery),
    responses((status = 200, description = "Trial balance report", body = TrialBalanceReport))
)]
pub async fn trial_balance(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Query(query): Query<TrialBalanceQuery>,
) -> Result<Json<TrialBalanceReport>, AppError> {
    let res =
        GeneralLedgerService::trial_balance(&state.pool, &ctx, org_id, query.as_of_date).await?;
    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/ledger/summary",
    tag = "General Ledger",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path)),
    responses((status = 200, description = "Accounting summary metrics", body = AccountingSummary))
)]
pub async fn summary(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
) -> Result<Json<AccountingSummary>, AppError> {
    let res = GeneralLedgerService::summary(&state.pool, &ctx, org_id).await?;
    Ok(Json(res))
}
