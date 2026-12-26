-- 0018_create_bank_rules_and_recurring.sql
-- Milestone 3: Automated Bank Categorization Rules & Recurring Invoice/Bill Templates

CREATE TABLE bank_rules (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    name VARCHAR(160) NOT NULL,
    priority INTEGER NOT NULL DEFAULT 100,
    direction VARCHAR(16) NOT NULL DEFAULT 'any' CHECK (direction IN ('any', 'inflow', 'outflow')),
    match_field VARCHAR(24) NOT NULL DEFAULT 'description' CHECK (match_field IN ('description', 'reference', 'any')),
    match_operator VARCHAR(24) NOT NULL DEFAULT 'contains' CHECK (match_operator IN ('contains', 'equals', 'starts_with')),
    match_value TEXT NOT NULL,
    min_amount NUMERIC(20, 4),
    max_amount NUMERIC(20, 4),
    target_account_id UUID NOT NULL REFERENCES chart_of_accounts(id),
    tax_code_id UUID REFERENCES taxes(id) ON DELETE SET NULL,
    auto_create_journal BOOLEAN NOT NULL DEFAULT TRUE,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    applied_count INTEGER NOT NULL DEFAULT 0,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE recurring_templates (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    name VARCHAR(160) NOT NULL,
    template_type VARCHAR(16) NOT NULL CHECK (template_type IN ('invoice', 'bill')),
    customer_id UUID REFERENCES customers(id) ON DELETE CASCADE,
    supplier_id UUID REFERENCES suppliers(id) ON DELETE CASCADE,
    frequency VARCHAR(24) NOT NULL CHECK (frequency IN ('weekly', 'biweekly', 'monthly', 'quarterly', 'yearly')),
    start_date DATE NOT NULL,
    next_run_date DATE NOT NULL,
    end_date DATE,
    auto_approve BOOLEAN NOT NULL DEFAULT FALSE,
    currency_code CHAR(3) REFERENCES currencies(code),
    notes TEXT NOT NULL DEFAULT '',
    lines_json JSONB NOT NULL,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    runs_count INTEGER NOT NULL DEFAULT 0,
    last_run_at TIMESTAMPTZ,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT chk_recurring_party CHECK (
        (template_type = 'invoice' AND customer_id IS NOT NULL AND supplier_id IS NULL) OR
        (template_type = 'bill' AND supplier_id IS NOT NULL AND customer_id IS NULL)
    )
);

CREATE INDEX idx_bank_rules_org_priority ON bank_rules (tenant_id, organization_id, is_active, priority);
CREATE INDEX idx_recurring_org_due ON recurring_templates (tenant_id, organization_id, is_active, next_run_date);

CREATE TRIGGER set_bank_rules_updated_at
    BEFORE UPDATE ON bank_rules
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

CREATE TRIGGER set_recurring_templates_updated_at
    BEFORE UPDATE ON recurring_templates
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

INSERT INTO permissions (code, module, description) VALUES
    ('bank_rule:read', 'banking', 'View automated bank categorization rules'),
    ('bank_rule:manage', 'banking', 'Create, update, delete, and run automated bank rules'),
    ('recurring:read', 'recurring', 'View recurring invoice and bill templates'),
    ('recurring:manage', 'recurring', 'Create, toggle, delete, and trigger recurring transaction templates')
ON CONFLICT (code) DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('super_admin', 'org_admin', 'finance_manager', 'accountant')
  AND p.code IN ('bank_rule:read', 'bank_rule:manage', 'recurring:read', 'recurring:manage')
ON CONFLICT DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('ar_officer', 'ap_officer')
  AND p.code IN ('recurring:read', 'recurring:manage')
ON CONFLICT DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('auditor', 'read_only')
  AND p.code IN ('bank_rule:read', 'recurring:read')
ON CONFLICT DO NOTHING;
