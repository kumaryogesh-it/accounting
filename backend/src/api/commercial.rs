use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use chrono::NaiveDate;
use serde::Deserialize;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::common::{
    error::AppError,
    pagination::{PaginatedResponse, PaginationParams},
};
use crate::middleware::auth::{AppState, AuthenticatedUser};
use crate::modules::{
    accounts_payable::model::BillDetail,
    accounts_receivable::model::InvoiceDetail,
    commercial::{
        model::{
            ApplyCreditNoteRequest, ApplyDebitNoteRequest, CreateCreditNoteRequest,
            CreateDebitNoteRequest, CreatePurchaseOrderRequest, CreateQuoteRequest, CreditNote,
            CreditNoteDetail, CreditNoteFilter, DebitNote, DebitNoteDetail, DebitNoteFilter,
            PurchaseOrder, PurchaseOrderDetail, PurchaseOrderFilter, Quote, QuoteDetail,
            QuoteFilter,
        },
        service::CommercialService,
    },
};

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct ConvertDateRequest {
    pub issue_date: Option<NaiveDate>,
}

// =============================================================================
// Sales Quotes
// =============================================================================

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/quotes",
    tag = "Commercial",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), QuoteFilter, PaginationParams),
    responses((status = 200, description = "Paginated sales quotes", body = PaginatedResponse<Quote>))
)]
pub async fn list_quotes(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Query(filter): Query<QuoteFilter>,
    Query(pagination): Query<PaginationParams>,
) -> Result<Json<PaginatedResponse<Quote>>, AppError> {
    let res = CommercialService::list_quotes(&state.pool, &ctx, org_id, filter, pagination).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/quotes",
    tag = "Commercial",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID")),
    request_body = CreateQuoteRequest,
    responses((status = 201, description = "Quote created", body = QuoteDetail))
)]
pub async fn create_quote(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<CreateQuoteRequest>,
) -> Result<(StatusCode, Json<QuoteDetail>), AppError> {
    let res = CommercialService::create_quote(&state.pool, &ctx, org_id, req).await?;
    Ok((StatusCode::CREATED, Json(res)))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/quotes/{quote_id}",
    tag = "Commercial",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("quote_id" = Uuid, Path)),
    responses((status = 200, description = "Quote detail", body = QuoteDetail))
)]
pub async fn get_quote(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, quote_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<QuoteDetail>, AppError> {
    let res = CommercialService::get_quote(&state.pool, &ctx, org_id, quote_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/quotes/{quote_id}/send",
    tag = "Commercial",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("quote_id" = Uuid, Path)),
    responses((status = 200, description = "Quote sent", body = QuoteDetail))
)]
pub async fn send_quote(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, quote_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<QuoteDetail>, AppError> {
    let res =
        CommercialService::transition_quote(&state.pool, &ctx, org_id, quote_id, "send").await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/quotes/{quote_id}/accept",
    tag = "Commercial",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("quote_id" = Uuid, Path)),
    responses((status = 200, description = "Quote accepted", body = QuoteDetail))
)]
pub async fn accept_quote(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, quote_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<QuoteDetail>, AppError> {
    let res =
        CommercialService::transition_quote(&state.pool, &ctx, org_id, quote_id, "accept").await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/quotes/{quote_id}/decline",
    tag = "Commercial",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("quote_id" = Uuid, Path)),
    responses((status = 200, description = "Quote declined", body = QuoteDetail))
)]
pub async fn decline_quote(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, quote_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<QuoteDetail>, AppError> {
    let res =
        CommercialService::transition_quote(&state.pool, &ctx, org_id, quote_id, "decline").await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/quotes/{quote_id}/convert",
    tag = "Commercial",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("quote_id" = Uuid, Path)),
    request_body = ConvertDateRequest,
    responses((status = 201, description = "Quote converted to draft invoice", body = InvoiceDetail))
)]
pub async fn convert_quote_to_invoice(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, quote_id)): Path<(Uuid, Uuid)>,
    body: Option<Json<ConvertDateRequest>>,
) -> Result<(StatusCode, Json<InvoiceDetail>), AppError> {
    let issue_date = body.and_then(|b| b.0.issue_date);
    let res = CommercialService::convert_quote_to_invoice(
        &state.pool,
        &ctx,
        org_id,
        quote_id,
        issue_date,
    )
    .await?;
    Ok((StatusCode::CREATED, Json(res)))
}

