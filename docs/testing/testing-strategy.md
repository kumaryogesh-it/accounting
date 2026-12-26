# Automated Testing Strategy & Runner

## Running All Tests in One Command

Run the entire automated verification suite (Rust formatting, Clippy, backend unit tests, PostgreSQL integration tests, MCP HTTP + STDIO tests, frontend Vitest component tests, TypeScript check, and Vite build) from the repository root:

```bash
make test
# or directly:
./scripts/test.sh
```

Targeted suites:
- `make test-backend` — Rust unit, API, RBAC, DB isolation, and MCP tests.
- `make test-mcp` — MCP discovery, all 11 tools, resources, prompts, token scopes/revocation/expiry, and live STDIO subprocess tests.
- `make test-frontend` — Vitest + React Testing Library tests and `tsc --noEmit`.
- `make lint` — `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings`.

## Test Coverage Matrix (Phase 1)

1. **Backend Unit Tests (`backend/src/**`)**:
   - `auth::password`: Argon2id hashing and verification.
   - `auth::jwt`: JWT roundtrip, expiration, wrong secret, and malformed token rejection.
   - `common::pagination`: Boundary clamping and offset computation.
   - `common::context`: Scoped token wildcard/exact permission matching, organization allowlist checks, and source interface identifiers.
   - `common::error`: Consistent HTTP status and MCP JSON-RPC error code mapping.
   - `mcp::permissions`: Verifies every registered MCP tool maps to an explicit RBAC permission.
   - `mcp::prompts`: Prompt rendering and unknown prompt rejection.

2. **Backend API, RBAC, & Database Integration Tests (`backend/tests/auth_tenant_org_tests.rs`)**:
   - `/health`, `/ready`, and `/api-docs/openapi.json`.
   - Full auth lifecycle: validation (422), registration, duplicate email (409), wrong password (401), `/auth/me`, refresh rotation + replay rejection, logout revocation, disabled user rejection (403).
   - Tenant get/update, member addition, role escalation prevention, and cross-tenant isolation across GET/PATCH/settings/archive.
   - Organization CRUD, ISO currency validation, duplicate code conflict, search/status filtering, settings updates, archival, and immutable archived organizations.
   - RBAC role/permission endpoints, `read_only` restrictions, per-organization `user_organization_roles` override, and PostgreSQL `audit_logs` `UPDATE`/`DELETE` immutability triggers.

3. **MCP Protocol & Transport Tests (`backend/tests/mcp_protocol_tests.rs`)**:
   - JSON-RPC 2.0 `initialize`, `ping`, invalid version (`-32600`), unknown method (`-32601`), and unauthenticated rejection (`-32001`).
   - `tools/list`, `resources/list`, `resources/read`, `prompts/list`, `prompts/get`.
   - End-to-end `tools/call` coverage for all 11 Phase 1 tools (`tenant_get`, `tenant_update`, `organization_list`, `organization_get`, `organization_create`, `organization_update`, `organization_archive`, `organization_settings_get`, `organization_settings_update`, `currency_list`, `audit_log_list`).
   - Scoped MCP token enforcement (`allowed_organization_ids`, narrow scopes, expired tokens, revoked tokens).
   - Live STDIO transport subprocess test (`accounting-backend --stdio --token ...`).

4. **Frontend Automated Tests (`frontend/src/**/*.test.{ts,tsx}`)**:
   - `localization/translations.test.tsx`: EN/AR translation key parity and RTL (`dir="rtl"`) switching.
   - `services/api.test.ts`: Token persistence, Bearer + `x-source-interface: web` headers, and `ApiError` parsing.
   - `pages/AuthPage.test.tsx`: Form validation, login/register toggle, and API submission.
   - `pages/OrganizationsPage.test.tsx`: Organization listing and create-form interaction.
   - `pages/McpPage.test.tsx`: Scoped MCP token generation and one-time secret display.

## Rule for All Future Enhancements

Every new module, endpoint, accounting rule, MCP tool, or UI page **must** ship with automated tests in the same commit covering unit logic, PostgreSQL integration / accounting invariants, MCP discovery/execution/permissions, and frontend component behavior, and must pass `./scripts/test.sh`.
