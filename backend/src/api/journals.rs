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
use crate::modules::journal_entries::{
    model::{
        CreateJournalRequest, JournalEntry, JournalEntryDetail, JournalFilter,
        JournalValidationResult, ReverseJournalRequest, UpdateJournalRequest,
    },
    service::JournalService,
};

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/journals",
    tag = "Journal Entries",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), JournalFilter, PaginationParams),
    responses((status = 200, description = "Paginated journal entries", body = PaginatedResponse<JournalEntry>))
)]
pub async fn list(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Query(filter): Query<JournalFilter>,
    Query(pagination): Query<PaginationParams>,
) -> Result<Json<PaginatedResponse<JournalEntry>>, AppError> {
    let res = JournalService::list(&state.pool, &ctx, org_id, filter, pagination).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/journals",
    tag = "Journal Entries",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path)),
    request_body = CreateJournalRequest,
    responses((status = 201, description = "Draft journal entry created", body = JournalEntryDetail))
)]
pub async fn create(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<CreateJournalRequest>,
) -> Result<(StatusCode, Json<JournalEntryDetail>), AppError> {
    let res = JournalService::create(&state.pool, &ctx, org_id, req).await?;
    Ok((StatusCode::CREATED, Json(res)))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/journals/{journal_id}",
    tag = "Journal Entries",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("journal_id" = Uuid, Path)),
    responses((status = 200, description = "Journal entry detail", body = JournalEntryDetail))
)]
pub async fn get(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, journal_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<JournalEntryDetail>, AppError> {
    let res = JournalService::get(&state.pool, &ctx, org_id, journal_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    patch,
    path = "/api/v1/organizations/{org_id}/journals/{journal_id}",
    tag = "Journal Entries",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("journal_id" = Uuid, Path)),
    request_body = UpdateJournalRequest,
    responses((status = 200, description = "Draft journal updated", body = JournalEntryDetail))
)]
pub async fn update(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, journal_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<UpdateJournalRequest>,
) -> Result<Json<JournalEntryDetail>, AppError> {
    let res = JournalService::update(&state.pool, &ctx, org_id, journal_id, req).await?;
    Ok(Json(res))
}

#[utoipa::path(
    delete,
    path = "/api/v1/organizations/{org_id}/journals/{journal_id}",
    tag = "Journal Entries",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("journal_id" = Uuid, Path)),
    responses((status = 204, description = "Draft journal deleted"))
)]
pub async fn delete_draft(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, journal_id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, AppError> {
    JournalService::delete_draft(&state.pool, &ctx, org_id, journal_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/journals/{journal_id}/validate",
    tag = "Journal Entries",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("journal_id" = Uuid, Path)),
    responses((status = 200, description = "Validation result", body = JournalValidationResult))
)]
pub async fn validate(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, journal_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<JournalValidationResult>, AppError> {
    let res = JournalService::validate(&state.pool, &ctx, org_id, journal_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/journals/{journal_id}/submit",
    tag = "Journal Entries",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("journal_id" = Uuid, Path)),
    responses((status = 200, description = "Journal submitted for approval", body = JournalEntry))
)]
pub async fn submit(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, journal_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<JournalEntry>, AppError> {
    let res = JournalService::submit(&state.pool, &ctx, org_id, journal_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/journals/{journal_id}/approve",
    tag = "Journal Entries",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("journal_id" = Uuid, Path)),
    responses((status = 200, description = "Journal approved", body = JournalEntry))
)]
pub async fn approve(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, journal_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<JournalEntry>, AppError> {
    let res = JournalService::approve(&state.pool, &ctx, org_id, journal_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/journals/{journal_id}/post",
    tag = "Journal Entries",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("journal_id" = Uuid, Path)),
    responses((status = 200, description = "Journal posted to general ledger", body = JournalEntryDetail))
)]
pub async fn post_journal(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, journal_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<JournalEntryDetail>, AppError> {
    let res = JournalService::post(&state.pool, &ctx, org_id, journal_id).await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/journals/{journal_id}/reverse",
    tag = "Journal Entries",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("journal_id" = Uuid, Path)),
    request_body = ReverseJournalRequest,
    responses((status = 200, description = "Reversing journal entry posted", body = JournalEntryDetail))
)]
pub async fn reverse(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, journal_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ReverseJournalRequest>,
) -> Result<Json<JournalEntryDetail>, AppError> {
    let res = JournalService::reverse(&state.pool, &ctx, org_id, journal_id, req).await?;
    Ok(Json(res))
}
