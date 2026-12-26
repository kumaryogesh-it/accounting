use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Identifies which interface initiated an operation for auditability.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceInterface {
    Web,
    RestApi,
    McpHttp,
    McpStdio,
    Worker,
    System,
}

impl SourceInterface {
    pub fn as_str(&self) -> &'static str {
        match self {
            SourceInterface::Web => "web",
            SourceInterface::RestApi => "rest_api",
            SourceInterface::McpHttp => "mcp_http",
            SourceInterface::McpStdio => "mcp_stdio",
            SourceInterface::Worker => "worker",
            SourceInterface::System => "system",
        }
    }
}

/// Authenticated execution context shared across REST API and MCP tools.
#[derive(Debug, Clone)]
pub struct AuthContext {
    pub user_id: Uuid,
    pub tenant_id: Uuid,
    pub email: String,
    pub is_super_admin: bool,
    pub source_interface: SourceInterface,
    pub mcp_token_id: Option<Uuid>,
    pub mcp_client_name: Option<String>,
    /// If authenticated via a scoped MCP token, restricts allowed permissions.
    pub token_scopes: Option<Vec<String>>,
    /// If authenticated via a scoped MCP token, optionally restricts accessible organization IDs.
    pub allowed_organization_ids: Option<Vec<Uuid>>,
    pub ip_address: Option<String>,
    pub request_id: Option<String>,
}

impl AuthContext {
    /// Checks whether a scoped token (if present) permits the requested permission code.
    pub fn token_allows_scope(&self, permission: &str) -> bool {
        match &self.token_scopes {
            None => true,
            Some(scopes) => scopes.iter().any(|s| s == "*" || s == permission),
        }
    }

    /// Checks whether a scoped token (if present) permits access to the given organization ID.
    pub fn token_allows_organization(&self, organization_id: Uuid) -> bool {
        match &self.allowed_organization_ids {
            None => true,
            Some(ids) => ids.contains(&organization_id),
        }
    }
}
