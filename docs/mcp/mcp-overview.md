# MCP Server Documentation

## Overview

The Model Context Protocol (MCP) server (`POST /mcp` and `--stdio`) is a first-class interface over LedgerAI's shared Rust business services. Every business operation invoked via MCP executes the exact same validation, double-entry accounting rules, tenant isolation, RBAC permission checks, organization allowlists, and immutable audit logging as the REST API and web UI.

## Transports

1. **Streamable HTTP**: `POST /mcp` accepting JSON-RPC 2.0 payloads.
   - Authenticated via any of:
     - `Authorization: Bearer <mcp_token_or_jwt>`
     - `X-MCP-Token: <mcp_token_or_jwt>`
     - `X-API-Key: <mcp_token_or_jwt>`
   - Unauthenticated `initialize`, `ping`, `prompts/list`, `prompts/get`, `resources/list`, and discovery `tools/list` are supported for client handshake.
   - Calling `tools/call` or `resources/read` without valid credentials returns JSON-RPC `-32001` (`Authentication required`). Invalid, expired, or revoked credentials in auth headers return HTTP `401 Unauthorized`.
2. **STDIO**: `accounting-backend --stdio` (reads newline-delimited JSON-RPC 2.0 requests from `stdin` and writes responses to `stdout`; configured via `MCP_AUTH_TOKEN` env var or `--token <token>`).

## Authentication, Scopes & Defense-in-Depth Authorization

External applications and AI agents authenticate using either:
- A **scoped MCP Token** (`mcp_...`) created via `POST /api/v1/mcp-tokens`, the `/mcp` UI page, or the `mcp_token_create` MCP tool — carrying explicit `scopes` (e.g. `["invoice:read", "invoice:create"]` or `["*"]`), optional `allowed_organization_ids`, `is_service_account`, optional expiration (`expires_in_days`), and revocation state.
- A **JWT access token** (`/api/v1/auth/login`), inheriting the authenticated user's tenant/organization RBAC permissions.

Centralized MCP gateway enforcement (`backend/src/mcp/tools/mod.rs` + `backend/src/mcp/permissions/mod.rs`):
1. Every registered MCP tool has an explicit required RBAC permission in `required_permission_for_tool` (verified by unit tests).
2. When `tools/list` is called with valid credentials, the returned tool list is dynamically filtered to tools permitted by the caller's effective RBAC permissions intersected with the token's `scopes`.
3. Every `tools/call` validates token validity/expiry/revocation, checks `required_permission_for_tool(name)` against RBAC + token `scopes`, checks optional `organization_id` against `allowed_organization_ids` and tenant ownership BEFORE dispatching to services, and logs `mcp_http` / `mcp_stdio` + `mcp_client_name` to `audit_logs` (and errors to `error_logs`).

## Implemented MCP Tools

### Identity, Tenant, RBAC & Token Management
| Tool | Required Permission | Description |
|---|---|---|
| `auth_me` | `tenant:read` | Inspect current user, active tenant, effective RBAC permissions, and tenant memberships |
| `user_preferences_update` | `tenant:read` | Update preferred language (`en`, `ar`, `es`, `fr`, `hi`, `de`, `ja`) |
| `tenant_get` | `tenant:read` | Get current tenant details |
| `tenant_update` | `tenant:update` | Update current tenant name/settings |
| `tenant_member_list` | `tenant:read` | List users in current tenant with RBAC roles |
| `tenant_member_add` | `tenant:manage_users` | Add/invite a tenant user with a role slug |
| `rbac_role_list` | `role:read` | List system and custom roles with permission codes |
| `rbac_permission_list` | `role:read` | List all permission codes grouped by module |
| `mcp_token_list` | `mcp_token:read` | List issued MCP access tokens (prefix, scopes, allowed orgs, revocation, last used) |
| `mcp_token_create` | `mcp_token:manage` | Issue a scoped, optionally org-restricted & expiring MCP token |
| `mcp_token_revoke` | `mcp_token:manage` | Revoke an active MCP token by ID |

