# Third-Party Accounting Integrations & LLM Permission Architecture

Implemented in `backend/src/modules/integrations/` (`model.rs`, `connector.rs`, `providers.rs`, `extended_connectors.rs`, `service.rs`), `migrations/0012_create_integrations.sql`, and `migrations/0026_expand_integration_providers.sql`.

---

## 1. Unified Connector Trait (`AccountingConnector`)

Every external provider adapter implements `AccountingConnector` (`connector.rs`):
- Metadata & URL Resolution: `metadata()`, `resolved_api_base(creds)` (`production`, `sandbox`, or `custom` override).
- Connectivity: `test_connection(creds) -> ConnectionHealth`.
- Read Operations: `list_accounts`, `list_customers`, `list_suppliers`, `list_invoices`, `list_bills`, `list_journals`.
- Write Operations: `create_account`, `create_invoice`, `create_bill`, `create_journal` (enforcing `validate_write_journal`: at least 2 lines, `total_debit == total_credit > 0`).

### Supported Platforms (16 Integrations)

1. **`quickbooks_online`** (`quickbooks`, `qbo`, `intuit`) — Intuit QuickBooks Online REST API v3 (`/query`, `/account`, `/invoice`, `/bill`, `/journalentry`).
2. **`xero`** — Xero Accounting API v2.0 with mandatory `Xero-Tenant-Id` header (`/Accounts`, `/Contacts`, `/Invoices`, `/ManualJournals`).
3. **`datev`** (`datav`) — DATEV Accounting REST API with OAuth 2.0 + PKCE S256 and `X-DATEV-Client-Id` header.
4. **`zoho_books`** (`zoho`) — Zoho Books REST API v3 (`/chartofaccounts`, `/contacts`, `/invoices`, `/bills`, `/journals`).
5. **`sage`** (`sage_business_cloud`) — Sage Business Cloud Accounting API v3.1.
6. **`exact_online`** (`exact`) — Exact Online REST API v1 (`/financial/GLAccounts`, `/crm/Accounts`, `/salesinvoice/SalesInvoices`, `/purchaseentry/PurchaseEntries`).
7. **`freshbooks`** (`fresh_books`, `fb`) — FreshBooks Accounting API (`/expenses/categories`, `/users/clients`, `/bill_vendors/bill_vendors`, `/invoices/invoices`, `/bills/bills`).
8. **`wave`** (`waveapps`) — Wave Public GraphQL API (`POST https://gql.waveapps.com/graphql/public`) with native GraphQL queries & mutations.
9. **`dynamics_365`** (`business_central`, `d365`, `bc`, `microsoft_dynamics`) — Microsoft Dynamics 365 Business Central OData v2.0 (`/companies({companyId})/accounts`, `customers`, `vendors`, `salesInvoices`, `purchaseInvoices`, `generalLedgerEntries`).
10. **`odoo`** (`odoo_erp`, `odoo_accounting`) — Odoo Accounting REST/API bridge (`account.account`, `res.partner`, `account.move`).
11. **`sap_business_one`** (`sap_b1`, `sap`) — SAP Business One Service Layer OData (`/ChartOfAccounts`, `/BusinessPartners`, `/Invoices`, `/PurchaseInvoices`, `/JournalEntries`).
12. **`afas`** (`afas_profit`, `profit`) — Dedicated AFAS Profit GetConnector / UpdateConnector with automatic `AfasToken` authorization formatting.
13. **`netsuite`** (`oracle_netsuite`) — Oracle NetSuite SuiteTalk REST Record API v1.
14. **`myob`** (`myob_business`, `myob_accountright`) — MYOB Business / AccountRight Live REST API v2.
15. **`freeagent`** (`free_agent`) — FreeAgent UK Accounting API v2 (production & sandbox).
16. **`tally_prime`** (`tally`, `tally_erp`) — TallyPrime HTTP XML/JSON Gateway (`<ENVELOPE>/<LEDGER>/<VOUCHER>` parser & importer for Indian/APAC ledgers, sundry debtors/creditors, and vouchers).

---

## 2. Application Service, Effortless Full-Books Import & LLM Safety (`IntegrationService`)

- **`run_sync()` (1-Click Full Books Import)**:
  - Defaults to importing **all 6 entity types** (`accounts`, `customers`, `suppliers`, `invoices`, `bills`, `journals`) in strict foreign-key dependency order (`accounts` → `customers` → `suppliers` → `invoices` → `bills` → `journals`).
  - Auto-links matching existing COA account codes into `integration_mappings` cleanly to prevent duplicate account code conflicts.
  - Auto-resolves or creates missing customers/suppliers when importing AR Invoices (`AccountsReceivableService::create_invoice`) and AP Bills (`AccountsPayableService::create_bill`), recording idempotent mappings (`UNIQUE(integration_id, entity_type, external_entity_id)`).
- **Encrypted Credentials & Token Lifecycle**: Encrypts secrets, access/refresh tokens, and PKCE verifiers at rest with `common::crypto::encrypt_secret`; automatically refreshes expired OAuth access tokens.
- **Dual-Layer LLM Safety (`enforce_ai_gate`)**: All integrations default to `ai_read_enabled = FALSE` and `ai_write_enabled = FALSE`. MCP callers must pass both RBAC/token scopes and the connector's explicit AI toggle.
