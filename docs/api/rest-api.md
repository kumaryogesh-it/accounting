# REST API Specification (Phase 1)

Interactive OpenAPI 3.1 documentation is served by the backend at `GET /docs` (Swagger UI) and `GET /api-docs/openapi.json`.

## System Endpoints
- `GET /health` — Liveness probe (`status`, `version`).
- `GET /ready` — Readiness probe verifying PostgreSQL connectivity (`SELECT 1`).

## Authentication (`/api/v1/auth`)
- `POST /api/v1/auth/register` — Registers a new user, creates an initial tenant, assigns `org_admin`, and returns JWT + refresh token.
- `POST /api/v1/auth/login` — Authenticates email/password and returns JWT + refresh token.
- `POST /api/v1/auth/refresh` — Exchanges a valid refresh token for a new token pair (rotates token).
- `POST /api/v1/auth/logout` — Revokes the submitted refresh token.
- `GET /api/v1/auth/me` — Returns current authenticated user, tenant, effective permissions, and available tenants.

## Tenants (`/api/v1/tenants`)
- `GET /api/v1/tenants/current` — Retrieves current tenant details (`tenant:read`).
- `PATCH /api/v1/tenants/current` — Updates current tenant name/settings (`tenant:update`).
- `GET /api/v1/tenants/current/users` — Lists members of the current tenant (`tenant:read`).
- `POST /api/v1/tenants/current/users` — Invites/adds an existing or new user to the tenant with a role (`tenant:manage_users`).

## Organizations (`/api/v1/organizations`)
- `GET /api/v1/organizations` — Paginated list of organizations with optional `status` and `search` filters (`organization:list`).
- `POST /api/v1/organizations` — Creates an organization, initializes `organization_settings` & reporting currency, and optionally bootstraps `coa_template` (`ifrs_standard` | `us_gaap_standard`) and `generate_fiscal_year` (`organization:create`, plus `account:create` / `period:manage` when bootstrapping).
- `GET /api/v1/organizations/:id` — Retrieves an organization (`organization:read`).
- `PATCH /api/v1/organizations/:id` — Updates organization details (`organization:update`).
- `POST /api/v1/organizations/:id/archive` — Archives an organization (`organization:archive`).
- `GET /api/v1/organizations/:id/settings` — Retrieves organization settings (`organization:read`).
- `PATCH /api/v1/organizations/:id/settings` — Updates organization accounting, currency/localization, and approval settings (`organization:update`).

## Currencies, RBAC, MCP Tokens & Audit
- `GET /api/v1/currencies` — Lists active ISO 4217 currencies.
- `GET /api/v1/rbac/roles` — Lists system and tenant custom roles with permissions (`role:read`).
- `GET /api/v1/rbac/permissions` — Lists all defined system permissions (`role:read`).
- `GET /api/v1/mcp-tokens` — Lists scoped MCP tokens for the current tenant (`mcp_token:read`).
- `POST /api/v1/mcp-tokens` — Creates a scoped MCP token and returns the plaintext token once (`mcp_token:manage`).
- `POST /api/v1/mcp-tokens/:id/revoke` — Revokes an MCP token (`mcp_token:manage`).
- `GET /api/v1/audit-logs` — Paginated immutable audit log query with organization, interface, resource, and text search filters (`audit:read`).
- `GET /api/v1/organizations/{org_id}/audit/workbench` — Runs automated CPA control checks (Double-Entry, Balance Sheet, SoD, duplicate bills, high-value/round-sum outliers, cutoff, bank recon, tax/MCP oversight) and returns Health Score (`audit:read`).
- `GET/POST /api/v1/organizations/{org_id}/audit/workpapers` — Lists and creates/updates auditor sign-off reviews and notes (`audit:read` / `audit:review`).
- `GET /api/v1/organizations/{org_id}/audit/provenance` & `GET .../audit/export` — Traces document -> GL journal -> audit logs and exports PDF/XLSX/CSV/JSON Audit Readiness Packs (`audit:read`).
- `GET /api/v1/error-logs` — Paginated persistent error log query (`error_log:read`).
- `POST /api/v1/error-logs/{id}/resolve` — Marks an error log resolved (`error_log:manage`).
- `POST /api/v1/error-logs/client` — Ingests frontend/proxy runtime and 5xx error diagnostics.

