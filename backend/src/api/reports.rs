use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::IntoResponse,
    Json,
};
use uuid::Uuid;

use crate::common::error::AppError;
use crate::middleware::auth::{AppState, AuthenticatedUser};
use crate::modules::reporting::{
    model::{
        BalanceSheetQuery, BalanceSheetReport, CashFlowForecastQuery, CashFlowForecastReport,
        CashFlowQuery, CashFlowReport, ExportReportQuery, LedgerActivityQuery,
        LedgerActivityReport, ProfitAndLossQuery, ProfitAndLossReport, TagPnlSummaryQuery,
        TagPnlSummaryRow,
    },
    service::ReportingService,
};

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/reports/profit-and-loss",
    tag = "Reporting",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), ProfitAndLossQuery),
    responses((status = 200, description = "Profit & Loss Statement", body = ProfitAndLossReport))
)]
pub async fn profit_and_loss(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Query(query): Query<ProfitAndLossQuery>,
) -> Result<Json<ProfitAndLossReport>, AppError> {
    let res = ReportingService::profit_and_loss(&state.pool, &ctx, org_id, query).await?;
    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/reports/balance-sheet",
    tag = "Reporting",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), BalanceSheetQuery),
    responses((status = 200, description = "Balance Sheet Statement", body = BalanceSheetReport))
)]
pub async fn balance_sheet(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Query(query): Query<BalanceSheetQuery>,
) -> Result<Json<BalanceSheetReport>, AppError> {
    let res = ReportingService::balance_sheet(&state.pool, &ctx, org_id, query).await?;
    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/reports/cash-flow",
    tag = "Reporting",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), CashFlowQuery),
    responses((status = 200, description = "Cash Flow Statement", body = CashFlowReport))
)]
pub async fn cash_flow(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Query(query): Query<CashFlowQuery>,
) -> Result<Json<CashFlowReport>, AppError> {
    let res = ReportingService::cash_flow(&state.pool, &ctx, org_id, query).await?;
    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/reports/ledger-activity",
    tag = "Reporting",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), LedgerActivityQuery),
    responses((status = 200, description = "Per-Ledger Transaction Summary Report", body = LedgerActivityReport))
)]
pub async fn ledger_activity(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Query(query): Query<LedgerActivityQuery>,
) -> Result<Json<LedgerActivityReport>, AppError> {
    let res = ReportingService::ledger_activity(&state.pool, &ctx, org_id, query).await?;
    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/reports/export",
    tag = "Reporting",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), ExportReportQuery),
    responses((status = 200, description = "Exported financial report file"))
)]
pub async fn export_report(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Query(query): Query<ExportReportQuery>,
) -> Result<impl IntoResponse, AppError> {
    let file = ReportingService::export_report(&state.pool, &ctx, org_id, query).await?;
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static(file.content_type),
    );
    if let Ok(disp) = HeaderValue::from_str(&format!("attachment; filename=\"{}\"", file.filename))
    {
        headers.insert(header::CONTENT_DISPOSITION, disp);
    }
    Ok((StatusCode::OK, headers, file.bytes))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/reports/cash-flow-forecast",
    tag = "Reporting",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), CashFlowForecastQuery),
    responses((status = 200, description = "30/90/180-Day Cash Flow Runway Forecast", body = CashFlowForecastReport))
)]
pub async fn cash_flow_forecast(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Query(query): Query<CashFlowForecastQuery>,
) -> Result<Json<CashFlowForecastReport>, AppError> {
    let res = ReportingService::cash_flow_forecast(&state.pool, &ctx, org_id, query).await?;
    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/reports/tag-pnl",
    tag = "Reporting",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), TagPnlSummaryQuery),
    responses((status = 200, description = "Dimensional Profit & Loss by Reporting Tag", body = [TagPnlSummaryRow]))
)]
pub async fn tag_pnl_summary(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Query(query): Query<TagPnlSummaryQuery>,
) -> Result<Json<Vec<TagPnlSummaryRow>>, AppError> {
    let res = ReportingService::tag_pnl_summary(&state.pool, &ctx, org_id, query).await?;
    Ok(Json(res))
}
