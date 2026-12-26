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
        _ => None,
    }
}