## Phase 2: Core Accounting (`/api/v1/organizations/{org_id}/...`)
- `GET/POST /accounts`, `POST /accounts/template`, `GET /accounts/hierarchy`, `GET/PATCH /accounts/{id}`, `POST /accounts/{id}/archive`, `GET /accounts/{id}/balance`
- `GET/POST /periods`, `POST /periods/generate-fiscal-year`, `POST /periods/{id}/lock|close|reopen`
- `GET/POST /journals`, `GET/PATCH/DELETE /journals/{id}`, `POST /journals/{id}/validate|submit|approve|post|reverse`
- `GET /ledger`, `GET /ledger/trial-balance`, `GET /ledger/summary`

## Multi-Currency & User Preferences
- `PATCH /api/v1/auth/me/preferences` — Updates the authenticated user's `preferred_language`.
- `GET/POST /api/v1/organizations/{org_id}/currencies/exchange-rates` — Lists and creates dated exchange rates (`currency:read` / `currency:manage`).
- `GET /api/v1/organizations/{org_id}/currencies/exchange-rates/lookup` — Resolves direct or inverse rate as of a date.
- `POST /api/v1/organizations/{org_id}/currencies/convert` — Exact decimal currency conversion.
- `GET /api/v1/organizations/{org_id}/currencies/revaluations` & `POST .../revalue` — Foreign currency balance revaluation posting FX gain/loss double-entry journals.

## Phase 4: Accounts Receivable & Accounts Payable (`/api/v1/organizations/{org_id}/...`)
- `GET/POST /customers`, `GET/PATCH /customers/{id}`, `GET /customers/{id}/statement` — Customer directory management and chronological statement (`customer:read` / `customer:manage`).
- `GET/POST /invoices`, `GET/PATCH /invoices/{id}` — Sales invoice creation & draft editing (`invoice:read` / `invoice:create`).
- `POST /invoices/{id}/approve`, `POST /invoices/{id}/send`, `POST /invoices/{id}/payments`, `POST /invoices/{id}/cancel` — Approves (posting Debit AR / Credit Revenue & Tax), marks sent, records customer receipts (posting Debit Cash / Credit AR), or cancels unpaid invoices (reversing posted GL entries).
- `GET /receivables/aging` — Accounts Receivable 30/60/90+ day aging summary & open invoices (`invoice:read`).
- `GET/POST /suppliers`, `GET/PATCH /suppliers/{id}`, `GET /suppliers/{id}/statement` — Supplier/vendor directory management and chronological statement (`supplier:read` / `supplier:manage`).
- `GET/POST /bills`, `GET/PATCH /bills/{id}` — Supplier bill entry & draft editing (`bill:read` / `bill:create`).
- `POST /bills/{id}/approve`, `POST /bills/{id}/payments`, `POST /bills/{id}/cancel` — Approves (posting Debit Expense & Tax / Credit AP), records vendor payments (posting Debit AP / Credit Cash), or cancels unpaid bills (reversing posted GL entries).
- `GET /payables/aging` — Accounts Payable 30/60/90+ day aging summary & open bills (`bill:read`).

## Phase 4: Banking & Bank Reconciliation (`/api/v1/organizations/{org_id}/...`)
- `GET/POST /bank-accounts` — Lists and creates bank accounts linked to active asset GL accounts (`banking:read` / `banking:manage`).
- `GET /bank-accounts/{id}/transactions` & `POST .../transactions/import` — Lists and imports bank statement rows (JSON or CSV) with SHA-256 duplicate detection.
- `GET/POST /bank-reconciliations`, `GET /bank-reconciliations/{id}` — Manages statement reconciliation sessions and lists unmatched bank/GL items.
- `POST .../auto-match`, `POST .../match`, `DELETE .../matches/{match_id}` — Automatically, manually, or partially matches statement rows against posted GL journal lines without mutating posted entries.
- `POST .../adjustments`, `POST .../complete` — Posts auditable double-entry bank fee/interest adjustment journals and completes reconciliation once `difference == 0`.

