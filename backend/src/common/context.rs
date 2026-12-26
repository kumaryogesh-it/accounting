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

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_ctx(scopes: Option<Vec<String>>, orgs: Option<Vec<Uuid>>) -> AuthContext {
        AuthContext {
            user_id: Uuid::new_v4(),
            tenant_id: Uuid::new_v4(),
            email: "test@example.com".to_string(),
            is_super_admin: false,
            source_interface: SourceInterface::McpHttp,
            mcp_token_id: None,
            mcp_client_name: None,
            token_scopes: scopes,
            allowed_organization_ids: orgs,
            ip_address: None,
            request_id: None,
        }
    }

    #[test]
    fn context_scope_and_organization_checks() {
        let org1 = Uuid::new_v4();
        let org2 = Uuid::new_v4();

        let unrestricted = sample_ctx(None, None);
        assert!(unrestricted.token_allows_scope("organization:create"));
        assert!(unrestricted.token_allows_organization(org1));

        let wildcard = sample_ctx(Some(vec!["*".to_string()]), Some(vec![org1]));
        assert!(wildcard.token_allows_scope("anything:here"));
        assert!(wildcard.token_allows_organization(org1));
        assert!(!wildcard.token_allows_organization(org2));

        let narrow = sample_ctx(Some(vec!["organization:read".to_string()]), None);
        assert!(narrow.token_allows_scope("organization:read"));
        assert!(!narrow.token_allows_scope("organization:create"));
        assert!(narrow.token_allows_organization(org2));
    }

    #[test]
    fn source_interface_strings_match_db_constraint() {
        assert_eq!(SourceInterface::Web.as_str(), "web");
        assert_eq!(SourceInterface::RestApi.as_str(), "rest_api");
        assert_eq!(SourceInterface::McpHttp.as_str(), "mcp_http");
        assert_eq!(SourceInterface::McpStdio.as_str(), "mcp_stdio");
        assert_eq!(SourceInterface::Worker.as_str(), "worker");
        assert_eq!(SourceInterface::System.as_str(), "system");
    }
}
