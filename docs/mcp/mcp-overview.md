# MCP Server Documentation (Phase 1)

## Overview

The Model Context Protocol (MCP) server is a first-class interface over the platform's shared Rust services. Every business operation invoked via MCP executes the exact same validation, tenant isolation, RBAC permission checks, and audit logging as the REST API.

## Transports

1. **Streamable HTTP**: `POST /mcp` (authenticated via `Authorization: Bearer <jwt_or_mcp_token>`).
2. **STDIO**: `accounting-backend --stdio` (reads line-delimited JSON-RPC 2.0 requests from `stdin` and writes responses to `stdout`; configured via `MCP_AUTH_TOKEN` or `--token` for scoped tenant/user identity).

## Authentication & Authorization

MCP clients authenticate using either:
- A **scoped MCP Token** (`mcp_...`) created via `/api/v1/mcp-tokens`, carrying explicit `scopes`, optional `allowed_organization_ids`, expiration, and revocation state.
- A user **JWT access token**, inheriting the user's tenant/organization RBAC permissions.

Every `tools/call` checks:
1. Token validity, expiration, and revocation.
2. Token scope match (when using a scoped MCP token).
3. User's RBAC permission (`tenant:read`, `organization:list`, `organization:create`, etc.).
4. Organization-level access restriction (`allowed_organization_ids`).
5. Audit log recording with `source_interface = 'mcp_http'` or `'mcp_stdio'` and `mcp_client_name`.

## Implemented MCP Tools (Phase 1)

