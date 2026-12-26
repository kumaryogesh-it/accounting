use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, sqlx::FromRow, ToSchema)]
pub struct AuditLog {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Option<Uuid>,
    pub user_id: Option<Uuid>,
    pub action: String,
    pub resource_type: String,
    pub resource_id: Option<Uuid>,
    pub previous_values: Option<Value>,
    pub new_values: Option<Value>,
    pub source_interface: String,
    pub mcp_client_name: Option<String>,
    pub mcp_token_id: Option<Uuid>,
    pub ip_address: Option<String>,
    pub request_id: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize, IntoParams)]
pub struct AuditLogFilter {
    pub organization_id: Option<Uuid>,
    pub resource_type: Option<String>,
    pub action: Option<String>,
    pub source_interface: Option<String>,
}

pub struct AuditEvent<'a> {
    pub organization_id: Option<Uuid>,
    pub action: &'a str,
    pub resource_type: &'a str,
    pub resource_id: Option<Uuid>,
    pub previous_values: Option<Value>,
    pub new_values: Option<Value>,
}
