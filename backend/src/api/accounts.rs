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
use crate::modules::chart_of_accounts::{
    model::{
        Account, AccountBalance, AccountFilter, AccountHierarchyNode, ApplyTemplateRequest,
        CreateAccountRequest, UpdateAccountRequest,
    },
    service::ChartOfAccountsService,
};

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/accounts",
    tag = "Chart of Accounts",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), AccountFilter, PaginationParams),
    responses((status = 200, description = "Paginated chart of accounts", body = PaginatedResponse<Account>))
)]
pub async fn list(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Query(filter): Query<AccountFilter>,
    Query(pagination): Query<PaginationParams>,
) -> Result<Json<PaginatedResponse<Account>>, AppError> {
    let res = ChartOfAccountsService::list(&state.pool, &ctx, org_id, filter, pagination).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/accounts",
    tag = "Chart of Accounts",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID")),
    request_body = CreateAccountRequest,
    responses((status = 201, description = "Account created", body = Account))
)]
pub async fn create(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<CreateAccountRequest>,
) -> Result<(StatusCode, Json<Account>), AppError> {
    let res = ChartOfAccountsService::create(&state.pool, &ctx, org_id, req).await?;
    Ok((StatusCode::CREATED, Json(res)))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/accounts/template",
    tag = "Chart of Accounts",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID")),
    request_body = ApplyTemplateRequest,
    responses((status = 201, description = "Template applied", body = [Account]))
)]
pub async fn apply_template(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<ApplyTemplateRequest>,
) -> Result<(StatusCode, Json<Vec<Account>>), AppError> {
    let res =
        ChartOfAccountsService::apply_template(&state.pool, &ctx, org_id, &req.template).await?;
    Ok((StatusCode::CREATED, Json(res)))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/accounts/hierarchy",
    tag = "Chart of Accounts",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID")),
    responses((status = 200, description = "Hierarchical chart of accounts", body = [AccountHierarchyNode]))
)]
pub async fn hierarchy(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Vec<AccountHierarchyNode>>, AppError> {
    let res = ChartOfAccountsService::get_hierarchy(&state.pool, &ctx, org_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/accounts/{account_id}",
    tag = "Chart of Accounts",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("account_id" = Uuid, Path)),
    responses((status = 200, description = "Account details", body = Account))
)]
pub async fn get(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, account_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Account>, AppError> {
    let res = ChartOfAccountsService::get(&state.pool, &ctx, org_id, account_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    patch,
    path = "/api/v1/organizations/{org_id}/accounts/{account_id}",
    tag = "Chart of Accounts",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("account_id" = Uuid, Path)),
    request_body = UpdateAccountRequest,
    responses((status = 200, description = "Account updated", body = Account))
)]
pub async fn update(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, account_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<UpdateAccountRequest>,
) -> Result<Json<Account>, AppError> {
    let res = ChartOfAccountsService::update(&state.pool, &ctx, org_id, account_id, req).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/accounts/{account_id}/archive",
    tag = "Chart of Accounts",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("account_id" = Uuid, Path)),
    responses((status = 200, description = "Account archived", body = Account))
)]
pub async fn archive(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, account_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Account>, AppError> {
    let res = ChartOfAccountsService::archive(&state.pool, &ctx, org_id, account_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/accounts/{account_id}/balance",
    tag = "Chart of Accounts",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("account_id" = Uuid, Path)),
    responses((status = 200, description = "Posted account balance", body = AccountBalance))
)]
pub async fn balance(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, account_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<AccountBalance>, AppError> {
    let res = ChartOfAccountsService::get_balance(&state.pool, &ctx, org_id, account_id).await?;
    Ok(Json(res))
}