// =============================================================================
// Purchase Orders
// =============================================================================

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/purchase-orders",
    tag = "Commercial",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), PurchaseOrderFilter, PaginationParams),
    responses((status = 200, description = "Paginated purchase orders", body = PaginatedResponse<PurchaseOrder>))
)]
pub async fn list_purchase_orders(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Query(filter): Query<PurchaseOrderFilter>,
    Query(pagination): Query<PaginationParams>,
) -> Result<Json<PaginatedResponse<PurchaseOrder>>, AppError> {
    let res =
        CommercialService::list_purchase_orders(&state.pool, &ctx, org_id, filter, pagination)
            .await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/purchase-orders",
    tag = "Commercial",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path)),
    request_body = CreatePurchaseOrderRequest,
    responses((status = 201, description = "Purchase order created", body = PurchaseOrderDetail))
)]
pub async fn create_purchase_order(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<CreatePurchaseOrderRequest>,
) -> Result<(StatusCode, Json<PurchaseOrderDetail>), AppError> {
    let res = CommercialService::create_purchase_order(&state.pool, &ctx, org_id, req).await?;
    Ok((StatusCode::CREATED, Json(res)))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/purchase-orders/{po_id}",
    tag = "Commercial",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("po_id" = Uuid, Path)),
    responses((status = 200, description = "Purchase order detail", body = PurchaseOrderDetail))
)]
pub async fn get_purchase_order(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, po_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<PurchaseOrderDetail>, AppError> {
    let res = CommercialService::get_purchase_order(&state.pool, &ctx, org_id, po_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/purchase-orders/{po_id}/approve",
    tag = "Commercial",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("po_id" = Uuid, Path)),
    responses((status = 200, description = "Purchase order approved", body = PurchaseOrderDetail))
)]
pub async fn approve_purchase_order(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, po_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<PurchaseOrderDetail>, AppError> {
    let res = CommercialService::approve_purchase_order(&state.pool, &ctx, org_id, po_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/purchase-orders/{po_id}/cancel",
    tag = "Commercial",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("po_id" = Uuid, Path)),
    responses((status = 200, description = "Purchase order cancelled", body = PurchaseOrderDetail))
)]
pub async fn cancel_purchase_order(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, po_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<PurchaseOrderDetail>, AppError> {
    let res = CommercialService::cancel_purchase_order(&state.pool, &ctx, org_id, po_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/purchase-orders/{po_id}/convert",
    tag = "Commercial",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("po_id" = Uuid, Path)),
    request_body = ConvertDateRequest,
    responses((status = 201, description = "Purchase order converted to draft bill", body = BillDetail))
)]
pub async fn convert_po_to_bill(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, po_id)): Path<(Uuid, Uuid)>,
    body: Option<Json<ConvertDateRequest>>,
) -> Result<(StatusCode, Json<BillDetail>), AppError> {
    let issue_date = body.and_then(|b| b.0.issue_date);
    let res =
        CommercialService::convert_po_to_bill(&state.pool, &ctx, org_id, po_id, issue_date).await?;
    Ok((StatusCode::CREATED, Json(res)))
}

