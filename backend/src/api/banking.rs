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
use crate::modules::banking::{
    model::{
        ApplyBankRulesResult, BankAccount, BankReconciliation, BankRule, BankTransaction,
        BankTransactionFilter, BankTransactionImportResult, CreateBankAccountRequest,
        CreateBankRuleRequest, ImportBankTransactionsRequest, MatchReconciliationRequest,
        ReconciliationDetail, ReconciliationFilter, RecordBankAdjustmentRequest,
        StartReconciliationRequest,
    },
    service::BankingService,
};

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/bank-accounts",
    tag = "Banking",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID")),
    responses((status = 200, description = "List organization bank accounts", body = [BankAccount]))
)]
pub async fn list_bank_accounts(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Vec<BankAccount>>, AppError> {
    let res = BankingService::list_bank_accounts(&state.pool, &ctx, org_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/bank-accounts",
    tag = "Banking",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID")),
    request_body = CreateBankAccountRequest,
    responses((status = 201, description = "Bank account created", body = BankAccount))
)]
pub async fn create_bank_account(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<CreateBankAccountRequest>,
) -> Result<(StatusCode, Json<BankAccount>), AppError> {
    let res = BankingService::create_bank_account(&state.pool, &ctx, org_id, req).await?;
    Ok((StatusCode::CREATED, Json(res)))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/bank-accounts/{bank_account_id}/transactions",
    tag = "Banking",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("bank_account_id" = Uuid, Path), BankTransactionFilter, PaginationParams),
    responses((status = 200, description = "Paginated bank transactions", body = PaginatedResponse<BankTransaction>))
)]
pub async fn list_transactions(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, bank_account_id)): Path<(Uuid, Uuid)>,
    Query(filter): Query<BankTransactionFilter>,
    Query(pagination): Query<PaginationParams>,
) -> Result<Json<PaginatedResponse<BankTransaction>>, AppError> {
    let res = BankingService::list_transactions(
        &state.pool,
        &ctx,
        org_id,
        bank_account_id,
        filter,
        pagination,
    )
    .await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/bank-accounts/{bank_account_id}/transactions/import",
    tag = "Banking",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("bank_account_id" = Uuid, Path)),
    request_body = ImportBankTransactionsRequest,
    responses((status = 201, description = "Transactions imported with duplicate detection", body = BankTransactionImportResult))
)]
pub async fn import_transactions(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, bank_account_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ImportBankTransactionsRequest>,
) -> Result<(StatusCode, Json<BankTransactionImportResult>), AppError> {
    let res = BankingService::import_transactions(&state.pool, &ctx, org_id, bank_account_id, req)
        .await?;
    Ok((StatusCode::CREATED, Json(res)))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/bank-reconciliations",
    tag = "Banking",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ReconciliationFilter),
    responses((status = 200, description = "List bank reconciliations", body = [BankReconciliation]))
)]
pub async fn list_reconciliations(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Query(filter): Query<ReconciliationFilter>,
) -> Result<Json<Vec<BankReconciliation>>, AppError> {
    let res = BankingService::list_reconciliations(&state.pool, &ctx, org_id, filter).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/bank-reconciliations",
    tag = "Banking",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path)),
    request_body = StartReconciliationRequest,
    responses((status = 201, description = "Reconciliation session started", body = ReconciliationDetail))
)]
pub async fn start_reconciliation(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<StartReconciliationRequest>,
) -> Result<(StatusCode, Json<ReconciliationDetail>), AppError> {
    let res = BankingService::start_reconciliation(&state.pool, &ctx, org_id, req).await?;
    Ok((StatusCode::CREATED, Json(res)))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/bank-reconciliations/{reconciliation_id}",
    tag = "Banking",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("reconciliation_id" = Uuid, Path)),
    responses((status = 200, description = "Reconciliation workspace details", body = ReconciliationDetail))
)]
pub async fn get_reconciliation(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, reconciliation_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<ReconciliationDetail>, AppError> {
    let res =
        BankingService::get_reconciliation(&state.pool, &ctx, org_id, reconciliation_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/bank-reconciliations/{reconciliation_id}/auto-match",
    tag = "Banking",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("reconciliation_id" = Uuid, Path)),
    responses((status = 200, description = "Automatic matching executed", body = ReconciliationDetail))
)]
pub async fn auto_match(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, reconciliation_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<ReconciliationDetail>, AppError> {
    let res = BankingService::auto_match(&state.pool, &ctx, org_id, reconciliation_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/bank-reconciliations/{reconciliation_id}/match",
    tag = "Banking",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("reconciliation_id" = Uuid, Path)),
    request_body = MatchReconciliationRequest,
    responses((status = 200, description = "Bank transaction matched to GL line", body = ReconciliationDetail))
)]
pub async fn match_item(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, reconciliation_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<MatchReconciliationRequest>,
) -> Result<Json<ReconciliationDetail>, AppError> {
    let res = BankingService::match_item(&state.pool, &ctx, org_id, reconciliation_id, req).await?;
    Ok(Json(res))
}

