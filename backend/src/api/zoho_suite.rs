use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use chrono::NaiveDate;
use serde::Deserialize;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::common::error::AppError;
use crate::middleware::auth::{AppState, AuthenticatedUser};
use crate::modules::{
    accounts_receivable::model::InvoiceDetail,
    automation_compliance::{
        model::{
            CreatePortalTokenRequest, CreatePortalTokenResponse, CreateScheduledReportRequest,
            CreateWorkflowRuleRequest, DeductTdsRequest, DepositTdsRequest,
            GenerateIndiaComplianceDocRequest, Gstr2bReconciliation, Gstr2bReconciliationDetail,
            IndiaEInvoiceRecord, PortalComment, PortalCommentRequest, PortalPayInvoiceRequest,
            PortalTokenRecord, PortalWorkspace, ReconcileGstr2bRequest, ScheduledReport,
            TdsDeduction, TdsSectionSpec, WorkflowExecution, WorkflowRule,
        },
        service::AutomationComplianceService,
    },
    controls::{
        model::{
            AssignJournalTagsRequest, BulkRecategorizeRequest, BulkRecategorizeResult,
            CreateReportingTagRequest, CreateTagValueInput, CsvImportRequest, ImportJobResult,
            ImportPreviewResult, JournalLineTagView, ModuleLock, ReportingTagValue,
            ReportingTagWithValues, SetModuleLockRequest,
        },
        service::ControlsService,
    },
    documents::model::{DocumentDetail, UploadDocumentRequest},
    operations::{
        model::{
            CreateExpenseClaimRequest, CreateInventoryAdjustmentRequest, CreatePriceListRequest,
            ExpenseClaim, ExpenseClaimDetail, InventoryAdjustment, InventoryAdjustmentDetail,
            PriceListDetail, ReimburseExpenseRequest, ResolvedItemPrice,
        },
        service::OperationsService,
    },
    projects_orders::{
        model::{
            ApplyRetainerRequest, BillTimeEntriesRequest, CollectRetainerRequest,
            CreateDeliveryChallanRequest, CreateProjectRequest, CreateRetainerRequest,
            CreateSalesOrderRequest, DeliveryChallan, DeliveryChallanDetail, LogTimeEntryRequest,
            Project, ProjectProfitabilitySummary, RetainerInvoice, SalesOrder, SalesOrderDetail,
            TimeEntry,
        },
        service::ProjectsOrdersService,
    },
};

#[derive(Debug, Default, Deserialize, ToSchema)]
pub struct OptionalDateBody {
    pub issue_date: Option<NaiveDate>,
    pub as_of_date: Option<NaiveDate>,
}

#[derive(Debug, Deserialize)]
pub struct PriceResolveQuery {
    pub item_id: Uuid,
}

// =============================================================================
// Milestone A: Reporting Tags, Module Locks, CSV Importer, Bulk Reclassify
// =============================================================================

