use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use uuid::Uuid;

use crate::common::{
    error::AppError,
    pagination::{PaginatedResponse, PaginationParams},
};
use crate::middleware::auth::{AppState, AuthenticatedUser};
use crate::modules::vouchers::{
    model::{CreatePaymentVoucherRequest, PaymentVoucher, PaymentVoucherFilter},
    service::VouchersService,
};

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/payments",
    tag = "Vouchers & Payments",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), PaymentVoucherFilter, PaginationParams),
    responses((status = 200, description = "Paginated payment and receipt vouchers", body = PaginatedResponse<PaymentVoucher>))
)]
pub async fn list_payments(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Query(filter): Query<PaymentVoucherFilter>,
    Query(pagination): Query<PaginationParams>,
) -> Result<Json<PaginatedResponse<PaymentVoucher>>, AppError> {
    let res = VouchersService::list_payment_vouchers(&state.pool, &ctx, org_id, filter, pagination)
        .await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/payments",
    tag = "Vouchers & Payments",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID")),
    request_body = CreatePaymentVoucherRequest,
    responses((status = 201, description = "Payment or receipt voucher created and posted to GL", body = PaymentVoucher))
)]
pub async fn create_payment(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<CreatePaymentVoucherRequest>,
) -> Result<(StatusCode, Json<PaymentVoucher>), AppError> {
    let res = VouchersService::create_payment_voucher(&state.pool, &ctx, org_id, req).await?;
    Ok((StatusCode::CREATED, Json(res)))
}