### Organizations, Accounting Engine, Ledger & Multi-Currency
| Tool | Required Permission | Description |
|---|---|---|
| `organization_list`, `organization_get`, `organization_settings_get`, `currency_list` | `organization:list` / `organization:read` | List/read organizations, settings, and ISO 4217 currencies |
| `organization_create`, `organization_update`, `organization_settings_update`, `organization_archive` | `organization:create` / `update` / `archive` | Create, configure (COA + fiscal year), update, or archive organizations |
| `account_list`, `account_get`, `account_hierarchy_get`, `account_balance_get` | `account:read` | Query Chart of Accounts, hierarchy tree, and posted balances |
| `account_create`, `account_template_apply`, `account_update`, `account_archive` | `account:create` / `update` / `archive` | Create, IFRS/US-GAAP bootstrap, update, or archive accounts |
| `account_bulk_recategorize` | `journal:post` | Post balanced GL reclassification journal between two accounts |
| `period_list`, `period_create`, `period_generate_fiscal_year`, `period_lock`, `period_close`, `period_reopen` | `period:read` / `manage` / `close` / `reopen` | Manage, lock, close, and reopen accounting periods |
| `journal_list`, `journal_get`, `journal_validate`, `journal_create`, `journal_update`, `journal_submit`, `journal_approve`, `journal_post`, `journal_reverse`, `journal_delete_draft` | `journal:*` | Full double-entry journal workflow and immutable reversals |
| `ledger_get`, `ledger_search`, `ledger_account_transactions`, `ledger_trial_balance`, `ledger_account_balance`, `ledger_summary` | `ledger:read` | Query posted General Ledger, Trial Balance, account balances, and summary counters |
| `currency_exchange_rate_list`, `currency_get_exchange_rate`, `currency_convert`, `currency_revaluation_list` | `currency:read` | List/lookup FX rates, convert amounts cleanly, and view revaluation history |
| `currency_update_exchange_rate`, `currency_revaluation` | `currency:manage` | Save historical FX rates and post unrealized FX gain/loss revaluations |

### AR, AP, Vouchers, Quotes, POs, Credit/Debit Notes, Orders & Retainers
| Tool | Required Permission | Description |
|---|---|---|
| `customer_list`, `customer_get`, `customer_create`, `customer_update`, `customer_statement_get` | `customer:read` / `manage` | Manage customers and chronological AR statements |
| `invoice_list`, `invoice_get`, `invoice_create`, `invoice_update`, `invoice_approve`, `invoice_send`, `invoice_record_payment`, `invoice_cancel`, `invoice_pdf_export`, `report_accounts_receivable` | `invoice:*` | Complete AR invoicing, GL posting, collections, PDF export, and AR aging |
| `supplier_list`, `supplier_get`, `supplier_create`, `supplier_update`, `supplier_statement_get` | `supplier:read` / `manage` | Manage suppliers and chronological AP statements |
| `bill_list`, `bill_get`, `bill_create`, `bill_update`, `bill_approve`, `bill_pay`, `bill_cancel`, `report_accounts_payable` | `bill:*` | Complete AP bill lifecycle, GL posting, payments, and AP aging |
| `payment_voucher_list`, `payment_voucher_create` | `payment:read` / `create` | List and post standalone Payment and Receipt vouchers |
| `quote_list`, `quote_get`, `quote_create`, `quote_transition`, `quote_convert_to_invoice` | `quote:read` / `manage` | Sales Quotes lifecycle and 1-click Invoice conversion |
| `purchase_order_list`, `purchase_order_get`, `purchase_order_create`, `purchase_order_approve`, `purchase_order_cancel`, `purchase_order_convert_to_bill` | `purchase_order:*` | Purchase Orders lifecycle and 1-click Bill conversion |
| `credit_note_list`, `credit_note_get`, `credit_note_create`, `credit_note_approve`, `credit_note_apply`, `credit_note_void` | `credit_note:*` | Customer Credit Notes & Vendor Credits with GL posting and settlement |
| `debit_note_list`, `debit_note_get`, `debit_note_create`, `debit_note_approve`, `debit_note_apply`, `debit_note_void` | `debit_note:*` | Purchase Debit Notes & Supplementary Sales Debit Notes |
| `sales_order_list`, `sales_order_create`, `sales_order_confirm`, `sales_order_convert` | `sales_order:read` / `manage` | Sales Orders workflow and invoice conversion |
| `delivery_challan_list`, `delivery_challan_create`, `delivery_challan_dispatch`, `delivery_challan_convert` | `sales_order:read` / `manage` | Delivery Challan dispatch (with perpetual stock deduction) and invoicing |
| `retainer_list`, `retainer_create`, `retainer_collect`, `retainer_apply` | `sales_order:read` / `manage` | Customer advance retainer collection and AR invoice application |