#[utoipa::path(get, path = "/api/v1/organizations/{org_id}/reporting-tags", tag = "Controls", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path)), responses((status = 200, body = [ReportingTagWithValues])))]
pub async fn list_reporting_tags(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Vec<ReportingTagWithValues>>, AppError> {
    Ok(Json(
        ControlsService::list_tags(&state.pool, &ctx, org_id).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/organizations/{org_id}/reporting-tags", tag = "Controls", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path)), request_body = CreateReportingTagRequest, responses((status = 201, body = ReportingTagWithValues)))]
pub async fn create_reporting_tag(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<CreateReportingTagRequest>,
) -> Result<(StatusCode, Json<ReportingTagWithValues>), AppError> {
    Ok((
        StatusCode::CREATED,
        Json(ControlsService::create_tag(&state.pool, &ctx, org_id, req).await?),
    ))
}

#[utoipa::path(post, path = "/api/v1/organizations/{org_id}/reporting-tags/{tag_id}/values", tag = "Controls", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path), ("tag_id" = Uuid, Path)), request_body = CreateTagValueInput, responses((status = 201, body = ReportingTagValue)))]
pub async fn add_reporting_tag_value(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, tag_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<CreateTagValueInput>,
) -> Result<(StatusCode, Json<ReportingTagValue>), AppError> {
    Ok((
        StatusCode::CREATED,
        Json(ControlsService::add_tag_value(&state.pool, &ctx, org_id, tag_id, req).await?),
    ))
}

#[utoipa::path(get, path = "/api/v1/organizations/{org_id}/journals/{journal_id}/tags", tag = "Controls", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path), ("journal_id" = Uuid, Path)), responses((status = 200, body = [JournalLineTagView])))]
pub async fn get_journal_tags(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, journal_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Vec<JournalLineTagView>>, AppError> {
    Ok(Json(
        ControlsService::get_journal_tags(&state.pool, &ctx, org_id, journal_id).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/organizations/{org_id}/journals/{journal_id}/tags", tag = "Controls", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path), ("journal_id" = Uuid, Path)), request_body = AssignJournalTagsRequest, responses((status = 200, body = [JournalLineTagView])))]
pub async fn assign_journal_tags(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, journal_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<AssignJournalTagsRequest>,
) -> Result<Json<Vec<JournalLineTagView>>, AppError> {
    Ok(Json(
        ControlsService::assign_journal_line_tags(&state.pool, &ctx, org_id, journal_id, req)
            .await?,
    ))
}

#[utoipa::path(get, path = "/api/v1/organizations/{org_id}/module-locks", tag = "Controls", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path)), responses((status = 200, body = [ModuleLock])))]
pub async fn list_module_locks(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Vec<ModuleLock>>, AppError> {
    Ok(Json(
        ControlsService::list_module_locks(&state.pool, &ctx, org_id).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/organizations/{org_id}/module-locks", tag = "Controls", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path)), request_body = SetModuleLockRequest, responses((status = 200, body = ModuleLock)))]
pub async fn set_module_lock(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<SetModuleLockRequest>,
) -> Result<Json<ModuleLock>, AppError> {
    Ok(Json(
        ControlsService::set_module_lock(&state.pool, &ctx, org_id, req).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/organizations/{org_id}/accounts/bulk-recategorize", tag = "Controls", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path)), request_body = BulkRecategorizeRequest, responses((status = 201, body = BulkRecategorizeResult)))]
pub async fn bulk_recategorize(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<BulkRecategorizeRequest>,
) -> Result<(StatusCode, Json<BulkRecategorizeResult>), AppError> {
    Ok((
        StatusCode::CREATED,
        Json(ControlsService::bulk_recategorize_account(&state.pool, &ctx, org_id, req).await?),
    ))
}

#[utoipa::path(post, path = "/api/v1/organizations/{org_id}/import/preview", tag = "Controls", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path)), request_body = CsvImportRequest, responses((status = 200, body = ImportPreviewResult)))]
pub async fn preview_csv_import(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<CsvImportRequest>,
) -> Result<Json<ImportPreviewResult>, AppError> {
    Ok(Json(
        ControlsService::preview_csv_import(&state.pool, &ctx, org_id, req).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/organizations/{org_id}/import/execute", tag = "Controls", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path)), request_body = CsvImportRequest, responses((status = 201, body = ImportJobResult)))]
pub async fn execute_csv_import(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<CsvImportRequest>,
) -> Result<(StatusCode, Json<ImportJobResult>), AppError> {
    Ok((
        StatusCode::CREATED,
        Json(ControlsService::execute_csv_import(&state.pool, &ctx, org_id, req).await?),
    ))
}

// =============================================================================
// Milestone B: Price Lists, Inventory Adjustments, Expense Claims
// =============================================================================

#[utoipa::path(get, path = "/api/v1/organizations/{org_id}/price-lists", tag = "Operations", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path)), responses((status = 200, body = [PriceListDetail])))]
pub async fn list_price_lists(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Vec<PriceListDetail>>, AppError> {
    Ok(Json(
        OperationsService::list_price_lists(&state.pool, &ctx, org_id).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/organizations/{org_id}/price-lists", tag = "Operations", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path)), request_body = CreatePriceListRequest, responses((status = 201, body = PriceListDetail)))]
pub async fn create_price_list(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<CreatePriceListRequest>,
) -> Result<(StatusCode, Json<PriceListDetail>), AppError> {
    Ok((
        StatusCode::CREATED,
        Json(OperationsService::create_price_list(&state.pool, &ctx, org_id, req).await?),
    ))
}

#[utoipa::path(get, path = "/api/v1/organizations/{org_id}/price-lists/{price_list_id}/resolve", tag = "Operations", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path), ("price_list_id" = Uuid, Path)), responses((status = 200, body = ResolvedItemPrice)))]
pub async fn resolve_price_list_item(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, price_list_id)): Path<(Uuid, Uuid)>,
    Query(q): Query<PriceResolveQuery>,
) -> Result<Json<ResolvedItemPrice>, AppError> {
    Ok(Json(
        OperationsService::resolve_item_price(&state.pool, &ctx, org_id, price_list_id, q.item_id)
            .await?,
    ))
}

#[utoipa::path(get, path = "/api/v1/organizations/{org_id}/inventory/adjustments", tag = "Operations", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path)), responses((status = 200, body = [InventoryAdjustment])))]
pub async fn list_inventory_adjustments(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Vec<InventoryAdjustment>>, AppError> {
    Ok(Json(
        OperationsService::list_adjustments(&state.pool, &ctx, org_id).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/organizations/{org_id}/inventory/adjustments", tag = "Operations", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path)), request_body = CreateInventoryAdjustmentRequest, responses((status = 201, body = InventoryAdjustmentDetail)))]
pub async fn create_inventory_adjustment(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<CreateInventoryAdjustmentRequest>,
) -> Result<(StatusCode, Json<InventoryAdjustmentDetail>), AppError> {
    Ok((
        StatusCode::CREATED,
        Json(OperationsService::create_adjustment(&state.pool, &ctx, org_id, req).await?),
    ))
}

#[utoipa::path(get, path = "/api/v1/organizations/{org_id}/expense-claims", tag = "Operations", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path)), responses((status = 200, body = [ExpenseClaim])))]
pub async fn list_expense_claims(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Vec<ExpenseClaim>>, AppError> {
    Ok(Json(
        OperationsService::list_expense_claims(&state.pool, &ctx, org_id).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/organizations/{org_id}/expense-claims", tag = "Operations", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path)), request_body = CreateExpenseClaimRequest, responses((status = 201, body = ExpenseClaimDetail)))]
pub async fn create_expense_claim(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<CreateExpenseClaimRequest>,
) -> Result<(StatusCode, Json<ExpenseClaimDetail>), AppError> {
    Ok((
        StatusCode::CREATED,
        Json(OperationsService::create_expense_claim(&state.pool, &ctx, org_id, req).await?),
    ))
}

#[utoipa::path(post, path = "/api/v1/organizations/{org_id}/expense-claims/{claim_id}/approve", tag = "Operations", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path), ("claim_id" = Uuid, Path)), responses((status = 200, body = ExpenseClaimDetail)))]
pub async fn approve_expense_claim(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, claim_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<ExpenseClaimDetail>, AppError> {
    Ok(Json(
        OperationsService::approve_expense_claim(&state.pool, &ctx, org_id, claim_id).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/organizations/{org_id}/expense-claims/{claim_id}/reimburse", tag = "Operations", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path), ("claim_id" = Uuid, Path)), request_body = ReimburseExpenseRequest, responses((status = 200, body = ExpenseClaimDetail)))]
pub async fn reimburse_expense_claim(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, claim_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ReimburseExpenseRequest>,
) -> Result<Json<ExpenseClaimDetail>, AppError> {
    Ok(Json(
        OperationsService::reimburse_expense_claim(&state.pool, &ctx, org_id, claim_id, req)
            .await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/organizations/{org_id}/expense-claims/{claim_id}/convert-to-invoice", tag = "Operations", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path), ("claim_id" = Uuid, Path)), request_body = OptionalDateBody, responses((status = 201, body = InvoiceDetail)))]
pub async fn bill_expense_claim(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, claim_id)): Path<(Uuid, Uuid)>,
    body: Option<Json<OptionalDateBody>>,
) -> Result<(StatusCode, Json<InvoiceDetail>), AppError> {
    let issue_date = body.and_then(|b| b.0.issue_date);
    Ok((
        StatusCode::CREATED,
        Json(
            OperationsService::convert_billable_expense_to_invoice(
                &state.pool,
                &ctx,
                org_id,
                claim_id,
                issue_date,
            )
            .await?,
        ),
    ))
}

// =============================================================================
// Milestone C: Projects/Time, Sales Orders, Delivery Challans, Retainers
// =============================================================================

#[utoipa::path(get, path = "/api/v1/organizations/{org_id}/projects", tag = "Projects & Orders", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path)), responses((status = 200, body = [Project])))]
pub async fn list_projects(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Vec<Project>>, AppError> {
    Ok(Json(
        ProjectsOrdersService::list_projects(&state.pool, &ctx, org_id).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/organizations/{org_id}/projects", tag = "Projects & Orders", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path)), request_body = CreateProjectRequest, responses((status = 201, body = Project)))]
pub async fn create_project(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<CreateProjectRequest>,
) -> Result<(StatusCode, Json<Project>), AppError> {
    Ok((
        StatusCode::CREATED,
        Json(ProjectsOrdersService::create_project(&state.pool, &ctx, org_id, req).await?),
    ))
}

#[utoipa::path(get, path = "/api/v1/organizations/{org_id}/projects/{project_id}/time-entries", tag = "Projects & Orders", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path), ("project_id" = Uuid, Path)), responses((status = 200, body = [TimeEntry])))]
pub async fn list_time_entries(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, project_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<Vec<TimeEntry>>, AppError> {
    Ok(Json(
        ProjectsOrdersService::list_time_entries(&state.pool, &ctx, org_id, project_id).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/organizations/{org_id}/projects/{project_id}/time-entries", tag = "Projects & Orders", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path), ("project_id" = Uuid, Path)), request_body = LogTimeEntryRequest, responses((status = 201, body = TimeEntry)))]
pub async fn log_time_entry(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, project_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<LogTimeEntryRequest>,
) -> Result<(StatusCode, Json<TimeEntry>), AppError> {
    Ok((
        StatusCode::CREATED,
        Json(
            ProjectsOrdersService::log_time_entry(&state.pool, &ctx, org_id, project_id, req)
                .await?,
        ),
    ))
}

#[utoipa::path(get, path = "/api/v1/organizations/{org_id}/projects/{project_id}/profitability", tag = "Projects & Orders", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path), ("project_id" = Uuid, Path)), responses((status = 200, body = ProjectProfitabilitySummary)))]
pub async fn get_project_profitability(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, project_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<ProjectProfitabilitySummary>, AppError> {
    Ok(Json(
        ProjectsOrdersService::get_project_profitability(&state.pool, &ctx, org_id, project_id)
            .await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/organizations/{org_id}/projects/{project_id}/bill-time", tag = "Projects & Orders", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path), ("project_id" = Uuid, Path)), request_body = BillTimeEntriesRequest, responses((status = 201, body = InvoiceDetail)))]
pub async fn bill_project_time(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, project_id)): Path<(Uuid, Uuid)>,
    body: Option<Json<BillTimeEntriesRequest>>,
) -> Result<(StatusCode, Json<InvoiceDetail>), AppError> {
    Ok((
        StatusCode::CREATED,
        Json(
            ProjectsOrdersService::bill_project_time_entries(
                &state.pool,
                &ctx,
                org_id,
                project_id,
                body.map(|b| b.0).unwrap_or_default(),
            )
            .await?,
        ),
    ))
}

#[utoipa::path(get, path = "/api/v1/organizations/{org_id}/sales-orders", tag = "Projects & Orders", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path)), responses((status = 200, body = [SalesOrder])))]
pub async fn list_sales_orders(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Vec<SalesOrder>>, AppError> {
    Ok(Json(
        ProjectsOrdersService::list_sales_orders(&state.pool, &ctx, org_id).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/organizations/{org_id}/sales-orders", tag = "Projects & Orders", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path)), request_body = CreateSalesOrderRequest, responses((status = 201, body = SalesOrderDetail)))]
pub async fn create_sales_order(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<CreateSalesOrderRequest>,
) -> Result<(StatusCode, Json<SalesOrderDetail>), AppError> {
    Ok((
        StatusCode::CREATED,
        Json(ProjectsOrdersService::create_sales_order(&state.pool, &ctx, org_id, req).await?),
    ))
}

#[utoipa::path(post, path = "/api/v1/organizations/{org_id}/sales-orders/{so_id}/confirm", tag = "Projects & Orders", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path), ("so_id" = Uuid, Path)), responses((status = 200, body = SalesOrderDetail)))]
pub async fn confirm_sales_order(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, so_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<SalesOrderDetail>, AppError> {
    Ok(Json(
        ProjectsOrdersService::confirm_sales_order(&state.pool, &ctx, org_id, so_id).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/organizations/{org_id}/sales-orders/{so_id}/convert", tag = "Projects & Orders", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path), ("so_id" = Uuid, Path)), request_body = OptionalDateBody, responses((status = 201, body = InvoiceDetail)))]
pub async fn convert_sales_order(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, so_id)): Path<(Uuid, Uuid)>,
    body: Option<Json<OptionalDateBody>>,
) -> Result<(StatusCode, Json<InvoiceDetail>), AppError> {
    Ok((
        StatusCode::CREATED,
        Json(
            ProjectsOrdersService::convert_sales_order_to_invoice(
                &state.pool,
                &ctx,
                org_id,
                so_id,
                body.and_then(|b| b.0.issue_date),
            )
            .await?,
        ),
    ))
}

#[utoipa::path(get, path = "/api/v1/organizations/{org_id}/delivery-challans", tag = "Projects & Orders", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path)), responses((status = 200, body = [DeliveryChallan])))]
pub async fn list_delivery_challans(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Vec<DeliveryChallan>>, AppError> {
    Ok(Json(
        ProjectsOrdersService::list_challans(&state.pool, &ctx, org_id).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/organizations/{org_id}/delivery-challans", tag = "Projects & Orders", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path)), request_body = CreateDeliveryChallanRequest, responses((status = 201, body = DeliveryChallanDetail)))]
pub async fn create_delivery_challan(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<CreateDeliveryChallanRequest>,
) -> Result<(StatusCode, Json<DeliveryChallanDetail>), AppError> {
    Ok((
        StatusCode::CREATED,
        Json(ProjectsOrdersService::create_challan(&state.pool, &ctx, org_id, req).await?),
    ))
}

#[utoipa::path(post, path = "/api/v1/organizations/{org_id}/delivery-challans/{challan_id}/dispatch", tag = "Projects & Orders", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path), ("challan_id" = Uuid, Path)), responses((status = 200, body = DeliveryChallanDetail)))]
pub async fn dispatch_delivery_challan(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, challan_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<DeliveryChallanDetail>, AppError> {
    Ok(Json(
        ProjectsOrdersService::dispatch_challan(&state.pool, &ctx, org_id, challan_id).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/organizations/{org_id}/delivery-challans/{challan_id}/convert", tag = "Projects & Orders", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path), ("challan_id" = Uuid, Path)), request_body = OptionalDateBody, responses((status = 201, body = InvoiceDetail)))]
pub async fn convert_delivery_challan(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, challan_id)): Path<(Uuid, Uuid)>,
    body: Option<Json<OptionalDateBody>>,
) -> Result<(StatusCode, Json<InvoiceDetail>), AppError> {
    Ok((
        StatusCode::CREATED,
        Json(
            ProjectsOrdersService::convert_challan_to_invoice(
                &state.pool,
                &ctx,
                org_id,
                challan_id,
                body.and_then(|b| b.0.issue_date),
            )
            .await?,
        ),
    ))
}

#[utoipa::path(get, path = "/api/v1/organizations/{org_id}/retainer-invoices", tag = "Projects & Orders", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path)), responses((status = 200, body = [RetainerInvoice])))]
pub async fn list_retainers(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Vec<RetainerInvoice>>, AppError> {
    Ok(Json(
        ProjectsOrdersService::list_retainers(&state.pool, &ctx, org_id).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/organizations/{org_id}/retainer-invoices", tag = "Projects & Orders", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path)), request_body = CreateRetainerRequest, responses((status = 201, body = RetainerInvoice)))]
pub async fn create_retainer(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<CreateRetainerRequest>,
) -> Result<(StatusCode, Json<RetainerInvoice>), AppError> {
    Ok((
        StatusCode::CREATED,
        Json(ProjectsOrdersService::create_retainer(&state.pool, &ctx, org_id, req).await?),
    ))
}

#[utoipa::path(post, path = "/api/v1/organizations/{org_id}/retainer-invoices/{retainer_id}/collect", tag = "Projects & Orders", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path), ("retainer_id" = Uuid, Path)), request_body = CollectRetainerRequest, responses((status = 200, body = RetainerInvoice)))]
pub async fn collect_retainer(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, retainer_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<CollectRetainerRequest>,
) -> Result<Json<RetainerInvoice>, AppError> {
    Ok(Json(
        ProjectsOrdersService::collect_retainer(&state.pool, &ctx, org_id, retainer_id, req)
            .await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/organizations/{org_id}/retainer-invoices/{retainer_id}/apply", tag = "Projects & Orders", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path), ("retainer_id" = Uuid, Path)), request_body = ApplyRetainerRequest, responses((status = 200, body = RetainerInvoice)))]
pub async fn apply_retainer(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, retainer_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ApplyRetainerRequest>,
) -> Result<Json<RetainerInvoice>, AppError> {
    Ok(Json(
        ProjectsOrdersService::apply_retainer_to_invoice(
            &state.pool,
            &ctx,
            org_id,
            retainer_id,
            req,
        )
        .await?,
    ))
}

// =============================================================================
// Milestone D: Workflows, Scheduled Reports, Portals & India Compliance
// =============================================================================

#[utoipa::path(get, path = "/api/v1/organizations/{org_id}/workflows", tag = "Automation & Compliance", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path)), responses((status = 200, body = [WorkflowRule])))]
pub async fn list_workflow_rules(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Vec<WorkflowRule>>, AppError> {
    Ok(Json(
        AutomationComplianceService::list_workflow_rules(&state.pool, &ctx, org_id).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/organizations/{org_id}/workflows", tag = "Automation & Compliance", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path)), request_body = CreateWorkflowRuleRequest, responses((status = 201, body = WorkflowRule)))]
pub async fn create_workflow_rule(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<CreateWorkflowRuleRequest>,
) -> Result<(StatusCode, Json<WorkflowRule>), AppError> {
    Ok((
        StatusCode::CREATED,
        Json(
            AutomationComplianceService::create_workflow_rule(&state.pool, &ctx, org_id, req)
                .await?,
        ),
    ))
}

#[utoipa::path(post, path = "/api/v1/organizations/{org_id}/workflows/{rule_id}/execute", tag = "Automation & Compliance", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path), ("rule_id" = Uuid, Path)), request_body = OptionalDateBody, responses((status = 200, body = WorkflowExecution)))]
pub async fn execute_workflow_rule(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, rule_id)): Path<(Uuid, Uuid)>,
    body: Option<Json<OptionalDateBody>>,
) -> Result<Json<WorkflowExecution>, AppError> {
    Ok(Json(
        AutomationComplianceService::execute_workflow_rule(
            &state.pool,
            &ctx,
            org_id,
            rule_id,
            body.and_then(|b| b.0.as_of_date),
        )
        .await?,
    ))
}

#[utoipa::path(get, path = "/api/v1/organizations/{org_id}/scheduled-reports", tag = "Automation & Compliance", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path)), responses((status = 200, body = [ScheduledReport])))]
pub async fn list_scheduled_reports(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Vec<ScheduledReport>>, AppError> {
    Ok(Json(
        AutomationComplianceService::list_scheduled_reports(&state.pool, &ctx, org_id).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/organizations/{org_id}/scheduled-reports", tag = "Automation & Compliance", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path)), request_body = CreateScheduledReportRequest, responses((status = 201, body = ScheduledReport)))]
pub async fn create_scheduled_report(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<CreateScheduledReportRequest>,
) -> Result<(StatusCode, Json<ScheduledReport>), AppError> {
    Ok((
        StatusCode::CREATED,
        Json(
            AutomationComplianceService::create_scheduled_report(&state.pool, &ctx, org_id, req)
                .await?,
        ),
    ))
}

#[utoipa::path(post, path = "/api/v1/organizations/{org_id}/scheduled-reports/run-due", tag = "Automation & Compliance", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path)), request_body = OptionalDateBody, responses((status = 200, body = [ScheduledReport])))]
pub async fn run_scheduled_reports(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    body: Option<Json<OptionalDateBody>>,
) -> Result<Json<Vec<ScheduledReport>>, AppError> {
    Ok(Json(
        AutomationComplianceService::run_due_scheduled_reports(
            &state.pool,
            &ctx,
            org_id,
            body.and_then(|b| b.0.as_of_date),
        )
        .await?,
    ))
}

#[utoipa::path(get, path = "/api/v1/organizations/{org_id}/portals", tag = "Automation & Compliance", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path)), responses((status = 200, body = [PortalTokenRecord])))]
pub async fn list_portal_tokens(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Vec<PortalTokenRecord>>, AppError> {
    Ok(Json(
        AutomationComplianceService::list_portal_tokens(&state.pool, &ctx, org_id).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/organizations/{org_id}/portals", tag = "Automation & Compliance", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path)), request_body = CreatePortalTokenRequest, responses((status = 201, body = CreatePortalTokenResponse)))]
pub async fn create_portal_token(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<CreatePortalTokenRequest>,
) -> Result<(StatusCode, Json<CreatePortalTokenResponse>), AppError> {
    Ok((
        StatusCode::CREATED,
        Json(
            AutomationComplianceService::create_portal_token(&state.pool, &ctx, org_id, req)
                .await?,
        ),
    ))
}

#[utoipa::path(post, path = "/api/v1/organizations/{org_id}/portals/{token_id}/revoke", tag = "Automation & Compliance", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path), ("token_id" = Uuid, Path)), responses((status = 204)))]
pub async fn revoke_portal_token(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, token_id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, AppError> {
    AutomationComplianceService::revoke_portal_token(&state.pool, &ctx, org_id, token_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/api/v1/portal/{token}", tag = "Portals", params(("token" = String, Path)), responses((status = 200, body = PortalWorkspace)))]
pub async fn get_portal_workspace(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> Result<Json<PortalWorkspace>, AppError> {
    Ok(Json(
        AutomationComplianceService::get_portal_workspace(&state.pool, &token).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/portal/{token}/comments", tag = "Portals", params(("token" = String, Path)), request_body = PortalCommentRequest, responses((status = 201, body = PortalComment)))]
pub async fn portal_add_comment(
    State(state): State<AppState>,
    Path(token): Path<String>,
    Json(req): Json<PortalCommentRequest>,
) -> Result<(StatusCode, Json<PortalComment>), AppError> {
    Ok((
        StatusCode::CREATED,
        Json(AutomationComplianceService::portal_add_comment(&state.pool, &token, req).await?),
    ))
}

#[utoipa::path(post, path = "/api/v1/portal/{token}/quotes/{quote_id}/accept", tag = "Portals", params(("token" = String, Path), ("quote_id" = Uuid, Path)), responses((status = 200)))]
pub async fn portal_accept_quote(
    State(state): State<AppState>,
    Path((token, quote_id)): Path<(String, Uuid)>,
) -> Result<Json<serde_json::Value>, AppError> {
    Ok(Json(
        AutomationComplianceService::portal_accept_quote(&state.pool, &token, quote_id).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/portal/{token}/pay-invoice", tag = "Portals", params(("token" = String, Path)), request_body = PortalPayInvoiceRequest, responses((status = 200)))]
pub async fn portal_pay_invoice(
    State(state): State<AppState>,
    Path(token): Path<String>,
    Json(req): Json<PortalPayInvoiceRequest>,
) -> Result<Json<serde_json::Value>, AppError> {
    Ok(Json(
        AutomationComplianceService::portal_pay_invoice(&state.pool, &token, req).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/portal/{token}/upload-bill", tag = "Portals", params(("token" = String, Path)), request_body = UploadDocumentRequest, responses((status = 201, body = DocumentDetail)))]
pub async fn portal_upload_bill(
    State(state): State<AppState>,
    Path(token): Path<String>,
    Json(req): Json<UploadDocumentRequest>,
) -> Result<(StatusCode, Json<DocumentDetail>), AppError> {
    use base64::Engine as _;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(req.content_base64.trim())
        .map_err(|e| AppError::Validation(format!("Invalid base64 payload: {}", e)))?;
    let res = AutomationComplianceService::portal_upload_vendor_bill(
        &state.pool,
        &state.config,
        &token,
        &req.file_name,
        req.mime_type.as_deref(),
        bytes,
    )
    .await?;
    Ok((StatusCode::CREATED, Json(res)))
}

#[utoipa::path(get, path = "/api/v1/tax/india/tds-sections", tag = "India Compliance", security(("bearer_auth" = [])), responses((status = 200, body = [TdsSectionSpec])))]
pub async fn list_tds_sections() -> Json<Vec<TdsSectionSpec>> {
    Json(AutomationComplianceService::list_tds_sections())
}

#[utoipa::path(get, path = "/api/v1/organizations/{org_id}/india/tds", tag = "India Compliance", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path)), responses((status = 200, body = [TdsDeduction])))]
pub async fn list_tds_deductions(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Vec<TdsDeduction>>, AppError> {
    Ok(Json(
        AutomationComplianceService::list_tds_deductions(&state.pool, &ctx, org_id).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/organizations/{org_id}/india/tds", tag = "India Compliance", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path)), request_body = DeductTdsRequest, responses((status = 201, body = TdsDeduction)))]
pub async fn deduct_tds(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<DeductTdsRequest>,
) -> Result<(StatusCode, Json<TdsDeduction>), AppError> {
    Ok((
        StatusCode::CREATED,
        Json(AutomationComplianceService::deduct_tds(&state.pool, &ctx, org_id, req).await?),
    ))
}

#[utoipa::path(post, path = "/api/v1/organizations/{org_id}/india/tds/{tds_id}/deposit", tag = "India Compliance", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path), ("tds_id" = Uuid, Path)), request_body = DepositTdsRequest, responses((status = 200, body = TdsDeduction)))]
pub async fn deposit_tds_challan(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, tds_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<DepositTdsRequest>,
) -> Result<Json<TdsDeduction>, AppError> {
    Ok(Json(
        AutomationComplianceService::deposit_tds_challan(&state.pool, &ctx, org_id, tds_id, req)
            .await?,
    ))
}

#[utoipa::path(get, path = "/api/v1/organizations/{org_id}/india/gstr2b", tag = "India Compliance", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path)), responses((status = 200, body = [Gstr2bReconciliation])))]
pub async fn list_gstr2b(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Vec<Gstr2bReconciliation>>, AppError> {
    Ok(Json(
        AutomationComplianceService::list_gstr2b(&state.pool, &ctx, org_id).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/organizations/{org_id}/india/gstr2b/reconcile", tag = "India Compliance", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path)), request_body = ReconcileGstr2bRequest, responses((status = 201, body = Gstr2bReconciliationDetail)))]
pub async fn reconcile_gstr2b(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<ReconcileGstr2bRequest>,
) -> Result<(StatusCode, Json<Gstr2bReconciliationDetail>), AppError> {
    Ok((
        StatusCode::CREATED,
        Json(AutomationComplianceService::reconcile_gstr2b(&state.pool, &ctx, org_id, req).await?),
    ))
}

#[utoipa::path(get, path = "/api/v1/organizations/{org_id}/india/einvoices", tag = "India Compliance", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path)), responses((status = 200, body = [IndiaEInvoiceRecord])))]
pub async fn list_einvoices(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
) -> Result<Json<Vec<IndiaEInvoiceRecord>>, AppError> {
    Ok(Json(
        AutomationComplianceService::list_einvoice_records(&state.pool, &ctx, org_id).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/organizations/{org_id}/india/einvoices/generate", tag = "India Compliance", security(("bearer_auth" = [])), params(("org_id" = Uuid, Path)), request_body = GenerateIndiaComplianceDocRequest, responses((status = 201, body = IndiaEInvoiceRecord)))]
pub async fn generate_einvoice(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<GenerateIndiaComplianceDocRequest>,
) -> Result<(StatusCode, Json<IndiaEInvoiceRecord>), AppError> {
    Ok((
        StatusCode::CREATED,
        Json(
            AutomationComplianceService::generate_india_compliance_doc(
                &state.pool,
                &ctx,
                org_id,
                req,
            )
            .await?,
        ),
    ))
}
