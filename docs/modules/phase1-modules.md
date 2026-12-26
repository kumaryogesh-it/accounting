# Phase 1 Modules Documentation

## `tenants`
- **Purpose**: Manages tenant workspaces and tenant-level user memberships.
- **Tables**: `tenants`, `tenant_users`.
- **Services**: `TenantService::get_current`, `update_current`, `list_members`, `add_member`.
- **Permissions**: `tenant:read`, `tenant:update`, `tenant:manage_users`.
- **MCP Tools**: `tenant_get`, `tenant_update`.

## `organizations`
- **Purpose**: Manages legal entities / companies within a tenant, their functional currencies, and accounting/localization settings.
- **Tables**: `organizations`, `organization_settings`, `currencies`, `user_organization_roles`.
- **Services**: `OrganizationService::list`, `get`, `create`, `update`, `archive`, `get_settings`, `update_settings`, `list_currencies`.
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
