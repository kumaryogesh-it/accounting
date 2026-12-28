# Database Schema & Conventions (Phase 1)

## Conventions

1. **UUID Primary Keys**: All domain tables use `UUID PRIMARY KEY DEFAULT gen_random_uuid()`.
2. **Timestamps**: All mutable tables include `created_at` and `updated_at` (`TIMESTAMPTZ NOT NULL DEFAULT NOW()`), with `updated_at` maintained by `trigger_set_updated_at()`.
3. **Tenant Isolation**: Every tenant-scoped table carries `tenant_id UUID NOT NULL REFERENCES tenants(id)`.
4. **Immutable Migrations**: Migration files in `migrations/` are never altered once applied to shared environments.
5. **Immutable Audit Logs**: `audit_logs` has `BEFORE UPDATE` and `BEFORE DELETE` triggers (`trigger_prevent_mutation()`) rejecting any mutation.

## Migration History

| Version | File | Description |
|---|---|---|
| `0001` | `migrations/0001_initial_schema.sql` | Enables `pgcrypto` and defines `trigger_set_updated_at()` and `trigger_prevent_mutation()`. |
| `0002` | `migrations/0002_create_tenants.sql` | Creates `tenants` table with slug uniqueness and status check constraints. |
| `0003` | `migrations/0003_create_users_and_rbac.sql` | Creates `users`, `roles`, `permissions`, `role_permissions`, `tenant_users`, `refresh_tokens`, `mcp_tokens`, and seeds system roles & permissions. |
| `0004` | `migrations/0004_create_organizations.sql` | Creates and seeds `currencies`, plus `organizations`, `organization_settings`, and `user_organization_roles`. |
| `0005` | `migrations/0005_create_audit_logs.sql` | Creates `audit_logs` with immutability triggers and tenant/organization/resource indexes. |
| `0006` | `migrations/0006_create_error_logs.sql` | Creates `error_logs` for persistent HTTP, MCP, DB, proxy, and frontend diagnostics plus `error_log:read` and `error_log:manage` permissions. |
| `0007` | `migrations/0007_create_core_accounting.sql` | Creates `chart_of_accounts`, `accounting_periods`, `journal_entries`, `journal_lines`, double-entry & immutability triggers, and Phase 2 RBAC permissions. |
| `0008` | `migrations/0008_multi_currency_and_localization.sql` | Expands ISO 4217 currencies, adds `organization_currencies`, `exchange_rates`, `currency_revaluations`, journal FX metadata, regional formatting settings, and currency RBAC permissions. |
| `0009` | `migrations/0009_create_ap_ar_invoicing.sql` | Adds `customers`, `suppliers`, `invoices`, `invoice_lines`, `bills`, `bill_lines`, `payments`, and fine-grained AP/AR RBAC permissions. |
| `0010` | `migrations/0010_create_banking_and_reconciliation.sql` | Adds `bank_accounts`, `bank_transactions` (with duplicate `import_hash`), `bank_reconciliations`, `bank_reconciliation_matches`, and banking RBAC permissions. |
| `0011` | `migrations/0011_add_reporting_permissions.sql` | Adds `report:read` and `report:export` RBAC permissions and grants them to appropriate organization roles. |
| `0012` | `migrations/0012_create_integrations.sql` | Adds `integrations` (with `ai_read_enabled` / `ai_write_enabled` LLM permission flags), `integration_credentials` (encrypted at rest), `integration_mappings`, `integration_sync_jobs`, `integration_sync_logs`, and integration RBAC permissions. |
| `0013` | `migrations/0013_create_inventory_and_payroll.sql` | Adds `inventory_items`, `inventory_movements`, `employees`, `payroll_runs`, `payroll_run_lines`, updated_at triggers, and `inventory:*` / `payroll:*` RBAC permissions. |
| `0014` | `migrations/0014_create_taxation.sql` | Adds `taxes`, versioned `tax_rates`, `tax_returns`, `invoice_lines.tax_code_id` / `bill_lines.tax_code_id`, and `tax:read` / `tax:manage` / `tax:file` RBAC permissions. |
| `0015` | `migrations/0015_create_audit_workbench.sql` | Adds `audit_workpapers` for accountant anomaly review sign-offs and grants `audit:read` / `audit:review` permissions to accountants and auditors. |
| `0016` | `migrations/0016_create_quotes_pos_credits.sql` | Adds `quotes`, `quote_lines`, `purchase_orders`, `purchase_order_lines`, `credit_notes`, `credit_note_lines`, `credit_note_applications`, and permissions. |
| `0017` | `migrations/0017_invoice_bill_inventory_links.sql` | Links `invoice_lines` and `bill_lines` to `inventory_items` for perpetual COGS and stock receipts. |
| `0018` | `migrations/0018_create_bank_rules_and_recurring.sql` | Adds `bank_rules`, `recurring_templates`, `recurring_template_lines`, and permissions. |
| `0019` | `migrations/0019_create_fixed_assets_and_budgets.sql` | Adds `fixed_assets`, `asset_depreciation_entries`, `budgets`, `budget_lines`, and asset/budget permissions. |
| `0020` | `migrations/0020_create_documents_and_ocr.sql` | Adds `documents`, `document_extractions`, and document/OCR permissions. |
| `0021` | `migrations/0021_create_debit_notes_and_vouchers.sql` | Adds `debit_notes`, `debit_note_lines`, `debit_note_applications`, standalone `payments` party/offset columns, and voucher permissions. |
| `0022` | `migrations/0022_create_tags_locks_imports.sql` | Adds `reporting_tags`, `reporting_tag_values`, `journal_line_tags`, `module_locks`, `recurring_journals`, and `import_jobs`. |
| `0023` | `migrations/0023_create_inventory_adj_pricelists_expenses.sql` | Adds `inventory_adjustments`, `inventory_adjustment_lines`, `price_lists`, `price_list_items`, `expense_claims`, and `expense_claim_lines`. |
| `0024` | `migrations/0024_create_projects_orders_retainers.sql` | Adds `projects`, `time_entries`, `sales_orders`, `sales_order_lines`, `delivery_challans`, `delivery_challan_lines`, `retainer_invoices`, and `retainer_applications`. |
| `0025` | `migrations/0025_create_workflows_portals_india_compliance.sql` | Adds `workflow_rules`, `workflow_executions`, `scheduled_reports`, `portal_tokens`, `portal_comments`, `tds_deductions`, `gstr2b_reconciliations`, `gstr2b_entries`, and `india_einvoice_records`. |
| `0026` | `migrations/0026_expand_integration_providers.sql` | Expands `integrations` provider constraint across all 16 external accounting and ERP platforms. |
| `0027` | `migrations/0027_shared_demo_company.sql` | Provisions the canonical `demo-sandbox` tenant and assigns all active users in `tenant_users`. |

## Replicating & Verifying a Fresh Database

All `0001`–`0027` SQL files in `migrations/` are embedded into the Rust binaries (`sqlx::migrate!("../migrations")`) and automatically executed at startup in both `accounting-backend` and `seed_demo`.

To provision a brand-new database anywhere:
```bash
./scripts/seed_demo.sh postgres://user:pass@host:5432/new_accounting_db
```
Or to verify only schema creation against an empty database without demo data, start `accounting-backend` with `DATABASE_URL` pointing to the empty database — `run_migrations` creates all 93 domain tables (`94` including `_sqlx_migrations`), triggers, functions, constraints, and indexes automatically.
