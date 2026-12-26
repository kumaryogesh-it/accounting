use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::IntoResponse,
    Json,
};
use uuid::Uuid;

use crate::common::{
    billing::{AgingQuery, AgingReport, PartyStatement, StatementQuery},
    error::AppError,
    pagination::{PaginatedResponse, PaginationParams},
};
use crate::middleware::auth::{AppState, AuthenticatedUser};
use crate::modules::accounts_receivable::{
    model::{
        CancelDocumentRequest, CreateCustomerRequest, CreateInvoiceRequest, Customer, Invoice,
        InvoiceDetail, InvoiceFilter, PartyFilter, RecordInvoicePaymentRequest,
        UpdateCustomerRequest, UpdateInvoiceRequest,
    },
    service::AccountsReceivableService,
};

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/customers",
    tag = "Accounts Receivable",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), PartyFilter, PaginationParams),
    responses((status = 200, description = "Paginated customers", body = PaginatedResponse<Customer>))
)]
pub async fn list_customers(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Query(filter): Query<PartyFilter>,
    Query(pagination): Query<PaginationParams>,
) -> Result<Json<PaginatedResponse<Customer>>, AppError> {
    let res =
        AccountsReceivableService::list_customers(&state.pool, &ctx, org_id, filter, pagination)
            .await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/customers",
    tag = "Accounts Receivable",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID")),
    request_body = CreateCustomerRequest,
    responses((status = 201, description = "Customer created", body = Customer))
)]
pub async fn create_customer(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<CreateCustomerRequest>,
) -> Result<(StatusCode, Json<Customer>), AppError> {
    let res = AccountsReceivableService::create_customer(&state.pool, &ctx, org_id, req).await?;
    Ok((StatusCode::CREATED, Json(res)))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/customers/{customer_id}",
    tag = "Accounts Receivable",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), ("customer_id" = Uuid, Path, description = "Customer ID")),
    responses((status = 200, description = "Customer details", body = Customer))
)]
pub async fn get_customer(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, customer_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Customer>, AppError> {
    let res =
        AccountsReceivableService::get_customer(&state.pool, &ctx, org_id, customer_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    patch,
    path = "/api/v1/organizations/{org_id}/customers/{customer_id}",
    tag = "Accounts Receivable",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), ("customer_id" = Uuid, Path, description = "Customer ID")),
    request_body = UpdateCustomerRequest,
    responses((status = 200, description = "Customer updated", body = Customer))
)]
pub async fn update_customer(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, customer_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<UpdateCustomerRequest>,
) -> Result<Json<Customer>, AppError> {
    let res =
        AccountsReceivableService::update_customer(&state.pool, &ctx, org_id, customer_id, req)
            .await?;
    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/invoices",
    tag = "Accounts Receivable",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), InvoiceFilter, PaginationParams),
    responses((status = 200, description = "Paginated invoices", body = PaginatedResponse<Invoice>))
)]
pub async fn list_invoices(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Query(filter): Query<InvoiceFilter>,
    Query(pagination): Query<PaginationParams>,
) -> Result<Json<PaginatedResponse<Invoice>>, AppError> {
    let res =
        AccountsReceivableService::list_invoices(&state.pool, &ctx, org_id, filter, pagination)
            .await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/invoices",
    tag = "Accounts Receivable",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID")),
    request_body = CreateInvoiceRequest,
    responses((status = 201, description = "Invoice created", body = InvoiceDetail))
)]
pub async fn create_invoice(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<CreateInvoiceRequest>,
) -> Result<(StatusCode, Json<InvoiceDetail>), AppError> {
    let res = AccountsReceivableService::create_invoice(&state.pool, &ctx, org_id, req).await?;
    Ok((StatusCode::CREATED, Json(res)))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/invoices/{invoice_id}",
    tag = "Accounts Receivable",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), ("invoice_id" = Uuid, Path, description = "Invoice ID")),
    responses((status = 200, description = "Invoice details", body = InvoiceDetail))
)]
pub async fn get_invoice(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, invoice_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<InvoiceDetail>, AppError> {
    let res = AccountsReceivableService::get_invoice(&state.pool, &ctx, org_id, invoice_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    patch,
    path = "/api/v1/organizations/{org_id}/invoices/{invoice_id}",
    tag = "Accounts Receivable",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), ("invoice_id" = Uuid, Path, description = "Invoice ID")),
    request_body = UpdateInvoiceRequest,
    responses((status = 200, description = "Draft invoice updated", body = InvoiceDetail))
)]
pub async fn update_invoice(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, invoice_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<UpdateInvoiceRequest>,
) -> Result<Json<InvoiceDetail>, AppError> {
    let res = AccountsReceivableService::update_invoice(&state.pool, &ctx, org_id, invoice_id, req)
        .await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/invoices/{invoice_id}/approve",
    tag = "Accounts Receivable",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), ("invoice_id" = Uuid, Path, description = "Invoice ID")),
    responses((status = 200, description = "Invoice approved and posted to GL", body = InvoiceDetail))
)]
pub async fn approve_invoice(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, invoice_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<InvoiceDetail>, AppError> {
    let res =
        AccountsReceivableService::approve_invoice(&state.pool, &ctx, org_id, invoice_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/invoices/{invoice_id}/send",
    tag = "Accounts Receivable",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), ("invoice_id" = Uuid, Path, description = "Invoice ID")),
    responses((status = 200, description = "Invoice marked as sent", body = InvoiceDetail))
)]
pub async fn send_invoice(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, invoice_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<InvoiceDetail>, AppError> {
    let res =
        AccountsReceivableService::send_invoice(&state.pool, &ctx, org_id, invoice_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/invoices/{invoice_id}/payments",
    tag = "Accounts Receivable",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), ("invoice_id" = Uuid, Path, description = "Invoice ID")),
    request_body = RecordInvoicePaymentRequest,
    responses((status = 200, description = "Customer payment recorded and posted to GL", body = InvoiceDetail))
)]
pub async fn record_payment(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, invoice_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<RecordInvoicePaymentRequest>,
) -> Result<Json<InvoiceDetail>, AppError> {
    let res = AccountsReceivableService::record_payment(&state.pool, &ctx, org_id, invoice_id, req)
        .await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/invoices/{invoice_id}/cancel",
    tag = "Accounts Receivable",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), ("invoice_id" = Uuid, Path, description = "Invoice ID")),
    request_body = CancelDocumentRequest,
    responses((status = 200, description = "Invoice cancelled", body = InvoiceDetail))
)]
pub async fn cancel_invoice(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, invoice_id)): Path<(Uuid, Uuid)>,
    body: Bytes,
) -> Result<Json<InvoiceDetail>, AppError> {
    let req: CancelDocumentRequest = if body.is_empty() {
        CancelDocumentRequest::default()
    } else {
        serde_json::from_slice(&body)
            .map_err(|e| AppError::Validation(format!("Invalid JSON body: {}", e)))?
    };
    let res = AccountsReceivableService::cancel_invoice(&state.pool, &ctx, org_id, invoice_id, req)
        .await?;
    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/receivables/aging",
    tag = "Accounts Receivable",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), AgingQuery),
    responses((status = 200, description = "Accounts Receivable Aging Report", body = AgingReport))
)]
pub async fn get_ar_aging(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Query(query): Query<AgingQuery>,
) -> Result<Json<AgingReport>, AppError> {
    let res =
        AccountsReceivableService::get_aging(&state.pool, &ctx, org_id, query.as_of_date).await?;
    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/customers/{customer_id}/statement",
    tag = "Accounts Receivable",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("customer_id" = Uuid, Path), StatementQuery),
    responses((status = 200, description = "Customer Statement", body = PartyStatement))
)]
pub async fn get_customer_statement(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, customer_id)): Path<(Uuid, Uuid)>,
    Query(query): Query<StatementQuery>,
) -> Result<Json<PartyStatement>, AppError> {
    let res = AccountsReceivableService::get_customer_statement(
        &state.pool,
        &ctx,
        org_id,
        customer_id,
        query.start_date,
        query.end_date,
    )
    .await?;
    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/invoices/{invoice_id}/pdf",
    tag = "Accounts Receivable",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("invoice_id" = Uuid, Path)),
    responses((status = 200, description = "Branded Tax Invoice PDF"))
)]
pub async fn export_invoice_pdf(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, invoice_id)): Path<(Uuid, Uuid)>,
) -> Result<impl IntoResponse, AppError> {
    let (filename, pdf_bytes) =
        AccountsReceivableService::export_invoice_pdf(&state.pool, &ctx, org_id, invoice_id)
            .await?;
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/pdf"),
    );
    if let Ok(disp) = HeaderValue::from_str(&format!("attachment; filename=\"{}\"", filename)) {
        headers.insert(header::CONTENT_DISPOSITION, disp);
    }
    Ok((StatusCode::OK, headers, pdf_bytes))
}
