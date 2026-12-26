# Security Architecture (Phase 1)

## Authentication
- **Password Hashing**: Passwords are hashed using **Argon2id** (`argon2` crate) with per-password random cryptographic salts. Passwords and secrets are never logged or returned in API responses.
- **JWT Access Tokens**: Short-lived HS256 JWTs carrying `sub` (user ID), `tenant_id`, `email`, and expiration.
- **Refresh Tokens**: Cryptographically random opaque tokens; only their SHA-256 hash is persisted in `refresh_tokens`. Refreshing rotates the token and revokes the old one.
- **Scoped MCP Tokens**: Generated with `mcp_` prefix, SHA-256 hashed in `mcp_tokens`, carrying explicit `scopes`, optional `allowed_organization_ids`, `is_service_account` flag, and expiration/revocation support.

## Authorization & Tenant Isolation
- Every tenant-scoped SQL query requires `tenant_id = $1` derived exclusively from the authenticated `AuthContext` (never from untrusted request body fields).
- Every REST endpoint and MCP tool checks the user's effective RBAC permissions (combining tenant role and optional per-organization role override).
- For scoped MCP tokens, both the token's `scopes` AND the owning user's RBAC permissions must permit the action.

## Audit Logging
- Every mutating action (registration, login, tenant update, organization create/update/archive, settings update, role assignment, MCP token creation/revocation) writes an immutable record to `audit_logs` with `source_interface` (`web`, `rest_api`, `mcp_http`, `mcp_stdio`), `user_id`, `tenant_id`, optional `organization_id`, and JSON diffs.
- PostgreSQL `BEFORE UPDATE` and `BEFORE DELETE` triggers prevent tampering with `audit_logs`.
