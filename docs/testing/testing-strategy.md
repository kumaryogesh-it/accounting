# Testing Strategy (Phase 1)

## Test Categories

1. **Unit Tests (`backend/src/**`)**:
   - Argon2id password hashing & verification.
   - JWT generation, verification, and expiry handling.
   - Scoped MCP token prefix/hashing and scope authorization checks.
   - Request validation rules (ISO currency/country codes, organization codes).
   - Decimal precision helpers.

2. **PostgreSQL Integration Tests (`backend/tests/`)**:
   - Executes versioned migrations against `TEST_DATABASE_URL`.
   - Verifies tenant isolation: Tenant A cannot read, update, or archive Tenant B's organizations or audit logs.
   - Verifies RBAC enforcement: `read_only` users cannot create/update/archive organizations or view audit logs; `org_admin` and `auditor` can view audit logs.
   - Verifies `audit_logs` immutability trigger rejects `UPDATE` and `DELETE` at the database layer.

3. **MCP Protocol & Authorization Tests**:
   - `initialize` handshake and capability negotiation.
   - `tools/list` discovery and JSON input schema presence.
   - `tools/call` end-to-end organization lifecycle (`organization_create`, `organization_list`, `organization_get`, `organization_update`, `organization_settings_update`, `organization_archive`).
   - Scoped MCP token enforcement: tokens lacking `organization:create` or restricted to specific `allowed_organization_ids` are denied with `-32003` Forbidden.
   - Revoked or expired MCP tokens are rejected with `-32001` Unauthorized.
   - Audit log records `source_interface = 'mcp_http'` and `mcp_client_name`.
