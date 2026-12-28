-- 0022_create_tags_locks_imports.sql
-- Milestone A: Reporting Tags (Cost Centers/Departments), Module Transaction Locks,
-- Recurring Journals, and CSV Bulk Onboarding Importer.

CREATE TABLE reporting_tags (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    name VARCHAR(120) NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    is_mandatory BOOLEAN NOT NULL DEFAULT FALSE,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_reporting_tag_org_name UNIQUE (organization_id, name)
);

CREATE TABLE reporting_tag_values (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    tag_id UUID NOT NULL REFERENCES reporting_tags(id) ON DELETE CASCADE,
    code VARCHAR(64) NOT NULL,
    label VARCHAR(160) NOT NULL,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_reporting_tag_value_code UNIQUE (tag_id, code)
);

CREATE TABLE journal_line_tags (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    journal_line_id UUID NOT NULL REFERENCES journal_lines(id) ON DELETE CASCADE,
    tag_value_id UUID NOT NULL REFERENCES reporting_tag_values(id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_journal_line_tag UNIQUE (journal_line_id, tag_value_id)
);

CREATE INDEX idx_journal_line_tags_val ON journal_line_tags (tag_value_id, journal_line_id);
CREATE INDEX idx_reporting_tags_org ON reporting_tags (tenant_id, organization_id, is_active);

CREATE TRIGGER set_reporting_tags_updated_at
    BEFORE UPDATE ON reporting_tags
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

CREATE TRIGGER set_reporting_tag_values_updated_at
    BEFORE UPDATE ON reporting_tag_values
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

-- Module-level Transaction Locking (Zoho Accountant > Transaction Locking)
CREATE TABLE module_locks (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    module_name VARCHAR(32) NOT NULL CHECK (module_name IN ('sales', 'purchases', 'banking', 'accountant')),
    lock_before_date DATE NOT NULL,
    reason TEXT NOT NULL DEFAULT '',
    is_locked BOOLEAN NOT NULL DEFAULT TRUE,
    locked_by UUID REFERENCES users(id) ON DELETE SET NULL,
    locked_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_module_lock_org_module UNIQUE (organization_id, module_name)
);

CREATE TRIGGER set_module_locks_updated_at
    BEFORE UPDATE ON module_locks
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

-- Recurring Journals
CREATE TABLE recurring_journals (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    name VARCHAR(160) NOT NULL,
    frequency VARCHAR(24) NOT NULL CHECK (frequency IN ('weekly', 'biweekly', 'monthly', 'quarterly', 'yearly')),
    start_date DATE NOT NULL,
    next_run_date DATE NOT NULL,
    end_date DATE,
    auto_post BOOLEAN NOT NULL DEFAULT FALSE,
    currency_code CHAR(3) REFERENCES currencies(code),
    reference_prefix VARCHAR(64) NOT NULL DEFAULT 'RJE',
    description TEXT NOT NULL DEFAULT '',
    lines_json JSONB NOT NULL,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    runs_count INTEGER NOT NULL DEFAULT 0,
    last_run_at TIMESTAMPTZ,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_recurring_journals_due ON recurring_journals (tenant_id, organization_id, is_active, next_run_date);

CREATE TRIGGER set_recurring_journals_updated_at
    BEFORE UPDATE ON recurring_journals
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

-- Bulk CSV Onboarding Import Jobs
CREATE TABLE import_jobs (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    entity_type VARCHAR(32) NOT NULL CHECK (
        entity_type IN ('customers', 'suppliers', 'inventory_items', 'accounts', 'opening_balances')
    ),
    total_rows INTEGER NOT NULL DEFAULT 0,
    imported_rows INTEGER NOT NULL DEFAULT 0,
    skipped_rows INTEGER NOT NULL DEFAULT 0,
    status VARCHAR(24) NOT NULL DEFAULT 'completed',
    errors_json JSONB NOT NULL DEFAULT '[]'::jsonb,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

INSERT INTO permissions (code, module, description) VALUES
    ('tag:read', 'accounting', 'View reporting tags and cost center values'),
    ('tag:manage', 'accounting', 'Create and assign reporting tags and cost center values'),
    ('module_lock:manage', 'accounting', 'Lock or unlock Sales, Purchases, Banking, and Accountant modules'),
    ('import:manage', 'system', 'Preview and execute bulk CSV imports for entities and opening balances')
ON CONFLICT (code) DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('super_admin', 'org_admin', 'finance_manager', 'accountant')
  AND p.code IN ('tag:read', 'tag:manage', 'module_lock:manage', 'import:manage')
ON CONFLICT DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('auditor', 'read_only')
  AND p.code IN ('tag:read')
ON CONFLICT DO NOTHING;
