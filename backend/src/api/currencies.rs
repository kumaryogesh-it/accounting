use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use uuid::Uuid;

use crate::common::error::AppError;
use crate::middleware::auth::{AppState, AuthenticatedUser};
use crate::modules::currencies::{
    model::{
        ConvertCurrencyRequest, ConvertCurrencyResponse, CurrencyRevaluation, ExchangeRate,
        ExchangeRateFilter, RateLookupQuery, ResolvedExchangeRate, RevalueCurrencyRequest,
        SetExchangeRateRequest,
    },
    service::CurrencyService,
};

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/currencies/exchange-rates",
    tag = "Currencies",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ExchangeRateFilter),
    responses((status = 200, description = "Historical exchange rates", body = [ExchangeRate]))
)]
pub async fn list_rates(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Query(filter): Query<ExchangeRateFilter>,
) -> Result<Json<Vec<ExchangeRate>>, AppError> {
    let res = CurrencyService::list_exchange_rates(&state.pool, &ctx, org_id, filter).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/currencies/exchange-rates",
    tag = "Currencies",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path)),
    request_body = SetExchangeRateRequest,
    responses((status = 201, description = "Exchange rate saved", body = ExchangeRate))
)]
pub async fn set_rate(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<SetExchangeRateRequest>,
) -> Result<(StatusCode, Json<ExchangeRate>), AppError> {
    let res = CurrencyService::set_exchange_rate(&state.pool, &ctx, org_id, req).await?;
    Ok((StatusCode::CREATED, Json(res)))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/currencies/exchange-rates/lookup",
    tag = "Currencies",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), RateLookupQuery),
    responses((status = 200, description = "Resolved exchange rate", body = ResolvedExchangeRate))
)]
pub async fn lookup_rate(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Query(q): Query<RateLookupQuery>,
) -> Result<Json<ResolvedExchangeRate>, AppError> {
    let res = CurrencyService::get_exchange_rate(
        &state.pool,
        &ctx,
        org_id,
        &q.from_currency,
        &q.to_currency,
        q.as_of_date,
    )
    .await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/currencies/convert",
    tag = "Currencies",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path)),
    request_body = ConvertCurrencyRequest,
    responses((status = 200, description = "Converted currency amount", body = ConvertCurrencyResponse))
)]
pub async fn convert(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<ConvertCurrencyRequest>,
) -> Result<Json<ConvertCurrencyResponse>, AppError> {
    let res = CurrencyService::convert(&state.pool, &ctx, org_id, req).await?;
    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/currencies/revaluations",
    tag = "Currencies",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path)),
    responses((status = 200, description = "Foreign currency revaluation history", body = [CurrencyRevaluation]))
)]
pub async fn list_revaluations(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Vec<CurrencyRevaluation>>, AppError> {
    let res = CurrencyService::list_revaluations(&state.pool, &ctx, org_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/currencies/revalue",
    tag = "Currencies",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path)),
    request_body = RevalueCurrencyRequest,
    responses((status = 201, description = "Foreign currency revaluation executed", body = CurrencyRevaluation))
)]
pub async fn revalue(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<RevalueCurrencyRequest>,
) -> Result<(StatusCode, Json<CurrencyRevaluation>), AppError> {
    let res = CurrencyService::revalue(&state.pool, &ctx, org_id, req).await?;
    Ok((StatusCode::CREATED, Json(res)))
}
