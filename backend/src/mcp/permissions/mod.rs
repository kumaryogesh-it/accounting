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
        // Phase 2: Chart of Accounts
        "account_list" | "account_get" | "account_hierarchy_get" | "account_balance_get" => {
            Some("account:read")
        }
        "account_create" | "account_template_apply" => Some("account:create"),
        "account_update" => Some("account:update"),
        "account_archive" => Some("account:archive"),
        // Phase 2: Accounting Periods
        "period_list" => Some("period:read"),
        "period_create" | "period_generate_fiscal_year" | "period_lock" => Some("period:manage"),
        "period_close" => Some("period:close"),
        "period_reopen" => Some("period:reopen"),
        // Phase 2: Journal Entries
        "journal_list" | "journal_get" | "journal_validate" => Some("journal:read"),
        "journal_create" => Some("journal:create"),
        "journal_update" => Some("journal:update"),
        "journal_submit" => Some("journal:submit"),
        "journal_approve" => Some("journal:approve"),
        "journal_post" => Some("journal:post"),
        "journal_reverse" => Some("journal:reverse"),
        "journal_delete_draft" => Some("journal:delete_draft"),
        // Phase 2: General Ledger
        "ledger_get"
        | "ledger_search"
        | "ledger_account_transactions"
        | "ledger_trial_balance"
        | "ledger_account_balance" => Some("ledger:read"),
        // Phase 5: Multi-Currency & FX
        "currency_get_exchange_rate" | "currency_convert" => Some("currency:read"),
        "currency_update_exchange_rate" | "currency_revaluation" => Some("currency:manage"),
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