### Banking, Reconciliation, Financial Reports, Assets, Budgets & Recurring
| Tool | Required Permission | Description |
|---|---|---|
| `bank_account_list`, `bank_account_create`, `bank_transaction_list`, `bank_transaction_import` | `banking:read` / `manage` | Bank accounts and duplicate-safe CSV/JSON statement import |
| `bank_reconciliation_list`, `bank_reconciliation_get`, `bank_reconciliation_start`, `bank_reconciliation_auto_match`, `bank_reconciliation_match`, `bank_reconciliation_unmatch`, `bank_reconciliation_adjust`, `bank_reconciliation_complete` | `banking:read` / `manage` | Full bank reconciliation workflow with GL adjustments |
| `bank_rule_list`, `bank_rule_create`, `bank_rule_apply`, `bank_rule_delete` | `bank_rule:read` / `manage` | Automated statement categorization rules |
| `recurring_template_list`, `recurring_template_create`, `recurring_template_toggle`, `recurring_template_delete`, `recurring_journal_list`, `recurring_journal_create`, `recurring_run_due` | `recurring:read` / `manage` | Recurring invoices, bills, and manual journals plus due execution |
| `report_profit_and_loss`, `report_balance_sheet`, `report_cash_flow`, `report_general_ledger`, `report_cash_flow_forecast`, `report_tag_pnl` | `report:read` | Centralized financial statements, per-ledger activity, 30/90/180-day cash forecast, and tag P&L |
| `report_export` | `report:export` | Export financial statements in CSV, XLSX, PDF, or JSON |
| `fixed_asset_list`, `fixed_asset_get`, `fixed_asset_register`, `fixed_asset_run_depreciation`, `fixed_asset_dispose` | `asset:read` / `manage` | Fixed asset register, monthly depreciation runs, and disposals |
| `budget_list`, `budget_get`, `budget_create`, `report_budget_vs_actual` | `budget:read` / `manage` | Annual budgets and Budget vs Actual variance analysis |

### Inventory, Price Lists, Expenses, Projects, Documents & OCR
| Tool | Required Permission | Description |
|---|---|---|
| `inventory_item_list`, `inventory_valuation_get`, `inventory_movement_list`, `inventory_item_create`, `inventory_movement_record` | `inventory:read` / `manage` / `adjust` | Perpetual weighted-average SKU catalog and stock movements |
| `inventory_adjustment_list`, `inventory_adjustment_create` | `inventory:read` / `adjust` | Multi-line inventory adjustments with GL postings |
| `price_list_list`, `price_list_create`, `price_list_item_resolve` | `price_list:read` / `manage` | Custom price lists and SKU effective rate resolution |
| `expense_claim_list`, `expense_claim_create`, `expense_claim_approve`, `expense_claim_reimburse`, `expense_claim_bill` | `expense:read` / `manage` / `approve` | Employee expense claims, reimbursements, and billable-to-invoice conversion |
| `project_list`, `project_create`, `time_entry_list`, `time_entry_log`, `project_profitability_get`, `project_bill_time` | `project:read` / `manage` | Project budgets, staff timesheets, profitability, and billing |
| `document_list`, `document_get`, `document_download`, `document_upload`, `document_ocr_process`, `document_extract_fields`, `document_create_bill` | `document:read` / `upload` / `process` / `manage` | Document upload/download, OCR + AI field extraction, and Draft Bill creation |

