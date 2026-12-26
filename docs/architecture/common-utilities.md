# Shared Core Utilities & Infrastructure Functions

All shared backend primitives live in `backend/src/common/`, `backend/src/auth/`, `backend/src/config/`, `backend/src/database/`, and `backend/src/middleware/`. Business services invoke these functions rather than duplicating financial math, security checks, or export formatting.

---

## 1. Financial Billing, FX, Aging & Sequences (`backend/src/common/billing.rs`)

- **`compute_billing_totals(lines: &[BillingLineInput], exchange_rate: Decimal, decimal_places: u32) -> Result<ComputedBillingTotals, AppError>`**:
  - Validates at least 1 line item, `quantity > 0`, `unit_price >= 0`, `tax_rate >= 0`.
  - Computes each line using exact `rust_decimal::Decimal` rounding (`round_dp(decimal_places)`):
    - `line_subtotal = (quantity * unit_price).round_dp(dp)`
    - `tax_amount = (line_subtotal * tax_rate / 100).round_dp(dp)`
    - `line_total = line_subtotal + tax_amount`
  - Computes `functional_total = (total_amount * exchange_rate).round_dp(dp)`.
- **`resolve_org_fx(pool, tenant_id, org_id, requested_currency, requested_rate, effective_date) -> Result<(String, u32, String, Decimal, NaiveDate, String), AppError>`**:
  - Loads organization `functional_currency` and `currencies.decimal_places`.
  - If transaction currency == functional currency, returns rate `1` and source `'functional'`; otherwise validates explicit rate or calls `CurrencyService::resolve_rate_internal`.
- **`resolve_org_account_tx(tx, org_id, explicit_account_id, preferred_codes, required_type) -> Result<Uuid, AppError>`**:
  - Resolves explicit or default Chart of Accounts ID (e.g., `1200 Accounts Receivable`, `2000 Accounts Payable`, `1010 Cash`, `2200 Tax Payable`, `4010 Sales Revenue`, `6030 Expense`) within the active transaction.
- **`next_document_number_tx(tx, org_id, kind: SequenceKind) -> Result<String, AppError>`**:
  - Generates sequential, organization-scoped document identifiers within a database transaction for `SequenceKind::Invoice` (`INV-YYYY-NNNNN`), `SequenceKind::Bill` (`BILL-YYYY-NNNNN`), and `SequenceKind::Payment` (`PAY-YYYY-NNNNN`).
- **`classify_aging_bucket(days_overdue: i64) -> &'static str`**:
  - Maps `<= 0` → `current`, `1..=30` → `days_1_30`, `31..=60` → `days_31_60`, `61..=90` → `days_61_90`, `> 90` → `days_90_plus`.
- **`build_aging_report(org_id, functional_currency, as_of_date, rows: Vec<OpenAgingRow>) -> AgingReport`**:
  - Aggregates open receivables/payables per party (`AgingPartySummary`) and overall `AgingBuckets` strictly in `Decimal` arithmetic using functional currency amounts (`functional_outstanding`).

---

## 2. Cryptographic Credentials & PKCE (`backend/src/common/crypto.rs`)

- **`encrypt_secret(plaintext: &str) -> String`**:
  - Encrypts sensitive strings (OAuth access/refresh tokens, client secrets, PKCE verifiers) with SHA-256 CTR + SHA-256 MAC (Encrypt-then-MAC) keyed from `INTEGRATION_ENCRYPTION_KEY` (or `JWT_SECRET` fallback) using a 16-byte cryptographic random nonce (`enc:v1:<nonce_hex>:<ciphertext_hex>:<mac_hex>`).
- **`decrypt_secret(encoded: &str) -> Result<String, AppError>`**:
  - Verifies MAC in constant time before decrypting and returning UTF-8 plaintext; returns `AppError::Internal` if tampered or malformed.
- **`pkce_code_challenge(verifier: &str) -> String`**:
  - Computes URL-safe unpadded Base64url `SHA256(verifier)` for OAuth 2.0 PKCE S256 flows (used by DATEV / Xero / QBO).