| Tool | Required Permission | Description |
|---|---|---|
| `tenant_get` | `tenant:read` | Get current tenant details |
| `tenant_update` | `tenant:update` | Update current tenant name/settings |
| `organization_list` | `organization:list` | List organizations in the current tenant (with pagination & status filter) |
| `organization_get` | `organization:read` | Get an organization by ID |
| `organization_create` | `organization:create` | Create a new organization, default settings, and optional starter COA (`coa_template`) and fiscal year periods (`generate_fiscal_year`) |
| `organization_update` | `organization:update` | Update organization details |
| `organization_archive` | `organization:archive` | Archive an organization |
| `organization_settings_get` | `organization:read` | Retrieve organization accounting & localization settings |
| `organization_settings_update` | `organization:update` | Update organization accounting & localization settings |
| `currency_list` | `organization:list` | List supported ISO 4217 currencies |
| `audit_log_list`, `audit_health_check`, `audit_provenance_trace`, `audit_workpaper_list` | `audit:read` | Query immutable audit logs, run automated CPA control & anomaly checks, trace document provenance, and list workpapers |
| `audit_workpaper_upsert` | `audit:review` | Sign off or flag audit findings (`in_review`, `cleared`, `flagged`, `resolved`) with auditor notes |
| `error_log_list` | `error_log:read` | Query persistent error logs for the tenant |
| `error_log_resolve` | `error_log:manage` | Mark an error log entry as resolved |
| `account_list`, `account_get`, `account_hierarchy_get`, `account_balance_get` | `account:read` | Inspect Chart of Accounts, tree hierarchy, and posted balances |
| `account_create`, `account_template_apply` | `account:create` | Create accounts or apply IFRS / US GAAP templates |
| `account_update`, `account_archive` | `account:update` / `account:archive` | Update or archive unused accounts |
| `period_list`, `period_create`, `period_generate_fiscal_year`, `period_lock`, `period_close`, `period_reopen` | `period:*` | Manage and lock/close/reopen accounting periods |
| `journal_list`, `journal_get`, `journal_validate`, `journal_create`, `journal_update`, `journal_submit`, `journal_approve`, `journal_post`, `journal_reverse`, `journal_delete_draft` | `journal:*` | Full double-entry journal lifecycle and reversals |
| `ledger_get`, `ledger_search`, `ledger_account_transactions`, `ledger_trial_balance`, `ledger_account_balance` | `ledger:read` | Query posted General Ledger and Trial Balance |
| `currency_get_exchange_rate`, `currency_convert` | `currency:read` | Lookup historical/inverse exchange rates and convert monetary amounts |
| `currency_update_exchange_rate`, `currency_revaluation` | `currency:manage` | Record dated FX rates and run foreign-currency balance revaluations |
| `customer_list`, `customer_get`, `customer_create`, `customer_update`, `customer_statement_get` | `customer:*` | Manage customers and retrieve chronological ledger statements |
| `invoice_list`, `invoice_get`, `invoice_create`, `invoice_update`, `invoice_approve`, `invoice_send`, `invoice_record_payment`, `invoice_cancel`, `report_accounts_receivable` | `invoice:*` | Create, approve (posting GL), send, collect payments, cancel sales invoices, and run AR aging |
| `supplier_list`, `supplier_get`, `supplier_create`, `supplier_update`, `supplier_statement_get` | `supplier:*` | Manage suppliers and retrieve chronological ledger statements |
| `bill_list`, `bill_get`, `bill_create`, `bill_update`, `bill_approve`, `bill_pay`, `bill_cancel`, `report_accounts_payable` | `bill:*` | Enter, approve (posting GL), pay, cancel supplier bills, and run AP aging |
| `bank_account_list`, `bank_account_create`, `bank_transaction_list`, `bank_transaction_import` | `banking:*` | Manage bank accounts and import CSV/JSON statements with duplicate detection |
| `bank_reconciliation_list`, `bank_reconciliation_get`, `bank_reconciliation_start`, `bank_reconciliation_auto_match`, `bank_reconciliation_match`, `bank_reconciliation_unmatch`, `bank_reconciliation_adjust`, `bank_reconciliation_complete` | `banking:read` / `banking:manage` | Reconcile bank statements against posted GL lines and post fee/interest adjustments |
| `report_profit_and_loss`, `report_balance_sheet`, `report_cash_flow`, `report_general_ledger` | `report:read` | Generate Profit & Loss, Balance Sheet, Cash Flow (indirect/direct), and Per-Ledger Activity statements (with transaction counts and balances) from posted GL entries |
| `report_export` | `report:export` | Export financial statements (`profit_and_loss`, `balance_sheet`, `cash_flow`, `trial_balance`, `ledger_summary`, `ar_aging`, `ap_aging`) as `csv`, `xlsx`, `pdf`, or `json` |
| `integration_providers`, `integration_list`, `integration_status`, `integration_test_connection`, `integration_mappings_list` | `integration:read` | Inspect supported external platforms (Xero, QuickBooks, DATEV/Datav, Zoho, Sage, Exact), connection status, and ID mappings |
| `integration_remote_read` | `integration:read` + `ai_read_enabled` | Live-read accounts, customers, suppliers, invoices, bills, or journals from a connected external platform (requires explicit LLM Read toggle) |
| `integration_remote_write` | `integration:write` + `ai_write_enabled` | Write accounts, invoices, bills, or balanced double-entry journals directly to Xero / QuickBooks / DATEV (requires explicit LLM Write toggle) |
| `integration_import`, `integration_export`, `integration_sync` | `integration:sync` (+ AI gates) | Synchronize data into or out of LedgerAI with mapping-based deduplication |
| `integration_connect`, `integration_disconnect`, `integration_ai_permissions_update`, `integration_mapping_upsert` | `integration:manage` | Manage external OAuth2 connections, explicit LLM Read/Write flags, and entity mappings |
| `inventory_item_list`, `inventory_valuation_get`, `inventory_movement_list` | `inventory:read` | Inspect perpetual SKU catalog, low-stock alerts, valuation summary, and movement history |
| `inventory_item_create`, `inventory_movement_record` | `inventory:manage` / `inventory:adjust` | Create SKUs and record stock receipts/issues/adjustments with automatic GL posting |
| `payroll_employee_list`, `payroll_run_list`, `payroll_run_get` | `payroll:read` | Inspect active employees, payroll run totals, and individual payslip lines |
| `payroll_employee_create`, `payroll_employee_update`, `payroll_run_create`, `payroll_run_cancel` | `payroll:manage` | Maintain employees, create draft runs, and cancel un-paid runs (reversing accrual JEs) |
| `payroll_run_approve`, `payroll_run_pay` | `payroll:approve` / `payroll:pay` | Approve runs (accruing Wages & Tax Liabilities) and disburse net pay from Cash |
| `tax_country_templates_list`, `tax_profile_get`, `tax_code_list`, `tax_calculate`, `tax_return_list` | `tax:read` | Inspect country GST/VAT templates, tax codes, calculate date-effective GST/VAT splits, and view returns |
| `tax_code_create`, `tax_rate_add_version`, `tax_bootstrap_country`, `tax_return_generate` | `tax:manage` | Create/version country tax codes, provision jurisdiction defaults, and generate periodic GST/VAT returns |
| `tax_return_file`, `tax_return_settle` | `tax:file` | File periodic GST/VAT returns and post balanced GL settlement/refund journals |

## Implemented MCP Resources & Prompts

- **Resources**:
  - `accounting://tenant/current`: Current tenant profile JSON.
  - `accounting://organizations`: Active organizations summary JSON.
- **Prompts**:
  - `onboard_organization`: Guided prompt template for configuring a new legal entity's currency, fiscal year, and accounting basis.
