/// Maps MCP tool names to their required RBAC permission codes.
pub fn required_permission_for_tool(tool_name: &str) -> Option<&'static str> {
    match tool_name {
        "auth_me" | "user_preferences_update" | "tenant_get" | "tenant_member_list" => {
            Some("tenant:read")
        }
        "tenant_update" => Some("tenant:update"),
        "tenant_member_add" => Some("tenant:manage_users"),
        "rbac_role_list" | "rbac_permission_list" => Some("role:read"),
        "mcp_token_list" => Some("mcp_token:read"),
        "mcp_token_create" | "mcp_token_revoke" => Some("mcp_token:manage"),
        "organization_list" => Some("organization:list"),
        "organization_get" | "organization_settings_get" => Some("organization:read"),
        "organization_create" => Some("organization:create"),
        "organization_update" | "organization_settings_update" => Some("organization:update"),
        "organization_archive" => Some("organization:archive"),
        "currency_list" => Some("organization:list"),
        "audit_log_list"
        | "audit_health_check"
        | "audit_provenance_trace"
        | "audit_workpaper_list"
        | "audit_pack_export" => Some("audit:read"),
        "audit_workpaper_upsert" => Some("audit:review"),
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
        | "ledger_account_balance"
        | "ledger_summary" => Some("ledger:read"),
        // Phase 5: Multi-Currency & FX
        "currency_exchange_rate_list"
        | "currency_get_exchange_rate"
        | "currency_convert"
        | "currency_revaluation_list" => Some("currency:read"),
        "currency_update_exchange_rate" | "currency_revaluation" => Some("currency:manage"),
        // Phase 4: Accounts Receivable & Accounts Payable
        "customer_list" | "customer_get" => Some("customer:read"),
        "customer_create" | "customer_update" => Some("customer:manage"),
        "invoice_list" | "invoice_get" | "invoice_pdf_export" => Some("invoice:read"),
        "invoice_create" | "invoice_update" => Some("invoice:create"),
        "invoice_approve" => Some("invoice:approve"),
        "invoice_send" => Some("invoice:send"),
        "invoice_record_payment" => Some("invoice:pay"),
        "invoice_cancel" => Some("invoice:cancel"),
        "report_accounts_receivable" => Some("invoice:read"),
        "customer_statement_get" => Some("customer:read"),
        "supplier_list" | "supplier_get" => Some("supplier:read"),
        "supplier_create" | "supplier_update" => Some("supplier:manage"),
        "bill_list" | "bill_get" => Some("bill:read"),
        "bill_create" | "bill_update" => Some("bill:create"),
        "bill_approve" => Some("bill:approve"),
        "bill_pay" => Some("bill:pay"),
        "bill_cancel" => Some("bill:cancel"),
        "report_accounts_payable" => Some("bill:read"),
        "supplier_statement_get" => Some("supplier:read"),
        // Phase 4: Banking & Bank Reconciliation
        "bank_account_list"
        | "bank_transaction_list"
        | "bank_reconciliation_list"
        | "bank_reconciliation_get" => Some("banking:read"),
        "bank_account_create"
        | "bank_transaction_import"
        | "bank_reconciliation_start"
        | "bank_reconciliation_auto_match"
        | "bank_reconciliation_match"
        | "bank_reconciliation_unmatch"
        | "bank_reconciliation_adjust"
        | "bank_reconciliation_complete" => Some("banking:manage"),
        // Phase 3: Financial Statements & Exports
        "report_profit_and_loss"
        | "report_balance_sheet"
        | "report_cash_flow"
        | "report_general_ledger" => Some("report:read"),
        "report_export" => Some("report:export"),
        // Phase 7: External Accounting Integrations & LLM Permission Controls
        "integration_providers"
        | "integration_list"
        | "integration_test_connection"
        | "integration_status"
        | "integration_remote_read"
        | "integration_mappings_list" => Some("integration:read"),
        "integration_connect"
        | "integration_disconnect"
        | "integration_ai_permissions_update"
        | "integration_mapping_upsert" => Some("integration:manage"),
        "integration_remote_write" => Some("integration:write"),
        "integration_import" | "integration_export" | "integration_sync" => {
            Some("integration:sync")
        }
        // Inventory
        "inventory_item_list" | "inventory_valuation_get" | "inventory_movement_list" => {
            Some("inventory:read")
        }
        "inventory_item_create" => Some("inventory:manage"),
        "inventory_movement_record" => Some("inventory:adjust"),
        // Payroll
        "payroll_employee_list" | "payroll_run_list" | "payroll_run_get" => Some("payroll:read"),
        "payroll_employee_create"
        | "payroll_employee_update"
        | "payroll_run_create"
        | "payroll_run_cancel" => Some("payroll:manage"),
        "payroll_run_approve" => Some("payroll:approve"),
        "payroll_run_pay" => Some("payroll:pay"),
        // GST / VAT & Country Tax Compliance
        "tax_country_templates_list"
        | "tax_profile_get"
        | "tax_code_list"
        | "tax_calculate"
        | "tax_return_list" => Some("tax:read"),
        "tax_code_create"
        | "tax_rate_add_version"
        | "tax_bootstrap_country"
        | "tax_return_generate" => Some("tax:manage"),
        "tax_return_file" | "tax_return_settle" => Some("tax:file"),
        // Commercial: Quotes, Purchase Orders, Credit Notes
        "quote_list" => Some("quote:read"),
        "quote_create" | "quote_transition" | "quote_convert_to_invoice" => Some("quote:manage"),
        "purchase_order_list" => Some("purchase_order:read"),
        "purchase_order_create" | "purchase_order_convert_to_bill" => Some("purchase_order:manage"),
        "purchase_order_approve" => Some("purchase_order:approve"),
        "credit_note_list" => Some("credit_note:read"),
        "credit_note_create" | "credit_note_apply" => Some("credit_note:manage"),
        "credit_note_approve" => Some("credit_note:approve"),
        "debit_note_list" | "debit_note_get" => Some("debit_note:read"),
        "debit_note_create" | "debit_note_apply" | "debit_note_void" => Some("debit_note:manage"),
        "debit_note_approve" => Some("debit_note:approve"),
        "payment_voucher_list" => Some("payment:read"),
        "payment_voucher_create" => Some("payment:create"),
        // Bank Rules & Recurring Templates
        "bank_rule_list" => Some("bank_rule:read"),
        "bank_rule_create" | "bank_rule_apply" | "bank_rule_delete" => Some("bank_rule:manage"),
        "recurring_template_list" => Some("recurring:read"),
        "recurring_template_create"
        | "recurring_template_toggle"
        | "recurring_template_delete"
        | "recurring_run_due" => Some("recurring:manage"),
        // Phase 7: External Integrations OAuth
        "integration_oauth_authorize_url" | "integration_oauth_callback" => {
            Some("integration:manage")
        }
        // Inventory Adjustments, Fixed Assets & Budgets
        "fixed_asset_list" | "fixed_asset_get" => Some("asset:read"),
        "fixed_asset_register" | "fixed_asset_run_depreciation" | "fixed_asset_dispose" => {
            Some("asset:manage")
        }
        "budget_list" | "budget_get" | "report_budget_vs_actual" => Some("budget:read"),
        "budget_create" => Some("budget:manage"),
        "report_cash_flow_forecast" => Some("report:read"),
        // Taxation detail lookups
        "tax_code_get" | "tax_return_get" => Some("tax:read"),
        // Documents & OCR
        "document_list" | "document_get" | "document_download" => Some("document:read"),
        "document_upload" => Some("document:upload"),
        "document_ocr_process" | "document_extract_fields" => Some("document:process"),
        "document_create_bill" => Some("document:manage"),
        // Commercial gets/cancels
        "quote_get" => Some("quote:read"),
        "purchase_order_get" => Some("purchase_order:read"),
        "purchase_order_cancel" => Some("purchase_order:manage"),
        "credit_note_get" => Some("credit_note:read"),
        "credit_note_void" => Some("credit_note:manage"),
        // Zoho Suite Milestones A-D
        "reporting_tag_list" | "journal_tag_get" => Some("tag:read"),
        "reporting_tag_create" | "reporting_tag_value_add" | "journal_tag_assign" => {
            Some("tag:manage")
        }
        "report_tag_pnl" => Some("report:read"),
        "module_lock_list" => Some("period:read"),
        "module_lock_set" => Some("module_lock:manage"),
        "recurring_journal_list" => Some("recurring:read"),
        "recurring_journal_create" => Some("recurring:manage"),
        "csv_import_preview" | "csv_import_execute" => Some("import:manage"),
        "account_bulk_recategorize" => Some("journal:post"),
        "price_list_list" | "price_list_item_resolve" => Some("price_list:read"),
        "price_list_create" => Some("price_list:manage"),
        "inventory_adjustment_list" => Some("inventory:read"),
        "inventory_adjustment_create" => Some("inventory:adjust"),
        "expense_claim_list" => Some("expense:read"),
        "expense_claim_create" | "expense_claim_bill" => Some("expense:manage"),
        "expense_claim_approve" | "expense_claim_reimburse" => Some("expense:approve"),
        "project_list" | "time_entry_list" | "project_profitability_get" => Some("project:read"),
        "project_create" | "time_entry_log" | "project_bill_time" => Some("project:manage"),
        "sales_order_list" | "delivery_challan_list" | "retainer_list" => Some("sales_order:read"),
        "sales_order_create"
        | "sales_order_confirm"
        | "sales_order_convert"
        | "delivery_challan_create"
        | "delivery_challan_dispatch"
        | "delivery_challan_convert"
        | "retainer_create"
        | "retainer_collect"
        | "retainer_apply" => Some("sales_order:manage"),
        "workflow_rule_list" | "scheduled_report_list" => Some("workflow:read"),
        "workflow_rule_create"
        | "workflow_rule_execute"
        | "scheduled_report_create"
        | "scheduled_report_run_due" => Some("workflow:manage"),
        "portal_token_list" | "portal_token_create" | "portal_token_revoke" => {
            Some("portal:manage")
        }
        "india_tds_section_list"
        | "india_tds_list"
        | "india_gstr2b_list"
        | "india_einvoice_list" => Some("tax:read"),
        "india_tds_deduct"
        | "india_tds_challan_deposit"
        | "india_gstr2b_reconcile"
        | "india_einvoice_generate" => Some("compliance_in:manage"),
        "ai_chat_config_get" | "ai_chat_sessions_list" | "ai_chat_ask" => Some("ai:chat"),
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