### Payroll, Taxation, India Compliance, Controls, Automation, Audit & Integrations
| Tool | Required Permission | Description |
|---|---|---|
| `payroll_employee_list`, `payroll_employee_create`, `payroll_employee_update`, `payroll_run_list`, `payroll_run_get`, `payroll_run_create`, `payroll_run_approve`, `payroll_run_pay`, `payroll_run_cancel` | `payroll:*` | Employee profiles and accrual/disbursement payroll runs |
| `tax_country_templates_list`, `tax_profile_get`, `tax_code_list`, `tax_code_get`, `tax_code_create`, `tax_rate_add_version`, `tax_bootstrap_country`, `tax_calculate`, `tax_return_list`, `tax_return_get`, `tax_return_generate`, `tax_return_file`, `tax_return_settle` | `tax:read` / `manage` / `file` | Multi-country GST/VAT/Sales Tax codes, effective-dated calculations, and statutory returns |
| `india_tds_section_list`, `india_tds_list`, `india_tds_deduct`, `india_tds_challan_deposit`, `india_gstr2b_list`, `india_gstr2b_reconcile`, `india_einvoice_list`, `india_einvoice_generate` | `tax:read` / `compliance_in:manage` | India Sec 194 TDS & ITNS-281 deposit, GSTR-2B ITC reconciliation, e-Invoice & e-Way Bill |
| `reporting_tag_list`, `reporting_tag_create`, `reporting_tag_value_add`, `journal_tag_get`, `journal_tag_assign` | `tag:read` / `manage` | Cost center / dimensional reporting tags |
| `module_lock_list`, `module_lock_set` | `period:read` / `module_lock:manage` | Module-level date cutoff locks (`sales`, `purchases`, `banking`, `accountant`) |
| `csv_import_preview`, `csv_import_execute` | `import:manage` | Validated bulk CSV onboarding for entities and opening balances |
| `workflow_rule_list`, `workflow_rule_create`, `workflow_rule_execute`, `scheduled_report_list`, `scheduled_report_create`, `scheduled_report_run_due` | `workflow:read` / `manage` | Automated threshold/overdue workflow rules and scheduled report runs |
| `portal_token_list`, `portal_token_create`, `portal_token_revoke` | `portal:manage` | Manage Customer & Vendor self-service portal links |
| `audit_log_list`, `audit_health_check`, `audit_provenance_trace`, `audit_workpaper_list`, `audit_workpaper_upsert`, `audit_pack_export` | `audit:read` / `review` | Immutable audit logs, CPA anomaly workbench, provenance tracing, workpapers, and export pack |
| `error_log_list`, `error_log_resolve` | `error_log:read` / `manage` | Persistent error log diagnostics and resolution |
| `integration_providers`, `integration_list`, `integration_connect`, `integration_disconnect`, `integration_ai_permissions_update`, `integration_oauth_authorize_url`, `integration_oauth_callback`, `integration_test_connection`, `integration_status`, `integration_remote_read`, `integration_remote_write`, `integration_import`, `integration_export`, `integration_sync`, `integration_mappings_list`, `integration_mapping_upsert` | `integration:*` (+ AI toggles) | Connect/OAuth/sync external platforms (Xero, QuickBooks, DATEV, Zoho Books, Sage, Exact) with granular LLM Read/Write controls |

## Implemented MCP Resources & Prompts

- **Resources**:
  - `accounting://tenant/current`: Current tenant profile JSON.
  - `accounting://organizations`: Active organizations summary JSON.
  - `accounting://session/permissions`: Active MCP session identity, token scopes, organization allowlists, and effective RBAC permissions.
  - `accounting://tax/regimes`: Supported country GST/VAT/Sales Tax regimes.
- **Prompts**:
  - `onboard_organization`: Guided prompt template for configuring a new legal entity's currency, fiscal year, and accounting basis.
