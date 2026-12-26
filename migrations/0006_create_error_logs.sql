-- 0006_create_error_logs.sql
-- Persistent centralized error logging across backend HTTP, MCP, DB, worker, proxy, and frontend.

CREATE TABLE error_logs (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID REFERENCES tenants(id) ON DELETE SET NULL,
    organization_id UUID REFERENCES organizations(id) ON DELETE SET NULL,
    user_id UUID REFERENCES users(id) ON DELETE SET NULL,
    severity VARCHAR(16) NOT NULL DEFAULT 'error' CHECK (severity IN ('warn', 'error', 'critical')),
    source VARCHAR(32) NOT NULL CHECK (source IN ('backend_http', 'backend_mcp', 'backend_db', 'backend_internal', 'frontend', 'proxy', 'worker')),
    error_code VARCHAR(64) NOT NULL,
    http_status SMALLINT,
    method VARCHAR(16),
    path TEXT,
    request_id VARCHAR(128),
    message TEXT NOT NULL,
    details JSONB NOT NULL DEFAULT '{}'::jsonb,
    user_agent TEXT,
    ip_address VARCHAR(64),
    resolved BOOLEAN NOT NULL DEFAULT FALSE,
    resolved_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_error_logs_created_at ON error_logs (created_at DESC);
CREATE INDEX idx_error_logs_tenant_created ON error_logs (tenant_id, created_at DESC);
CREATE INDEX idx_error_logs_severity_resolved ON error_logs (severity, resolved, created_at DESC);
CREATE INDEX idx_error_logs_request_id ON error_logs (request_id);

-- Add RBAC permissions for viewing and resolving error logs
INSERT INTO permissions (code, module, description) VALUES
    ('error_log:read', 'error_logs', 'View persistent system and application error logs'),
    ('error_log:manage', 'error_logs', 'Mark error logs as resolved')
ON CONFLICT (code) DO NOTHING;

-- Grant error_log:read & error_log:manage to super_admin, org_admin, finance_manager
INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('super_admin', 'org_admin', 'finance_manager')
  AND p.code IN ('error_log:read', 'error_log:manage')
ON CONFLICT DO NOTHING;

-- Grant error_log:read to auditor
INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug = 'auditor'
  AND p.code = 'error_log:read'
ON CONFLICT DO NOTHING;
