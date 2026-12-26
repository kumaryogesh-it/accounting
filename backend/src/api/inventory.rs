use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use serde::Deserialize;
use uuid::Uuid;

use crate::common::error::AppError;
use crate::middleware::auth::{AppState, AuthenticatedUser};
use crate::modules::inventory::{
    model::{
        CreateInventoryItemRequest, InventoryFilter, InventoryItem, InventoryMovement,
        InventoryValuationSummary, RecordStockMovementRequest,
    },
    service::InventoryService,
};

#[derive(Deserialize)]
pub struct MovementListQuery {
    pub item_id: Option<Uuid>,
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/inventory/items",
    tag = "Inventory",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID"), InventoryFilter),
    responses((status = 200, description = "Inventory items", body = Vec<InventoryItem>))
)]
pub async fn list_items(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Query(filter): Query<InventoryFilter>,
) -> Result<Json<Vec<InventoryItem>>, AppError> {
    let items = InventoryService::list_items(&state.pool, &ctx, org_id, filter).await?;
    Ok(Json(items))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/inventory/valuation",
    tag = "Inventory",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID")),
    responses((status = 200, description = "Inventory valuation summary", body = InventoryValuationSummary))
)]
pub async fn get_valuation(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
) -> Result<Json<InventoryValuationSummary>, AppError> {
    let summary = InventoryService::get_valuation(&state.pool, &ctx, org_id).await?;
    Ok(Json(summary))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/inventory/items",
    tag = "Inventory",
    security(("bearer_auth" = [])),
    params(("org_id" = Uuid, Path, description = "Organization ID")),
    request_body = CreateInventoryItemRequest,
    responses((status = 201, description = "Inventory item created", body = InventoryItem))
)]
pub async fn create_item(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Json(req): Json<CreateInventoryItemRequest>,
) -> Result<(StatusCode, Json<InventoryItem>), AppError> {
    let item = InventoryService::create_item(&state.pool, &ctx, org_id, req).await?;
    Ok((StatusCode::CREATED, Json(item)))
}

#[utoipa::path(
    get,
    path = "/api/v1/organizations/{org_id}/inventory/movements",
    tag = "Inventory",
    security(("bearer_auth" = [])),
    params(
        ("org_id" = Uuid, Path, description = "Organization ID"),
        ("item_id" = Option<Uuid>, Query, description = "Filter by item ID")
    ),
    responses((status = 200, description = "Stock movements", body = Vec<InventoryMovement>))
)]
pub async fn list_movements(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path(org_id): Path<Uuid>,
    Query(query): Query<MovementListQuery>,
) -> Result<Json<Vec<InventoryMovement>>, AppError> {
    let items = InventoryService::list_movements(&state.pool, &ctx, org_id, query.item_id).await?;
    Ok(Json(items))
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{org_id}/inventory/items/{item_id}/movements",
    tag = "Inventory",
    security(("bearer_auth" = [])),
    params(
        ("org_id" = Uuid, Path, description = "Organization ID"),
        ("item_id" = Uuid, Path, description = "Inventory item ID")
    ),
    request_body = RecordStockMovementRequest,
    responses((status = 201, description = "Stock movement recorded and posted to GL", body = InventoryMovement))
)]
pub async fn record_movement(
    State(state): State<AppState>,
    AuthenticatedUser(ctx): AuthenticatedUser,
    Path((org_id, item_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<RecordStockMovementRequest>,
) -> Result<(StatusCode, Json<InventoryMovement>), AppError> {
    let movement =
        InventoryService::record_movement(&state.pool, &ctx, org_id, item_id, req).await?;
    Ok((StatusCode::CREATED, Json(movement)))
}
