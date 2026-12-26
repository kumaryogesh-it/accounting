# Automated Testing Strategy & Test Suite Inventory

Run the entire automated verification suite (Rust formatting, Clippy `-D warnings`, backend unit tests, PostgreSQL integration suites, MCP HTTP + STDIO tests, seed idempotency test, frontend Vitest tests, TypeScript check, and Vite production build) with:

```bash
make test
# or directly:
./scripts/test.sh
```

---

## 1. Backend Unit Tests (`backend/src/**` — 23 Tests)
- `auth::password`: Argon2id hashing and verification roundtrip.
- `auth::jwt`: JWT roundtrip, expiry rejection, wrong secret, and malformed token rejection.
- `common::pagination`: Boundary clamping and offset computation.
- `common::context`: Scoped token permissions, organization allowlists, and source interface constraints.
- `common::error`: HTTP status and MCP JSON-RPC error code mapping.
- `common::billing`: Exact decimal line/tax/FX billing calculation (`computes_exact_decimal_line_and_tax_totals`) and aging buckets (`builds_aging_buckets_and_totals_accurately`).
- `common::export`: Valid CSV, `%PDF-1.4`, and OOXML STORE-ZIP XLSX headers (`renders_valid_csv_pdf_and_xlsx_headers`).
- `common::crypto`: Encrypt-then-MAC credential encryption roundtrip and ciphertext tamper rejection (`encrypt_and_decrypt_roundtrip_and_tamper_detection`).
- `modules::chart_of_accounts::service`: Normal balance derivation and signed net balance math.
- `modules::journal_entries::service`: Single-line and unbalanced journal rejection.
- `modules::banking::service`: CSV parsing and deterministic SHA-256 duplicate hashes.
- `modules::inventory::service`: Perpetual weighted-average costing and negative-stock rejection (`perpetual_weighted_average_and_stock_check`).
- `modules::payroll::service`: Exact decimal gross-to-net, employee/employer tax, and accrual balance (`calculates_gross_to_net_and_employer_tax_exactly`).
- `modules::reporting::service`: Per-ledger opening balance, period movement, and closing balance calculation (`computes_per_ledger_opening_movement_and_closing_balances`).
- `modules::audit::service`: Audit Health Score computation and cleared-finding penalty removal (`computes_audit_health_score_and_clears_reviewed_findings`).
- `modules::taxation::service`: Country GST intra-state CGST+SGST vs inter-state IGST and tax-inclusive VAT extraction (`calculates_india_gst_intra_vs_inter_state_and_inclusive_vat`).
- `modules::error_logs::service`: Nested password/secret/token JSON redaction (`redact_json_strips_nested_secrets_and_passwords`).
- `mcp::permissions`: Enforces every registered MCP tool has an explicit RBAC permission mapping.
- `mcp::prompts`: Prompt template rendering and unknown prompt rejection.

---

## 2. Backend PostgreSQL & MCP Integration Suites (`backend/tests/` — 13 Test Binaries)
- `auth_tenant_org_tests.rs`: Auth lifecycle, RBAC overrides, audit immutability, multi-company atomic onboarding (`coa_template` + fiscal year), tenant isolation.
- `accounting_engine_tests.rs`: Two-layer double-entry balancing, posted entry immutability triggers, period locks/closing, reversals.
- `multi_currency_and_localization_tests.rs`: Historical & inverse FX resolution, currency conversion, FX revaluation journal posting, user language preferences.
- `billing_ap_ar_tests.rs`: Customer/supplier workflows, invoices/bills, partial & full payments, double-entry postings/reversals, 30/60/90+ aging, party statements.
- `banking_reconciliation_tests.rs`: Bank account creation, CSV import deduplication, auto-match, partial match, unmatch, fee adjustments, zero-difference completion, MCP `bank_reconciliation_complete`.
- `reporting_tests.rs`: Profit & Loss, Balance Sheet (`Assets = Liabilities + Equity`), Cash Flow (`indirect` and `direct` cash reconciliation), Per-Ledger Activity (`ledger-activity` transaction counts & balances), PDF/XLSX/CSV/JSON exports (`ledger_summary`), tenant isolation, MCP `report_*` parity (`report_general_ledger`).
- `integrations_tests.rs`: Real HTTP calls against local mock Xero (`Xero-Tenant-Id`), QuickBooks Online (`/v3/company/{realm}/...`), and DATEV (`datav` alias, `X-DATEV-Client-Id`, PKCE URL), secret masking, import sync idempotency, double-entry check on external writes, and dual-layer LLM read/write permission enforcement.
- `inventory_and_payroll_tests.rs`: Perpetual SKU creation, weighted-average receipt/issue calculations, negative-stock rejection, employee creation/update, gross-to-net payroll run lifecycle (`draft` -> `approved` -> `paid` -> `cancelled` reversal), Trial Balance invariant, tenant isolation, and MCP `inventory_*` / `payroll_*` tool parity.
- `taxation_tests.rs`: Country auto-provisioning (`IN` GST & `GB` UK VAT), rate versioning with historical preservation, Invoice/Bill `tax_code_id` resolution, GSTR-3B return generation/filing/GL settlement, tenant isolation, and MCP `tax_*` tool parity.
- `audit_workbench_tests.rs`: Automated CPA control checks, Segregation of Duties, duplicate bill detection, round-sum outlier & weekend cutoff detection, workpaper sign-offs, document-to-GL provenance tracing, tenant isolation, and MCP `audit_*` tool parity.
- `error_logging_tests.rs`: HTTP 4xx/5xx, MCP error capture, client telemetry ingestion, secret redaction, resolution.
- `mcp_protocol_tests.rs`: JSON-RPC 2.0 protocol, resources, prompts, token scope/org isolation, live STDIO transport subprocess.
- `seed_demo_tests.rs`: `seed_demo` population, idempotency, and double-entry balance check across demo data.

---

## 3. Frontend Vitest Suites (`frontend/src/**/*.test.{ts,tsx}` — 23 Test Files, 30 Tests)
- Design System & Core: `components/ui/ui.test.tsx` (ThemeProvider toggle, DataTable sorting/filtering, Modal/StatCard/Badge), `services/api.test.ts`, `localization/translations.test.tsx`.
- Pages: `AuthPage.test.tsx`, `OrganizationsPage.test.tsx`, `OrganizationDetailPage.test.tsx`, `ChartOfAccountsPage.test.tsx`, `JournalsPage.test.tsx`, `LedgerPage.test.tsx`, `CurrenciesPage.test.tsx`, `AccountsReceivablePage.test.tsx`, `InvoicesPage.test.tsx`, `AccountsPayablePage.test.tsx`, `BillsPage.test.tsx`, `BankingPage.test.tsx`, `InventoryPage.test.tsx`, `PayrollPage.test.tsx`, `TaxationPage.test.tsx`, `ReportsPage.test.tsx`, `IntegrationsPage.test.tsx`, `McpPage.test.tsx`, `AuditPage.test.tsx`, `ErrorLogsPage.test.tsx`.