## Phase 3: Financial Statements & Exports (`/api/v1/organizations/{org_id}/reports/...`)
- `GET /reports/profit-and-loss` — Generates the Profit & Loss (Income) statement from posted General Ledger lines with optional comparative period variance, `% of revenue`, and reporting currency translation (`report:read`).
- `GET /reports/balance-sheet` — Generates the Balance Sheet (`Assets = Liabilities + Equity`, including Current Period Earnings) as of a date with optional comparative period (`report:read`).
- `GET /reports/cash-flow` — Generates the Cash Flow statement supporting both `indirect` and `direct` methods with cash balance reconciliation (`report:read`).
- `GET /reports/ledger-activity` — Generates the Per-Ledger Transaction Summary showing transaction counts, journal line counts, opening/closing balances, debits, credits, and last transaction date per account (`report:read`).
- `GET /reports/export` — Streams downloadable `pdf`, `xlsx`, `csv`, or `json` exports for `profit_and_loss`, `balance_sheet`, `cash_flow`, `trial_balance`, `ledger_summary`, `ar_aging`, and `ap_aging` (`report:export`).

## Phase 7: External Accounting Integrations (`/api/v1/...`)
- `GET /integrations/providers` — Lists supported accounting connectors (`quickbooks_online`, `xero`, `datev` / `datav`, `zoho_books`, `sage`, `exact_online`) and their OAuth2 / API schemas.
- `GET/POST /organizations/{org_id}/integrations` & `GET /integrations/{id}` — Lists, configures/connects, and inspects external accounting connections (`integration:read` / `integration:manage`).
- `POST .../disconnect`, `PATCH .../ai-permissions` — Revokes credentials and toggles explicit per-connector LLM Read (`ai_read_enabled`) and LLM Write (`ai_write_enabled`) flags (`integration:manage`).
- `POST .../oauth/authorize-url`, `POST .../oauth/callback`, `POST .../test` — Builds OAuth2 (and PKCE) authorize URLs, exchanges tokens, and tests live connectivity.
- `GET/POST .../remote` — Directly reads normalized entities (`accounts`, `customers`, `suppliers`, `invoices`, `bills`, `journals`) or writes accounts, invoices, bills, and balanced journals to external platforms (`integration:read` / `integration:write`).
- `POST .../sync`, `GET/POST .../mappings` — Runs `import`, `export`, or `bidirectional` synchronization jobs and manages ID mappings (`integration:sync` / `integration:manage`).

## Inventory & Payroll (`/api/v1/organizations/{org_id}/...`)
- `GET/POST /inventory/items`, `GET /inventory/valuation` — Lists/creates SKUs and fetches real-time perpetual valuation summary (`inventory:read` / `inventory:manage`).
- `GET /inventory/movements`, `POST /inventory/items/{item_id}/movements` — Lists stock movements and records receipts, sales issues, opening balances, or adjustments with atomic GL journal postings (`inventory:read` / `inventory:adjust`).
- `GET/POST /payroll/employees`, `PUT /payroll/employees/{employee_id}` — Manages employee compensation, tax rates, deductions, and status (`payroll:read` / `payroll:manage`).
- `GET/POST /payroll/runs`, `GET /payroll/runs/{run_id}` — Lists, creates draft gross-to-net runs, and inspects payslip breakdowns (`payroll:read` / `payroll:manage`).
- `POST /payroll/runs/{run_id}/approve`, `POST .../pay`, `POST .../cancel` — Approves run (posting accrual JE), disburses cash (posting payment JE), or cancels run (reversing approved accrual JE).

## GST / VAT & Country Tax Compliance (`/api/v1/...`)
- `GET /tax/regimes` & `GET /organizations/{org_id}/tax/profile` — Lists supported country GST/VAT/Sales Tax regimes and active organization statutory profile (`tax:read`).
- `GET/POST /organizations/{org_id}/tax/codes`, `GET .../codes/{tax_id}`, `POST .../codes/{tax_id}/rates` — Manages tax codes and adds immutable effective-dated rate versions (`tax:read` / `tax:manage`).
- `POST /organizations/{org_id}/tax/bootstrap` & `POST .../tax/calculate` — Provisions country tax defaults (`IN`, `GB`, `AE`, `DE`, `FR`, `NL`, `ES`, `SG`, `AU`, `CA`, `US`) and computes deterministic inclusive/exclusive + CGST/SGST/IGST splits.
- `GET/POST /organizations/{org_id}/tax/returns`, `GET .../returns/{return_id}`, `POST .../file`, `POST .../settle` — Generates periodic GST/VAT returns with country boxes, files them, and posts GL tax settlement/refund journals (`tax:manage` / `tax:file`).

## MCP Transport
- `POST /mcp` — Streamable HTTP JSON-RPC 2.0 MCP endpoint.