// =============================================================================
// Credit Notes (Sales Credit Notes & Vendor Credits)
// =============================================================================

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/credit-notes",
    tag = "Commercial",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), CreditNoteFilter, PaginationParams),
    responses((status = 200, description = "Paginated credit notes", body = PaginatedResponse<CreditNote>))
)]
pub async fn list_credit_notes(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Query(filter): Query<CreditNoteFilter>,
    Query(pagination): Query<PaginationParams>,
) -> Result<Json<PaginatedResponse<CreditNote>>, AppError> {
    let res =
        CommercialService::list_credit_notes(&state.pool, &ctx, org_id, filter, pagination).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/credit-notes",
    tag = "Commercial",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path)),
    request_body = CreateCreditNoteRequest,
    responses((status = 201, description = "Credit note created", body = CreditNoteDetail))
)]
pub async fn create_credit_note(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<CreateCreditNoteRequest>,
) -> Result<(StatusCode, Json<CreditNoteDetail>), AppError> {
    let res = CommercialService::create_credit_note(&state.pool, &ctx, org_id, req).await?;
    Ok((StatusCode::CREATED, Json(res)))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/credit-notes/{credit_note_id}",
    tag = "Commercial",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("credit_note_id" = Uuid, Path)),
    responses((status = 200, description = "Credit note detail", body = CreditNoteDetail))
)]
pub async fn get_credit_note(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, credit_note_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<CreditNoteDetail>, AppError> {
    let res = CommercialService::get_credit_note(&state.pool, &ctx, org_id, credit_note_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/credit-notes/{credit_note_id}/approve",
    tag = "Commercial",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("credit_note_id" = Uuid, Path)),
    responses((status = 200, description = "Credit note approved and posted to ledger", body = CreditNoteDetail))
)]
pub async fn approve_credit_note(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, credit_note_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<CreditNoteDetail>, AppError> {
    let res =
        CommercialService::approve_credit_note(&state.pool, &ctx, org_id, credit_note_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/credit-notes/{credit_note_id}/apply",
    tag = "Commercial",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("credit_note_id" = Uuid, Path)),
    request_body = ApplyCreditNoteRequest,
    responses((status = 200, description = "Credit note applied to invoice or bill", body = CreditNoteDetail))
)]
pub async fn apply_credit_note(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, credit_note_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ApplyCreditNoteRequest>,
) -> Result<Json<CreditNoteDetail>, AppError> {
    let res = CommercialService::apply_credit_note(&state.pool, &ctx, org_id, credit_note_id, req)
        .await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/credit-notes/{credit_note_id}/void",
    tag = "Commercial",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("credit_note_id" = Uuid, Path)),
    responses((status = 200, description = "Draft credit note voided", body = CreditNoteDetail))
)]
pub async fn void_credit_note(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, credit_note_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<CreditNoteDetail>, AppError> {
    let res =
        CommercialService::void_credit_note(&state.pool, &ctx, org_id, credit_note_id).await?;
    Ok(Json(res))
}

// =============================================================================
// Debit Notes (Purchase/Vendor Debit Notes & Supplementary Sales Debit Notes)
// =============================================================================

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/debit-notes",
    tag = "Commercial",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), DebitNoteFilter, PaginationParams),
    responses((status = 200, description = "Paginated debit notes", body = PaginatedResponse<DebitNote>))
)]
pub async fn list_debit_notes(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Query(filter): Query<DebitNoteFilter>,
    Query(pagination): Query<PaginationParams>,
) -> Result<Json<PaginatedResponse<DebitNote>>, AppError> {
    let res =
        CommercialService::list_debit_notes(&state.pool, &ctx, org_id, filter, pagination).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/debit-notes",
    tag = "Commercial",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path)),
    request_body = CreateDebitNoteRequest,
    responses((status = 201, description = "Debit note created as draft", body = DebitNoteDetail))
)]
pub async fn create_debit_note(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<CreateDebitNoteRequest>,
) -> Result<(StatusCode, Json<DebitNoteDetail>), AppError> {
    let res = CommercialService::create_debit_note(&state.pool, &ctx, org_id, req).await?;
    Ok((StatusCode::CREATED, Json(res)))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/debit-notes/{debit_note_id}",
    tag = "Commercial",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("debit_note_id" = Uuid, Path)),
    responses((status = 200, description = "Debit note detail", body = DebitNoteDetail))
)]
pub async fn get_debit_note(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, debit_note_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<DebitNoteDetail>, AppError> {
    let res = CommercialService::get_debit_note(&state.pool, &ctx, org_id, debit_note_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/debit-notes/{debit_note_id}/approve",
    tag = "Commercial",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("debit_note_id" = Uuid, Path)),
    responses((status = 200, description = "Debit note approved and posted to ledger", body = DebitNoteDetail))
)]
pub async fn approve_debit_note(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, debit_note_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<DebitNoteDetail>, AppError> {
    let res =
        CommercialService::approve_debit_note(&state.pool, &ctx, org_id, debit_note_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/debit-notes/{debit_note_id}/apply",
    tag = "Commercial",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("debit_note_id" = Uuid, Path)),
    request_body = ApplyDebitNoteRequest,
    responses((status = 200, description = "Debit note applied to supplier bill", body = DebitNoteDetail))
)]
pub async fn apply_debit_note(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, debit_note_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ApplyDebitNoteRequest>,
) -> Result<Json<DebitNoteDetail>, AppError> {
    let res =
        CommercialService::apply_debit_note(&state.pool, &ctx, org_id, debit_note_id, req).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/debit-notes/{debit_note_id}/void",
    tag = "Commercial",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("debit_note_id" = Uuid, Path)),
    responses((status = 200, description = "Draft debit note voided", body = DebitNoteDetail))
)]
pub async fn void_debit_note(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, debit_note_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<DebitNoteDetail>, AppError> {
    let res = CommercialService::void_debit_note(&state.pool, &ctx, org_id, debit_note_id).await?;
    Ok(Json(res))
}
