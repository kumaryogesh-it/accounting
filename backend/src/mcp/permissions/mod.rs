/// Maps MCP tool names to their required RBAC permission codes.
pub fn required_permission_for_tool(tool_name: &str) -> Option<&'static str> {
    match tool_name {
        "tenant_get" => Some("tenant:read"),
        "tenant_update" => Some("tenant:update"),
        "organization_list" => Some("organization:list"),
        "organization_get" | "organization_settings_get" => Some("organization:read"),
        "organization_create" => Some("organization:create"),
        "organization_update" | "organization_settings_update" => Some("organization:update"),
        "organization_archive" => Some("organization:archive"),
        "currency_list" => Some("organization:list"),
        "audit_log_list" => Some("audit:read"),
        "error_log_list" => Some("error_log:read"),
        "error_log_resolve" => Some("error_log:manage"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::tools::list_tool_definitions;

    #[test]
    fn every_registered_mcp_tool_has_explicit_permission_mapping() {
        for tool in list_tool_definitions() {
            assert!(
                required_permission_for_tool(tool.name).is_some(),
                "Tool '{}' must have an explicit RBAC permission mapping",
                tool.name
            );
        }
        assert_eq!(required_permission_for_tool("nonexistent_tool"), None);
    }
}
