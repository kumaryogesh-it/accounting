use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use uuid::Uuid;

use crate::common::{
    billing::{AgingQuery, AgingReport, PartyStatement, StatementQuery},
    error::AppError,
    pagination::{PaginatedResponse, PaginationParams},
};
use crate::middleware::auth::{AppState, AuthenticatedUser};
use crate::modules::{
    accounts_payable::{
        model::{
            Bill, BillDetail, BillFilter, CreateBillRequest, CreateSupplierRequest, PayBillRequest,
            Supplier, UpdateBillRequest, UpdateSupplierRequest,
        },
        service::AccountsPayableService,
    },
    accounts_receivable::model::{CancelDocumentRequest, PartyFilter},
};

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/suppliers",
    tag = "Accounts Payable",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), PartyFilter, PaginationParams),
    responses((status = 200, description = "Paginated suppliers", body = PaginatedResponse<Supplier>))
)]
pub async fn list_suppliers(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Query(filter): Query<PartyFilter>,
    Query(pagination): Query<PaginationParams>,
) -> Result<Json<PaginatedResponse<Supplier>>, AppError> {
    let res = AccountsPayableService::list_suppliers(&state.pool, &ctx, org_id, filter, pagination)
        .await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/suppliers",
    tag = "Accounts Payable",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID")),
    request_body = CreateSupplierRequest,
    responses((status = 201, description = "Supplier created", body = Supplier))
)]
pub async fn create_supplier(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<CreateSupplierRequest>,
) -> Result<(StatusCode, Json<Supplier>), AppError> {
    let res = AccountsPayableService::create_supplier(&state.pool, &ctx, org_id, req).await?;
    Ok((StatusCode::CREATED, Json(res)))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/suppliers/{supplier_id}",
    tag = "Accounts Payable",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), ("supplier_id" = Uuid, Path, description = "Supplier ID")),
    responses((status = 200, description = "Supplier details", body = Supplier))
)]
pub async fn get_supplier(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, supplier_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Supplier>, AppError> {
    let res = AccountsPayableService::get_supplier(&state.pool, &ctx, org_id, supplier_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    patch,
    path = "/api/v1/organizations/{org_id}/suppliers/{supplier_id}",
    tag = "Accounts Payable",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), ("supplier_id" = Uuid, Path, description = "Supplier ID")),
    request_body = UpdateSupplierRequest,
    responses((status = 200, description = "Supplier updated", body = Supplier))
)]
pub async fn update_supplier(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, supplier_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<UpdateSupplierRequest>,
) -> Result<Json<Supplier>, AppError> {
    let res = AccountsPayableService::update_supplier(&state.pool, &ctx, org_id, supplier_id, req)
        .await?;
    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/bills",
    tag = "Accounts Payable",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), BillFilter, PaginationParams),
    responses((status = 200, description = "Paginated supplier bills", body = PaginatedResponse<Bill>))
)]
pub async fn list_bills(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Query(filter): Query<BillFilter>,
    Query(pagination): Query<PaginationParams>,
) -> Result<Json<PaginatedResponse<Bill>>, AppError> {
    let res =
        AccountsPayableService::list_bills(&state.pool, &ctx, org_id, filter, pagination).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/bills",
    tag = "Accounts Payable",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID")),
    request_body = CreateBillRequest,
    responses((status = 201, description = "Supplier bill created", body = BillDetail))
)]
pub async fn create_bill(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<CreateBillRequest>,
) -> Result<(StatusCode, Json<BillDetail>), AppError> {
    let res = AccountsPayableService::create_bill(&state.pool, &ctx, org_id, req).await?;
    Ok((StatusCode::CREATED, Json(res)))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/bills/{bill_id}",
    tag = "Accounts Payable",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), ("bill_id" = Uuid, Path, description = "Bill ID")),
    responses((status = 200, description = "Supplier bill details", body = BillDetail))
)]
pub async fn get_bill(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, bill_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<BillDetail>, AppError> {
    let res = AccountsPayableService::get_bill(&state.pool, &ctx, org_id, bill_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    patch,
    path = "/api/v1/organizations/{org_id}/bills/{bill_id}",
    tag = "Accounts Payable",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), ("bill_id" = Uuid, Path, description = "Bill ID")),
    request_body = UpdateBillRequest,
    responses((status = 200, description = "Draft supplier bill updated", body = BillDetail))
)]
pub async fn update_bill(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, bill_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<UpdateBillRequest>,
) -> Result<Json<BillDetail>, AppError> {
    let res = AccountsPayableService::update_bill(&state.pool, &ctx, org_id, bill_id, req).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/bills/{bill_id}/approve",
    tag = "Accounts Payable",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), ("bill_id" = Uuid, Path, description = "Bill ID")),
    responses((status = 200, description = "Bill approved and posted to GL", body = BillDetail))
)]
pub async fn approve_bill(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, bill_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<BillDetail>, AppError> {
    let res = AccountsPayableService::approve_bill(&state.pool, &ctx, org_id, bill_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/bills/{bill_id}/payments",
    tag = "Accounts Payable",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), ("bill_id" = Uuid, Path, description = "Bill ID")),
    request_body = PayBillRequest,
    responses((status = 200, description = "Bill payment recorded and posted to GL", body = BillDetail))
)]
pub async fn pay_bill(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, bill_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<PayBillRequest>,
) -> Result<Json<BillDetail>, AppError> {
    let res = AccountsPayableService::pay_bill(&state.pool, &ctx, org_id, bill_id, req).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/bills/{bill_id}/cancel",
    tag = "Accounts Payable",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), ("bill_id" = Uuid, Path, description = "Bill ID")),
    request_body = CancelDocumentRequest,
    responses((status = 200, description = "Bill cancelled", body = BillDetail))
)]
pub async fn cancel_bill(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, bill_id)): Path<(Uuid, Uuid)>,
    body: Bytes,
) -> Result<Json<BillDetail>, AppError> {
    let req: CancelDocumentRequest = if body.is_empty() {
        CancelDocumentRequest::default()
    } else {
        serde_json::from_slice(&body)
            .map_err(|e| AppError::Validation(format!("Invalid JSON body: {}", e)))?
    };
    let res = AccountsPayableService::cancel_bill(&state.pool, &ctx, org_id, bill_id, req).await?;
    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/payables/aging",
    tag = "Accounts Payable",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), AgingQuery),
    responses((status = 200, description = "Accounts Payable Aging Report", body = AgingReport))
)]
pub async fn get_ap_aging(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Query(query): Query<AgingQuery>,
) -> Result<Json<AgingReport>, AppError> {
    let res =
        AccountsPayableService::get_aging(&state.pool, &ctx, org_id, query.as_of_date).await?;
    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/suppliers/{supplier_id}/statement",
    tag = "Accounts Payable",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("supplier_id" = Uuid, Path), StatementQuery),
    responses((status = 200, description = "Supplier Statement", body = PartyStatement))
)]
pub async fn get_supplier_statement(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, supplier_id)): Path<(Uuid, Uuid)>,
    Query(query): Query<StatementQuery>,
) -> Result<Json<PartyStatement>, AppError> {
    let res = AccountsPayableService::get_supplier_statement(
        &state.pool,
        &ctx,
        org_id,
        supplier_id,
        query.start_date,
        query.end_date,
    )
    .await?;
    Ok(Json(res))
}
