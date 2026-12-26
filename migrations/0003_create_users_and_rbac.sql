-- 0003_create_users_and_rbac.sql
-- Users, roles, permissions, tenant memberships, refresh tokens, and scoped MCP tokens.

CREATE TABLE users (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    email VARCHAR(320) NOT NULL UNIQUE,
    password_hash TEXT NOT NULL,
    full_name VARCHAR(255) NOT NULL,
    preferred_language VARCHAR(16) NOT NULL DEFAULT 'en',
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    is_super_admin BOOLEAN NOT NULL DEFAULT FALSE,
    last_login_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_users_email ON users (email);

CREATE TRIGGER set_users_updated_at
    BEFORE UPDATE ON users
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

CREATE TABLE roles (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID REFERENCES tenants(id) ON DELETE CASCADE,
    name VARCHAR(100) NOT NULL,
    slug VARCHAR(100) NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    is_system BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE UNIQUE INDEX uq_roles_system_slug ON roles (slug) WHERE tenant_id IS NULL;
CREATE UNIQUE INDEX uq_roles_tenant_slug ON roles (tenant_id, slug) WHERE tenant_id IS NOT NULL;

CREATE TRIGGER set_roles_updated_at
    BEFORE UPDATE ON roles
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

CREATE TABLE permissions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    code VARCHAR(128) NOT NULL UNIQUE,
    module VARCHAR(64) NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE role_permissions (
    role_id UUID NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
    permission_id UUID NOT NULL REFERENCES permissions(id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (role_id, permission_id)
);

CREATE TABLE tenant_users (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role_id UUID NOT NULL REFERENCES roles(id) ON DELETE RESTRICT,
    status VARCHAR(32) NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'invited', 'suspended')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_tenant_users_tenant_user UNIQUE (tenant_id, user_id)
);

CREATE INDEX idx_tenant_users_user_id ON tenant_users (user_id);
CREATE INDEX idx_tenant_users_tenant_id ON tenant_users (tenant_id);

CREATE TRIGGER set_tenant_users_updated_at
    BEFORE UPDATE ON tenant_users
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

CREATE TABLE refresh_tokens (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash VARCHAR(128) NOT NULL UNIQUE,
    expires_at TIMESTAMPTZ NOT NULL,
    revoked_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_refresh_tokens_user_id ON refresh_tokens (user_id);

-- Scoped API / MCP client tokens (supporting service accounts & personal AI agents)
CREATE TABLE mcp_tokens (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name VARCHAR(255) NOT NULL,
    token_prefix VARCHAR(16) NOT NULL,
    token_hash VARCHAR(128) NOT NULL UNIQUE,
    scopes TEXT[] NOT NULL DEFAULT '{}',
    allowed_organization_ids UUID[],
    is_service_account BOOLEAN NOT NULL DEFAULT FALSE,
    expires_at TIMESTAMPTZ,
    revoked_at TIMESTAMPTZ,
    last_used_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_mcp_tokens_tenant_id ON mcp_tokens (tenant_id);
CREATE INDEX idx_mcp_tokens_user_id ON mcp_tokens (user_id);

-- Seed system permissions
INSERT INTO permissions (code, module, description) VALUES
    ('tenant:read', 'tenants', 'Read tenant details and membership'),
    ('tenant:update', 'tenants', 'Update tenant configuration'),
    ('tenant:manage_users', 'tenants', 'Invite, assign roles, and manage tenant users'),
    ('organization:list', 'organizations', 'List organizations in tenant'),
    ('organization:read', 'organizations', 'View organization details and settings'),
    ('organization:create', 'organizations', 'Create new organizations'),
    ('organization:update', 'organizations', 'Update organization details and settings'),
    ('organization:archive', 'organizations', 'Archive organizations'),
    ('role:read', 'rbac', 'View roles and permissions'),
    ('role:manage', 'rbac', 'Create and modify custom roles'),
    ('mcp_token:read', 'mcp', 'List MCP access tokens'),
    ('mcp_token:manage', 'mcp', 'Create and revoke MCP access tokens'),
    ('audit:read', 'audit', 'View immutable audit logs');

-- Seed system roles
INSERT INTO roles (id, tenant_id, name, slug, description, is_system) VALUES
    ('00000000-0000-0000-0000-000000000001', NULL, 'Super Administrator', 'super_admin', 'Full platform and tenant administration', TRUE),
    ('00000000-0000-0000-0000-000000000002', NULL, 'Organization Administrator', 'org_admin', 'Full administration within a tenant and its organizations', TRUE),
    ('00000000-0000-0000-0000-000000000003', NULL, 'Finance Manager', 'finance_manager', 'Manages financial operations, approvals, and reporting', TRUE),
    ('00000000-0000-0000-0000-000000000004', NULL, 'Accountant', 'accountant', 'Manages accounts, journals, and reconciliations', TRUE),
    ('00000000-0000-0000-0000-000000000005', NULL, 'Accounts Payable Officer', 'ap_officer', 'Manages suppliers, bills, and vendor payments', TRUE),
    ('00000000-0000-0000-0000-000000000006', NULL, 'Accounts Receivable Officer', 'ar_officer', 'Manages customers, invoices, and receipts', TRUE),
    ('00000000-0000-0000-0000-000000000007', NULL, 'Auditor', 'auditor', 'Read-only access to accounting records and audit trails', TRUE),
    ('00000000-0000-0000-0000-000000000008', NULL, 'Read-Only User', 'read_only', 'Read-only access to permitted resources', TRUE);

-- Super Admin & Org Admin get all Phase 1 permissions
INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('super_admin', 'org_admin');

-- Finance Manager permissions
INSERT INTO role_permissions (role_id, permission_id)
SELECT '00000000-0000-0000-0000-000000000003', id
FROM permissions
WHERE code IN (
    'tenant:read', 'organization:list', 'organization:read', 'organization:create',
    'organization:update', 'role:read', 'mcp_token:read', 'mcp_token:manage', 'audit:read'
);

-- Accountant permissions
INSERT INTO role_permissions (role_id, permission_id)
SELECT '00000000-0000-0000-0000-000000000004', id
FROM permissions
WHERE code IN (
    'tenant:read', 'organization:list', 'organization:read', 'role:read', 'mcp_token:read'
);

-- AP Officer & AR Officer permissions
INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('ap_officer', 'ar_officer')
  AND p.code IN ('tenant:read', 'organization:list', 'organization:read');

-- Auditor permissions (includes audit:read)
INSERT INTO role_permissions (role_id, permission_id)
SELECT '00000000-0000-0000-0000-000000000007', id
FROM permissions
WHERE code IN ('tenant:read', 'organization:list', 'organization:read', 'role:read', 'audit:read');

-- Read-Only permissions
INSERT INTO role_permissions (role_id, permission_id)
SELECT '00000000-0000-0000-0000-000000000008', id
FROM permissions
WHERE code IN ('tenant:read', 'organization:list', 'organization:read');
