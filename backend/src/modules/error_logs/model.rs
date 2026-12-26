use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;
use validator::Validate;

#[derive(Debug, Clone, Serialize, sqlx::FromRow, ToSchema)]
pub struct ErrorLog {
    pub id: Uuid,
    pub tenant_id: Option<Uuid>,
    pub organization_id: Option<Uuid>,
    pub user_id: Option<Uuid>,
    pub severity: String,
    pub source: String,
    pub error_code: String,
    pub http_status: Option<i16>,
    pub method: Option<String>,
    pub path: Option<String>,
    pub request_id: Option<String>,
    pub message: String,
    pub details: Value,
    pub user_agent: Option<String>,
    pub ip_address: Option<String>,
    pub resolved: bool,
    pub resolved_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize, IntoParams)]
pub struct ErrorLogFilter {
    pub severity: Option<String>,
    pub source: Option<String>,
    pub resolved: Option<bool>,
    pub search: Option<String>,
}

#[derive(Debug, Clone)]
pub struct NewErrorLog {
    pub tenant_id: Option<Uuid>,
    pub organization_id: Option<Uuid>,
    pub user_id: Option<Uuid>,
    pub severity: &'static str,
    pub source: &'static str,
    pub error_code: String,
    pub http_status: Option<i16>,
    pub method: Option<String>,
    pub path: Option<String>,
    pub request_id: Option<String>,
    pub message: String,
    pub details: Value,
    pub user_agent: Option<String>,
    pub ip_address: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Validate, ToSchema)]
pub struct ClientErrorReportRequest {
    #[validate(length(min = 1, max = 16))]
    pub severity: Option<String>,
    #[validate(length(min = 1, max = 32))]
    pub source: Option<String>,
    #[validate(length(min = 1, max = 64))]
    pub error_code: String,
    pub http_status: Option<i16>,
    pub method: Option<String>,
    pub path: Option<String>,
    pub request_id: Option<String>,
    #[validate(length(min = 1, max = 2000))]
    pub message: String,
    pub details: Option<Value>,
}
