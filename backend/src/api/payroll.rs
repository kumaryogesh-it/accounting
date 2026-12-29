use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use serde::Deserialize;
use uuid::Uuid;

use crate::common::error::AppError;
use crate::middleware::auth::{AppState, AuthenticatedUser};
use crate::modules::payroll::{
    model::{
        CreateEmployeeRequest, CreatePayrollRunRequest, Employee, PayPayrollRunRequest, PayrollRun,
        PayrollRunDetail, PayrollSummary, UpdateEmployeeRequest,
    },
    service::PayrollService,
};

#[derive(Deserialize)]
pub struct EmployeeListQuery {
    pub status: Option<String>,
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/payroll/employees",
    tag = "Payroll",
    security(("bearer_auth" = [])),
    params(
        ("org_id" = Uuid, Path, description = "Organization ID"),
        ("status" = Option<String>, Query, description = "Filter by employee status")
    ),
    responses((status = 200, description = "Employees", body = Vec<Employee>))
)]
pub async fn list_employees(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Query(query): Query<EmployeeListQuery>,
) -> Result<Json<Vec<Employee>>, AppError> {
    let items =
        PayrollService::list_employees(&state.pool, &ctx, org_id, query.status.as_deref()).await?;
    Ok(Json(items))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/payroll/employees",
    tag = "Payroll",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID")),
    request_body = CreateEmployeeRequest,
    responses((status = 201, description = "Employee created", body = Employee))
)]
pub async fn create_employee(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<CreateEmployeeRequest>,
) -> Result<(StatusCode, Json<Employee>), AppError> {
    let emp = PayrollService::create_employee(&state.pool, &ctx, org_id, req).await?;
    Ok((StatusCode::CREATED, Json(emp)))
}

#[utoipa::path(
    put,
    path = "/api/v1/organizations/{org_id}/payroll/employees/{employee_id}",
    tag = "Payroll",
    security(("bearer_auth" = [])),
    params(
        ("org_id" = Uuid, Path, description = "Organization ID"),
        ("employee_id" = Uuid, Path, description = "Employee ID")
    ),
    request_body = UpdateEmployeeRequest,
    responses((status = 200, description = "Employee updated", body = Employee))
)]
pub async fn update_employee(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, employee_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<UpdateEmployeeRequest>,
) -> Result<Json<Employee>, AppError> {
    let emp = PayrollService::update_employee(&state.pool, &ctx, org_id, employee_id, req).await?;
    Ok(Json(emp))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/payroll/runs",
    tag = "Payroll",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID")),
    responses((status = 200, description = "Payroll runs", body = Vec<PayrollRun>))
)]
pub async fn list_runs(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Vec<PayrollRun>>, AppError> {
    let runs = PayrollService::list_runs(&state.pool, &ctx, org_id).await?;
    Ok(Json(runs))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/payroll/runs/{run_id}",
    tag = "Payroll",
    security(("bearer_auth" = [])),
    params(
        ("org_id" = Uuid, Path, description = "Organization ID"),
        ("run_id" = Uuid, Path, description = "Payroll run ID")
    ),
    responses((status = 200, description = "Payroll run detail", body = PayrollRunDetail))
)]
pub async fn get_run(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, run_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<PayrollRunDetail>, AppError> {
    let detail = PayrollService::get_run(&state.pool, &ctx, org_id, run_id).await?;
    Ok(Json(detail))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/payroll/runs",
    tag = "Payroll",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID")),
    request_body = CreatePayrollRunRequest,
    responses((status = 201, description = "Draft payroll run created", body = PayrollRunDetail))
)]
pub async fn create_run(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<CreatePayrollRunRequest>,
) -> Result<(StatusCode, Json<PayrollRunDetail>), AppError> {
    let detail = PayrollService::create_run(&state.pool, &ctx, org_id, req).await?;
    Ok((StatusCode::CREATED, Json(detail)))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/payroll/runs/{run_id}/approve",
    tag = "Payroll",
    security(("bearer_auth" = [])),
    params(
        ("org_id" = Uuid, Path, description = "Organization ID"),
        ("run_id" = Uuid, Path, description = "Payroll run ID")
    ),
    responses((status = 200, description = "Payroll run approved and accrual posted", body = PayrollRunDetail))
)]
pub async fn approve_run(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, run_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<PayrollRunDetail>, AppError> {
    let detail = PayrollService::approve_run(&state.pool, &ctx, org_id, run_id).await?;
    Ok(Json(detail))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/payroll/runs/{run_id}/pay",
    tag = "Payroll",
    security(("bearer_auth" = [])),
    params(
        ("org_id" = Uuid, Path, description = "Organization ID"),
        ("run_id" = Uuid, Path, description = "Payroll run ID")
    ),
    request_body = PayPayrollRunRequest,
    responses((status = 200, description = "Payroll run paid and disbursement posted", body = PayrollRunDetail))
)]
pub async fn pay_run(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, run_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<PayPayrollRunRequest>,
) -> Result<Json<PayrollRunDetail>, AppError> {
    let detail = PayrollService::pay_run(&state.pool, &ctx, org_id, run_id, req).await?;
    Ok(Json(detail))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/payroll/runs/{run_id}/cancel",
    tag = "Payroll",
    security(("bearer_auth" = [])),
    params(
        ("org_id" = Uuid, Path, description = "Organization ID"),
        ("run_id" = Uuid, Path, description = "Payroll run ID")
    ),
    responses((status = 200, description = "Payroll run cancelled", body = PayrollRunDetail))
)]
pub async fn cancel_run(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, run_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<PayrollRunDetail>, AppError> {
    let detail = PayrollService::cancel_run(&state.pool, &ctx, org_id, run_id).await?;
    Ok(Json(detail))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/payroll/summary",
    tag = "Payroll",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID")),
    responses((status = 200, description = "Payroll KPI summary", body = PayrollSummary))
)]
pub async fn get_summary(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
) -> Result<Json<PayrollSummary>, AppError> {
    let res = PayrollService::get_summary(&state.pool, &ctx, org_id).await?;
    Ok(Json(res))
}
