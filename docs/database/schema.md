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
