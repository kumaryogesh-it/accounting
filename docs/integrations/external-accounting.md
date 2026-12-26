# Third-Party Accounting Integrations & LLM Permission Architecture

Implemented in `backend/src/modules/integrations/` (`model.rs`, `connector.rs`, `providers.rs`, `service.rs`) and `migrations/0012_create_integrations.sql`.

---

## 1. Unified Connector Trait (`AccountingConnector`)

Every external provider adapter implements `AccountingConnector` (`connector.rs`):
- Metadata & URL Resolution: `metadata()`, `resolved_api_base(creds)` (`production`, `sandbox`, or `custom` override).
- Connectivity: `test_connection(creds) -> ConnectionHealth`.
- Read Operations: `list_accounts`, `list_customers`, `list_suppliers`, `list_invoices`, `list_bills`, `list_journals`.
- Write Operations: `create_account`, `create_invoice`, `create_bill`, `create_journal` (enforcing `validate_write_journal`: at least 2 lines, `total_debit == total_credit > 0`).

### Supported Providers & Validated API Contracts (`providers.rs`)

1. **`quickbooks_online`** (aliases: `quickbooks`, `qbo`, `intuit`) — `QuickBooksOnlineConnector`:
   - OAuth 2.0 (`appcenter.intuit.com/connect/oauth2`, `oauth.platform.intuit.com/oauth2/v1/tokens/bearer`).
   - Queries via `/v3/company/{realmId}/query?query=SELECT * FROM ...` and writes via `POST /account`, `/invoice`, `/bill`, `/journalentry`.
2. **`xero`** — `XeroConnector`:
   - OAuth 2.0 (`login.xero.com`, `identity.xero.com/connect/token`, `offline_access`).
   - Supplies mandatory `Xero-Tenant-Id` header; reads/writes `/Accounts`, `/Contacts`, `/Invoices` (`Type=ACCREC` for sales, `Type=ACCPAY` for bills), and `/ManualJournals`.
3. **`datev`** (alias: `datav`, validated against DATEV Developer API) — `DatevConnector`:
   - OAuth 2.0 + PKCE S256 (`login.datev.de/openid/authorize`, `api.datev.de/token`).
   - Supplies mandatory `X-DATEV-Client-Id` header; operates on `/clients/{client_id}/accounts`, `/customers`, `/vendors`, `/documents`, and `/accounting-postings`.
4. **`zoho_books`** (`zoho`), **`sage`** (`sage_business_cloud`), **`exact_online`** (`exact`, `afas`):
   - Standardized REST adapters supporting regional `api_base_url` overrides and OAuth 2.0 token flows.

---

## 2. Application Service & Dual-Layer LLM Safety (`IntegrationService`)

- **`list_providers()`**: Returns catalog metadata, supported entities, OAuth URLs, and documentation notes.
- **`connect()` / `disconnect()` / `build_authorize_url()` / `handle_oauth_callback()`**:
  - Encrypts `client_secret`, `access_token`, `refresh_token`, and PKCE `code_verifier` at rest with `common::crypto::encrypt_secret` before storing in `integration_credentials`.
  - Redacts credentials in `audit_logs` and never exposes secrets in API/MCP payloads.
  - Transparently refreshes expired OAuth access tokens (`resolve_credentials`) when a `refresh_token` is present via `refresh_oauth_token`.
- **`update_ai_permissions()` & `enforce_ai_gate(integration, is_write)`**:
  - Connections default to `ai_read_enabled = FALSE` and `ai_write_enabled = FALSE`.
  - Any request arriving over `SourceInterface::McpHttp` or `McpStdio` must pass **both** RBAC/MCP token scopes (`integration:read`, `integration:write`, `integration:sync`) **and** the per-integration AI permission flag (`ai_read_enabled` for reads/imports, `ai_write_enabled` for writes/exports). Blocked LLM attempts return `403 Forbidden`.
- **`remote_read()` & `remote_write()`**:
  - Live reads normalized external records or pushes new/local entities (`account`, `invoice`, `bill`, `journal`) directly to the connected external system, recording `integration_mappings`, `integration_sync_jobs`, `integration_sync_logs`, and `audit_logs`.
- **`run_sync()`**:
  - Supports `import`, `export`, and `bidirectional` sync jobs with deduplication via `integration_mappings` (`UNIQUE(integration_id, entity_type, external_entity_id)` and `sync_hash`).
- **`list_mappings()` & `upsert_mapping()`**: Manages explicit local-UUID ↔ external-ID mappings.
