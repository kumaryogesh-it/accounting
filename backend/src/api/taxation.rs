use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use serde::Deserialize;
use uuid::Uuid;

use crate::common::error::AppError;
use crate::middleware::auth::{AppState, AuthenticatedUser};
use crate::modules::taxation::{
    model::{
        AddTaxRateVersionRequest, BootstrapCountryTaxesRequest, CalculateTaxRequest,
        CalculateTaxResponse, CountryTaxRegimeInfo, CreateTaxCodeRequest, GenerateTaxReturnRequest,
        OrganizationTaxProfile, SettleTaxReturnRequest, TaxCode, TaxCodeDetail, TaxCodeWithRate,
        TaxReturn, TaxSummary,
    },
    service::TaxationService,
};

#[derive(Deserialize)]
pub struct TaxListQuery {
    pub country_code: Option<String>,
    pub active_only: Option<bool>,
}

#[utoipa::path(
    get,
    path = "/api/v1/tax/regimes",
    tag = "Taxation",
    security(("bearer_auth" = [])),
    responses((status = 200, description = "Supported country GST/VAT tax regimes and templates", body = Vec<CountryTaxRegimeInfo>))
)]
pub async fn list_country_templates(
    AuthenticatedUser(_ctx): AuthenticatedUser,
) -> Json<Vec<CountryTaxRegimeInfo>> {
    Json(TaxationService::list_country_templates())
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/tax/profile",
    tag = "Taxation",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID")),
    responses((status = 200, description = "Organization tax regime profile", body = OrganizationTaxProfile))
)]
pub async fn get_org_regime_info(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
) -> Result<Json<OrganizationTaxProfile>, AppError> {
    let profile = TaxationService::get_org_regime_info(&state.pool, &ctx, org_id).await?;
    Ok(Json(profile))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/tax/codes",
    tag = "Taxation",
    security(("bearer_auth" = [])),
    params(
        ("org_id" = Uuid, Path, description = "Organization ID"),
        ("country_code" = Option<String>, Query, description = "Filter by 2-letter country code"),
        ("active_only" = Option<bool>, Query, description = "Only active tax codes")
    ),
    responses((status = 200, description = "Organization tax codes with effective rates", body = Vec<TaxCodeWithRate>))
)]
pub async fn list_tax_codes(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Query(query): Query<TaxListQuery>,
) -> Result<Json<Vec<TaxCodeWithRate>>, AppError> {
    let items = TaxationService::list_tax_codes(
        &state.pool,
        &ctx,
        org_id,
        query.country_code.as_deref(),
        query.active_only,
    )
    .await?;
    Ok(Json(items))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/tax/codes/{tax_id}",
    tag = "Taxation",
    security(("bearer_auth" = [])),
    params(
        ("org_id" = Uuid, Path, description = "Organization ID"),
        ("tax_id" = Uuid, Path, description = "Tax code ID")
    ),
    responses((status = 200, description = "Tax code with rate version history", body = TaxCodeDetail))
)]
pub async fn get_tax_code(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, tax_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<TaxCodeDetail>, AppError> {
    let detail = TaxationService::get_tax_code(&state.pool, &ctx, org_id, tax_id).await?;
    Ok(Json(detail))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/tax/codes",
    tag = "Taxation",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID")),
    request_body = CreateTaxCodeRequest,
    responses((status = 201, description = "Tax code created", body = TaxCodeDetail))
)]
pub async fn create_tax_code(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<CreateTaxCodeRequest>,
) -> Result<(StatusCode, Json<TaxCodeDetail>), AppError> {
    let created = TaxationService::create_tax_code(&state.pool, &ctx, org_id, req).await?;
    Ok((StatusCode::CREATED, Json(created)))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/tax/codes/{tax_id}/rates",
    tag = "Taxation",
    security(("bearer_auth" = [])),
    params(
        ("org_id" = Uuid, Path, description = "Organization ID"),
        ("tax_id" = Uuid, Path, description = "Tax code ID")
    ),
    request_body = AddTaxRateVersionRequest,
    responses((status = 201, description = "New versioned effective rate added", body = TaxCodeDetail))
)]
pub async fn add_rate_version(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, tax_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<AddTaxRateVersionRequest>,
) -> Result<(StatusCode, Json<TaxCodeDetail>), AppError> {
    let detail = TaxationService::add_rate_version(&state.pool, &ctx, org_id, tax_id, req).await?;
    Ok((StatusCode::CREATED, Json(detail)))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/tax/bootstrap",
    tag = "Taxation",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID")),
    request_body = BootstrapCountryTaxesRequest,
    responses((status = 201, description = "Country GST/VAT tax codes provisioned", body = Vec<TaxCode>))
)]
pub async fn bootstrap_country_taxes(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<BootstrapCountryTaxesRequest>,
) -> Result<(StatusCode, Json<Vec<TaxCode>>), AppError> {
    let created = TaxationService::bootstrap_country_taxes(
        &state.pool,
        &ctx,
        org_id,
        req.country_code.as_deref(),
    )
    .await?;
    Ok((StatusCode::CREATED, Json(created)))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/tax/calculate",
    tag = "Taxation",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID")),
    request_body = CalculateTaxRequest,
    responses((status = 200, description = "Calculated tax breakdown", body = CalculateTaxResponse))
)]
pub async fn calculate_tax(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<CalculateTaxRequest>,
) -> Result<Json<CalculateTaxResponse>, AppError> {
    let res = TaxationService::calculate_tax(&state.pool, &ctx, org_id, req).await?;
    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/tax/returns",
    tag = "Taxation",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID")),
    responses((status = 200, description = "GST/VAT tax returns", body = Vec<TaxReturn>))
)]
pub async fn list_returns(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Vec<TaxReturn>>, AppError> {
    let rows = TaxationService::list_returns(&state.pool, &ctx, org_id).await?;
    Ok(Json(rows))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/tax/returns/{return_id}",
    tag = "Taxation",
    security(("bearer_auth" = [])),
    params(
        ("org_id" = Uuid, Path, description = "Organization ID"),
        ("return_id" = Uuid, Path, description = "Tax return ID")
    ),
    responses((status = 200, description = "Tax return detail", body = TaxReturn))
)]
pub async fn get_return(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, return_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<TaxReturn>, AppError> {
    let row = TaxationService::get_return(&state.pool, &ctx, org_id, return_id).await?;
    Ok(Json(row))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/tax/returns",
    tag = "Taxation",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID")),
    request_body = GenerateTaxReturnRequest,
    responses((status = 201, description = "Draft GST/VAT return generated", body = TaxReturn))
)]
pub async fn generate_return(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<GenerateTaxReturnRequest>,
) -> Result<(StatusCode, Json<TaxReturn>), AppError> {
    let row = TaxationService::generate_return(&state.pool, &ctx, org_id, req).await?;
    Ok((StatusCode::CREATED, Json(row)))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/tax/returns/{return_id}/file",
    tag = "Taxation",
    security(("bearer_auth" = [])),
    params(
        ("org_id" = Uuid, Path, description = "Organization ID"),
        ("return_id" = Uuid, Path, description = "Tax return ID")
    ),
    responses((status = 200, description = "Tax return filed", body = TaxReturn))
)]
pub async fn file_return(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, return_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<TaxReturn>, AppError> {
    let row = TaxationService::file_return(&state.pool, &ctx, org_id, return_id).await?;
    Ok(Json(row))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/tax/returns/{return_id}/settle",
    tag = "Taxation",
    security(("bearer_auth" = [])),
    params(
        ("org_id" = Uuid, Path, description = "Organization ID"),
        ("return_id" = Uuid, Path, description = "Tax return ID")
    ),
    request_body = SettleTaxReturnRequest,
    responses((status = 200, description = "Tax return settled and GL journal posted", body = TaxReturn))
)]
pub async fn settle_return(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, return_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<SettleTaxReturnRequest>,
) -> Result<Json<TaxReturn>, AppError> {
    let row = TaxationService::settle_return(&state.pool, &ctx, org_id, return_id, req).await?;
    Ok(Json(row))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/tax/summary",
    tag = "Taxation",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID")),
    responses((status = 200, description = "Taxation KPI summary", body = TaxSummary))
)]
pub async fn get_summary(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
) -> Result<Json<TaxSummary>, AppError> {
    let res = TaxationService::get_summary(&state.pool, &ctx, org_id).await?;
    Ok(Json(res))
}
