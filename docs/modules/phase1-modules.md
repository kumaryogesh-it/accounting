# Phase 1 Modules Documentation

## `tenants`
- **Purpose**: Manages tenant workspaces and tenant-level user memberships, including automatic assignment of every active and newly registered user to the shared `demo-sandbox` workspace (`Global Commerce Demo Company`, code `DEMO-CO`).
- **Tables**: `tenants`, `tenant_users`.
- **Services**: `TenantService::get_current`, `update_current`, `list_members`, `add_member`; `DemoCompanyService::ensure_seeded`, `assign_all_users`, `assign_user_to_demo_tenant_tx`.
- **Permissions**: `tenant:read`, `tenant:update`, `tenant:manage_users`.
- **MCP Tools**: `tenant_get`, `tenant_update`.

## `organizations`
- **Purpose**: Manages unlimited legal entities / companies within a tenant, their functional currencies, accounting/localization settings, and automatic full-feature provisioning across every company.
- **Tables**: `organizations`, `organization_settings`, `organization_currencies`, `currencies`, `user_organization_roles`.
- **Services**: `OrganizationService::list`, `get`, `create` (with unlimited entity creation, automatic starter Chart of Accounts default aligned to `accounting_framework` unless `coa_template = "none"`, automatic 12 monthly fiscal periods for the current year, reporting currency setup, and automatic country tax bootstrapping), `update` (supports updating profile metadata and switching `functional_currency` with automatic `reporting_currency` / `organization_currencies` sync and audit logging), `archive`, `get_settings`, `update_settings`, `list_currencies`.
- **Frontend**: [useActiveOrg.tsx](file:///Users/tekhne/web/accounting/frontend/src/hooks/useActiveOrg.tsx) and `api.listAllOrganizations` ([api.ts](file:///Users/tekhne/web/accounting/frontend/src/services/api.ts)) paginate through all active companies (>100+) for the company switcher, `⌘K` Quick Jump palette ([AppShell.tsx](file:///Users/tekhne/web/accounting/frontend/src/layouts/AppShell.tsx)), MCP organization allowlists ([McpPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/McpPage.tsx)), and paginated `/organizations` directory ([OrganizationsPage.tsx](file:///Users/tekhne/web/accounting/frontend/src/pages/OrganizationsPage.tsx)).
- **Permissions**: `organization:list`, `organization:read`, `organization:create`, `organization:update`, `organization:archive`.
- **MCP Tools**: `organization_list`, `organization_get`, `organization_create`, `organization_update`, `organization_archive`, `organization_settings_get`, `organization_settings_update`, `currency_list`.

## `rbac`
- **Purpose**: Evaluates role-based and organization-scoped permissions across REST and MCP interfaces.
- **Tables**: `roles`, `permissions`, `role_permissions`, `user_organization_roles`.
- **Services**: `RbacService::list_roles`, `list_permissions`, `get_effective_permissions`, `require_permission`.

## `audit`
- **Purpose**: Records and queries immutable audit trails for compliance and traceability.
- **Tables**: `audit_logs`.
- **Services**: `AuditService::record`, `list`.
- **Permissions**: `audit:read`.
- **MCP Tools**: `audit_log_list`.
