use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::common::error::AppError;
use crate::middleware::auth::{AppState, AuthenticatedUser};
use crate::modules::recurring::{
    model::{
        CreateRecurringJournalRequest, CreateRecurringTemplateRequest, RecurringJournal,
        RecurringTemplate, RunDueTemplatesRequest, RunDueTemplatesResult,
    },
    service::RecurringService,
};

#[derive(Debug, Default, Deserialize, IntoParams)]
pub struct RecurringFilter {
    pub template_type: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ToggleRecurringRequest {
    pub is_active: bool,
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/recurring-templates",
    tag = "Recurring",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), RecurringFilter),
    responses((status = 200, description = "Recurring invoice & bill templates", body = Vec<RecurringTemplate>))
)]
pub async fn list_templates(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Query(filter): Query<RecurringFilter>,
) -> Result<Json<Vec<RecurringTemplate>>, AppError> {
    let res = RecurringService::list_templates(
        &state.pool,
        &ctx,
        org_id,
        filter.template_type.as_deref(),
    )
    .await?;
    Ok(Json(res))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/recurring-templates",
    tag = "Recurring",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path)),
    request_body = CreateRecurringTemplateRequest,
    responses((status = 201, description = "Recurring template created", body = RecurringTemplate))
)]
pub async fn create_template(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<CreateRecurringTemplateRequest>,
) -> Result<(StatusCode, Json<RecurringTemplate>), AppError> {
    let res = RecurringService::create_template(&state.pool, &ctx, org_id, req).await?;
    Ok((StatusCode::CREATED, Json(res)))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/recurring-templates/{template_id}/toggle",
    tag = "Recurring",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("template_id" = Uuid, Path)),
    request_body = ToggleRecurringRequest,
    responses((status = 200, description = "Recurring template updated", body = RecurringTemplate))
)]
pub async fn toggle_template(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, template_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ToggleRecurringRequest>,
) -> Result<Json<RecurringTemplate>, AppError> {
    let res =
        RecurringService::toggle_template(&state.pool, &ctx, org_id, template_id, req.is_active)
            .await?;
    Ok(Json(res))
}

#[utoipa::path(
    delete,
    path = "/api/v1/organizations/{org_id}/recurring-templates/{template_id}",
    tag = "Recurring",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path), ("template_id" = Uuid, Path)),
    responses((status = 204, description = "Recurring template deleted"))
)]
pub async fn delete_template(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, template_id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, AppError> {
    RecurringService::delete_template(&state.pool, &ctx, org_id, template_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/recurring-templates/run-due",
    tag = "Recurring",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path)),
    request_body = RunDueTemplatesRequest,
    responses((status = 200, description = "Due recurring schedules executed", body = RunDueTemplatesResult))
)]
pub async fn run_due_templates(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    body: Option<Json<RunDueTemplatesRequest>>,
) -> Result<Json<RunDueTemplatesResult>, AppError> {
    let as_of = body.and_then(|b| b.0.as_of_date);
    let mut res = RecurringService::run_due_templates(&state.pool, &ctx, org_id, as_of).await?;
    let rj = RecurringService::run_due_recurring_journals(&state.pool, &ctx, org_id, as_of).await?;
    res.generated_count += rj.generated_count;
    res.generated.extend(rj.generated);
    Ok(Json(res))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/recurring-journals",
    tag = "Recurring",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path)),
    responses((status = 200, description = "Recurring journal schedules", body = [RecurringJournal]))
)]
pub async fn list_recurring_journals(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Vec<RecurringJournal>>, AppError> {
    Ok(Json(
        RecurringService::list_recurring_journals(&state.pool, &ctx, org_id).await?,
    ))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/recurring-journals",
    tag = "Recurring",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path)),
    request_body = CreateRecurringJournalRequest,
    responses((status = 201, description = "Recurring journal created", body = RecurringJournal))
)]
pub async fn create_recurring_journal(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<CreateRecurringJournalRequest>,
) -> Result<(StatusCode, Json<RecurringJournal>), AppError> {
    Ok((
        StatusCode::CREATED,
        Json(RecurringService::create_recurring_journal(&state.pool, &ctx, org_id, req).await?),
    ))
}
