-- 0015_create_audit_workbench.sql
-- Accountant Audit Assistant: Workpapers, Finding Reviews, Sign-Offs & RBAC Permissions.

CREATE TABLE audit_workpapers (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    finding_key VARCHAR(160) NOT NULL,
    category VARCHAR(64) NOT NULL,
    severity VARCHAR(16) NOT NULL CHECK (severity IN ('critical', 'high', 'medium', 'low', 'info')),
    status VARCHAR(24) NOT NULL DEFAULT 'open' CHECK (
        status IN ('open', 'in_review', 'cleared', 'flagged', 'resolved')
    ),
    title VARCHAR(255) NOT NULL,
    resource_type VARCHAR(64),
    resource_id UUID,
    auditor_notes TEXT NOT NULL DEFAULT '',
    reviewed_by UUID REFERENCES users(id) ON DELETE SET NULL,
    reviewed_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_audit_workpaper_org_key UNIQUE (organization_id, finding_key)
);

CREATE INDEX idx_audit_workpapers_org ON audit_workpapers (tenant_id, organization_id, status);

CREATE TRIGGER set_audit_workpapers_updated_at
    BEFORE UPDATE ON audit_workpapers
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

INSERT INTO permissions (code, module, description) VALUES
    ('audit:review', 'audit', 'Review audit anomalies, create auditor workpapers, and sign off findings')
ON CONFLICT (code) DO NOTHING;

-- Ensure accountants also hold audit:read alongside auditors and managers
INSERT INTO role_permissions (role_id, permission_id)
SELECT '00000000-0000-0000-0000-000000000004', id
FROM permissions
WHERE code IN ('audit:read', 'audit:review')
ON CONFLICT DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('super_admin', 'org_admin', 'finance_manager', 'auditor')
  AND p.code = 'audit:review'
ON CONFLICT DO NOTHING;