- **`generate_random_urlsafe(num_bytes: usize) -> String`**:
  - Generates URL-safe Base64url tokens for CSRF `state` and PKCE verifiers.

---

## 3. Outbound HTTP/HTTPS Client (`backend/src/common/http_client.rs`)

- **`send_request(method, url, headers_list, body, timeout) -> Result<HttpResponse, AppError>`**:
  - Supports both `http://` (TCP) and `https://` (`rustls` + `webpki-roots` root certificates via ring crypto provider) without requiring external HTTP client crate downloads.
  - Parses status codes, response headers, `Content-Length`, and `Transfer-Encoding: chunked` payloads cleanly.

---

## 4. Multi-Format Statement Exporter (`backend/src/common/export.rs`)

- **`ExportTable`**: Metadata + tabular representation (`title`, `organization_label`, `period_label`, `currency_code`, `generated_at`, `headers`, `rows`).
- **`render_csv(table: &ExportTable) -> Vec<u8>`**: RFC 4180 CSV escaping plus report metadata header comments/rows.
- **`render_pdf(table: &ExportTable) -> Vec<u8>`**: Pure-Rust multi-page PDF 1.4 generator (`%PDF-1.4`) using Courier monospace fixed-width grid formatting, page wrapping, xref table, and trailer.
- **`render_xlsx(table: &ExportTable) -> Vec<u8>`**: Pure-Rust OOXML Excel `.xlsx` generator packaged as a valid STORE ZIP archive (`[Content_Types].xml`, `_rels/.rels`, `xl/workbook.xml`, `xl/_rels/workbook.xml.rels`, `xl/worksheets/sheet1.xml`) with CRC32 checksums.
- **`encode_base64(input: &[u8]) -> String`**: Encodes binary PDF/XLSX payloads for MCP `report_export` responses.

---

## 5. Execution Context, Errors & Pagination

- **`backend/src/common/context.rs`**:
  - `SourceInterface` (`Web`, `RestApi`, `McpHttp`, `McpStdio`, `Worker`, `System`) + `as_str()`.
  - `AuthContext` carrying `user_id`, `tenant_id`, `email`, `is_super_admin`, `source_interface`, `mcp_token_id`, `mcp_client_name`, `token_scopes`, `allowed_organization_ids`, `ip_address`, `request_id`.
  - `token_allows_scope(permission)` and `token_allows_organization(org_id)`.
- **`backend/src/common/error.rs`**:
  - `AppError` (`Validation`, `Unauthorized`, `Forbidden`, `NotFound`, `Conflict`, `Database`, `Internal`).
  - Maps `code()` (`VALIDATION_ERROR`, `UNAUTHORIZED`, `FORBIDDEN`, `NOT_FOUND`, `CONFLICT`, `INTERNAL_ERROR`), HTTP `status_code()` (`422`, `401`, `403`, `404`, `409`, `500`), and JSON-RPC `mcp_error_code()` (`-32602`, `-32001`, `-32003`, `-32004`, `-32009`, `-32603`), automatically capturing internal/unexpected errors into PostgreSQL `error_logs`.
- **`backend/src/common/pagination.rs`**:
  - `PaginationParams::normalized()` clamping `page >= 1` and `per_page` within `[1, 100]`, computing SQL `OFFSET`.

---

## 6. Auth, Database & Error Capture (`auth/`, `database/`, `middleware/`)

- **`auth::password`**: `hash_password` (Argon2id with OsRng salt) and `verify_password`.
- **`auth::jwt`**: `encode_access_token` and `decode_access_token` (HS256 `JwtClaims`).
- **`AuthService` (`backend/src/auth/service.rs`)**: `register`, `login`, `refresh`, `logout`, `me`, `create_mcp_token`, `list_mcp_tokens`, `revoke_mcp_token`, `authenticate_bearer`, `generate_random_token`, `sha256_hex`.
- **`database/mod.rs`**: `create_pool` and `run_migrations`.
- **`middleware::error_capture_middleware`**: Intercepts `>= 400` responses & captures sanitized context via `ErrorLogService::record`.
