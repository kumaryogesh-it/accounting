# Security Architecture

## 1. Authentication & Credential Storage
- **Password Hashing (`auth::password`)**: Argon2id (`argon2` crate) with unique per-password cryptographic random salts (`hash_password`, `verify_password`). Passwords and tokens are never logged or returned in API responses.
- **JWT Access Tokens (`auth::jwt`)**: Short-lived HS256 JWTs (`encode_access_token`, `decode_access_token`) signed with `JWT_SECRET`, containing `sub`, `tenant_id`, `email`, and expiration.
- **Refresh Tokens**: Cryptographically random opaque tokens stored strictly as SHA-256 hashes in `refresh_tokens` (`AuthService::sha256_hex`). `AuthService::refresh` rotates tokens and revokes the previous token atomically.
- **Scoped MCP Tokens**: Generated with `mcp_` prefix (`AuthService::create_mcp_token`), persisted as SHA-256 hashes in `mcp_tokens` with explicit `scopes`, optional `allowed_organization_ids`, `is_service_account`, expiration, and immediate revocation (`revoke_mcp_token`).
- **External OAuth2 Credentials (`common::crypto`)**: Client secrets, OAuth2 access tokens, refresh tokens, and PKCE code verifiers for Xero, QuickBooks Online, DATEV, Zoho Books, Sage, and Exact Online are encrypted at rest via `encrypt_secret` (SHA-256 CTR + Encrypt-then-MAC `enc:v1:...`) and verified/decrypted via `decrypt_secret` exclusively inside `IntegrationService`. Plaintext secrets are never serialized into REST or MCP responses.

## 2. Authorization, Tenant Isolation & Dual-Layer LLM Safety
- **Tenant Isolation**: Every tenant-owned query filters by `tenant_id = $1` sourced exclusively from the verified `AuthContext`. Cross-tenant resource UUIDs return `404 Not Found`.
- **RBAC (`RbacService`)**: Every REST handler and MCP tool enforces `RbacService::require_permission`, resolving per-organization role overrides (`user_organization_roles`) or tenant role (`tenant_users`), intersected with `AuthContext::token_scopes` and `allowed_organization_ids` for MCP clients.
- **LLM / AI External Accounting Governance**: External accounting connections (`integrations`) default to `ai_read_enabled = FALSE` and `ai_write_enabled = FALSE`. Calls originating from `SourceInterface::McpHttp` or `McpStdio` must pass both RBAC/MCP token scopes (`integration:read`, `integration:write`, `integration:sync`) AND the per-connector AI flag (`IntegrationService::enforce_ai_gate`), otherwise failing with `403 Forbidden`.

## 3. Audit Immutability & Redacted Error Telemetry
- **Audit Logs (`AuditService::record`)**: Every financial posting, reversal, reconciliation, approval, permission toggle, and external read/write logs `user_id`, `tenant_id`, `organization_id`, `source_interface` (`web`, `rest_api`, `mcp_http`, `mcp_stdio`), `mcp_token_id`, `mcp_client_name`, and diffs to `audit_logs`, protected against mutation by PostgreSQL `BEFORE UPDATE` / `BEFORE DELETE` triggers.
- **Error Telemetry (`ErrorLogService`)**: Automatically redacts sensitive keys (`password`, `token`, `secret`, `authorization`, `cookie`, `api_key`, etc.) via `ErrorLogService::redact_json` prior to persisting into `error_logs` and structured log files.
