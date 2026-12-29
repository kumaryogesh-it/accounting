use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::ToSchema;
use uuid::Uuid;
use validator::Validate;

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AiModelOption {
    pub id: String,
    pub label: String,
    pub recommended_for: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AiStarterPrompt {
    pub title: String,
    pub prompt: String,
    pub tag: String,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct AiProviderConfigRow {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub provider: String,
    pub default_model: String,
    pub api_key_encrypted: Option<String>,
    pub temperature: Decimal,
    pub max_tokens: i32,
    pub allow_tool_execution: bool,
    pub custom_system_prompt: Option<String>,
    pub updated_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AiChatConfigView {
    pub organization_id: Uuid,
    pub assistant_ready: bool,
    pub default_model: String,
    #[schema(value_type = String)]
    pub temperature: Decimal,
    pub max_tokens: i32,
    pub allow_tool_execution: bool,
    pub custom_system_prompt: Option<String>,
    pub available_models: Vec<AiModelOption>,
    pub starter_prompts: Vec<AiStarterPrompt>,
    pub updated_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Deserialize, Validate, ToSchema)]
pub struct UpdateAiConfigRequest {
    #[validate(length(min = 2, max = 128))]
    pub default_model: Option<String>,
    /// Optional server-side encrypted override; never returned to clients.
    pub api_key: Option<String>,
    #[schema(value_type = Option<String>)]
    pub temperature: Option<Decimal>,
    pub max_tokens: Option<i32>,
    pub allow_tool_execution: Option<bool>,
    #[validate(length(max = 4000))]
    pub custom_system_prompt: Option<String>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow, ToSchema)]
pub struct AiChatSession {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub user_id: Uuid,
    pub title: String,
    pub model: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Internal detailed action trace persisted only on backend tables and audit logs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiActionTrace {
    pub tool_name: String,
    pub arguments: Value,
    pub success: bool,
    pub result_preview: String,
}

/// Sanitized, high-level action summary safe for client display without exposing backend internals.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AiActionSummary {
    pub action: String,
    pub success: bool,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct AiChatMessageRow {
    pub id: Uuid,
    pub session_id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub role: String,
    pub content: String,
    pub actions_executed: Value,
    pub token_usage: Option<Value>,
    pub model: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AiChatMessageView {
    pub id: Uuid,
    pub session_id: Uuid,
    pub role: String,
    pub content: String,
    pub spoken_summary: Option<String>,
    pub actions_summary: Vec<AiActionSummary>,
    pub model: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AiChatSessionDetail {
    pub session: AiChatSession,
    pub messages: Vec<AiChatMessageView>,
}

#[derive(Debug, Clone, Deserialize, Validate, ToSchema)]
pub struct SendAiChatRequest {
    pub session_id: Option<Uuid>,
    #[validate(length(min = 1, max = 12000))]
    pub message: String,
    #[validate(length(min = 2, max = 128))]
    pub model: Option<String>,
    /// When true (default), assistant may perform permitted accounting tasks in addition to Q&A.
    pub execute_actions: Option<bool>,
    /// When true, tailors assistant output for conversational voice playback.
    #[serde(default)]
    pub voice_mode: Option<bool>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct SendAiChatResponse {
    pub session: AiChatSession,
    pub user_message: AiChatMessageView,
    pub assistant_message: AiChatMessageView,
    pub actions_summary: Vec<AiActionSummary>,
    pub mutations_performed: bool,
    pub model: String,
}