#[utoipa::path(
    delete,
    path = "/api/v1/organizations/{org_id}/bank-reconciliations/{reconciliation_id}/matches/{match_id}",
    tag = "Banking",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("reconciliation_id" = Uuid, Path), ("match_id" = Uuid, Path)),
    responses((status = 200, description = "Match entry removed", body = ReconciliationDetail))
)]
pub async fn unmatch_item(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, reconciliation_id, match_id)): Path<(Uuid, Uuid, Uuid)>,
) -> Result<Json<ReconciliationDetail>, AppError> {
    let res = BankingService::unmatch_item(&state.pool, &ctx, org_id, reconciliation_id, match_id)
        .await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/bank-reconciliations/{reconciliation_id}/adjustments",
    tag = "Banking",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("reconciliation_id" = Uuid, Path)),
    request_body = RecordBankAdjustmentRequest,
    responses((status = 200, description = "Double-entry adjustment journal posted & reconciled", body = ReconciliationDetail))
)]
pub async fn record_adjustment(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, reconciliation_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<RecordBankAdjustmentRequest>,
) -> Result<Json<ReconciliationDetail>, AppError> {
    let res = BankingService::record_adjustment(&state.pool, &ctx, org_id, reconciliation_id, req)
        .await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/bank-reconciliations/{reconciliation_id}/complete",
    tag = "Banking",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("reconciliation_id" = Uuid, Path)),
    responses((status = 200, description = "Reconciliation completed cleanly", body = ReconciliationDetail))
)]
pub async fn complete_reconciliation(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, reconciliation_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<ReconciliationDetail>, AppError> {
    let res = BankingService::complete_reconciliation(&state.pool, &ctx, org_id, reconciliation_id)
        .await?;
    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/bank-rules",
    tag = "Banking",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path)),
    responses((status = 200, description = "Automated bank categorization rules", body = Vec<BankRule>))
)]
pub async fn list_bank_rules(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Vec<BankRule>>, AppError> {
    let res = BankingService::list_bank_rules(&state.pool, &ctx, org_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/bank-rules",
    tag = "Banking",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path)),
    request_body = CreateBankRuleRequest,
    responses((status = 201, description = "Bank rule created", body = BankRule))
)]
pub async fn create_bank_rule(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<CreateBankRuleRequest>,
) -> Result<(StatusCode, Json<BankRule>), AppError> {
    let res = BankingService::create_bank_rule(&state.pool, &ctx, org_id, req).await?;
    Ok((StatusCode::CREATED, Json(res)))
}

#[utoipa::path(
    delete,
    path = "/api/v1/organizations/{org_id}/bank-rules/{rule_id}",
    tag = "Banking",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("rule_id" = Uuid, Path)),
    responses((status = 204, description = "Bank rule deleted"))
)]
pub async fn delete_bank_rule(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, rule_id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, AppError> {
    BankingService::delete_bank_rule(&state.pool, &ctx, org_id, rule_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/bank-accounts/{bank_account_id}/apply-rules",
    tag = "Banking",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("bank_account_id" = Uuid, Path)),
    responses((status = 200, description = "Applied bank rules to unmatched transactions", body = ApplyBankRulesResult))
)]
pub async fn apply_bank_rules(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, bank_account_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<ApplyBankRulesResult>, AppError> {
    let res = BankingService::apply_bank_rules(&state.pool, &ctx, org_id, bank_account_id).await?;
    Ok(Json(res))
}
