-- 0019_create_fixed_assets_and_budgets.sql
-- Milestone 4: Fixed Asset Register & Depreciation, Multi-Year Budgets, and Cash Forecast support.

CREATE TABLE fixed_assets (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    asset_code VARCHAR(64) NOT NULL,
    name VARCHAR(255) NOT NULL,
    category VARCHAR(64) NOT NULL DEFAULT 'Equipment',
    purchase_date DATE NOT NULL,
    in_service_date DATE NOT NULL,
    purchase_cost NUMERIC(20, 4) NOT NULL CHECK (purchase_cost > 0),
    salvage_value NUMERIC(20, 4) NOT NULL DEFAULT 0 CHECK (salvage_value >= 0 AND salvage_value <= purchase_cost),
    useful_life_months INTEGER NOT NULL CHECK (useful_life_months > 0),
    depreciation_method VARCHAR(24) NOT NULL DEFAULT 'straight_line' CHECK (
        depreciation_method IN ('straight_line', 'declining_balance')
    ),
    accumulated_depreciation NUMERIC(20, 4) NOT NULL DEFAULT 0,
    net_book_value NUMERIC(20, 4) NOT NULL,
    asset_account_id UUID NOT NULL REFERENCES chart_of_accounts(id),
    depreciation_expense_account_id UUID NOT NULL REFERENCES chart_of_accounts(id),
    accumulated_depreciation_account_id UUID NOT NULL REFERENCES chart_of_accounts(id),
    status VARCHAR(24) NOT NULL DEFAULT 'active' CHECK (
        status IN ('active', 'fully_depreciated', 'disposed')
    ),
    disposal_date DATE,
    disposal_proceeds NUMERIC(20, 4),
    disposal_journal_entry_id UUID REFERENCES journal_entries(id),
    last_depreciation_date DATE,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_fixed_asset_org_code UNIQUE (organization_id, asset_code)
);

CREATE TABLE asset_depreciation_entries (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    asset_id UUID NOT NULL REFERENCES fixed_assets(id) ON DELETE CASCADE,
    depreciation_date DATE NOT NULL,
    amount NUMERIC(20, 4) NOT NULL CHECK (amount > 0),
    accumulated_after NUMERIC(20, 4) NOT NULL,
    book_value_after NUMERIC(20, 4) NOT NULL,
    journal_entry_id UUID NOT NULL REFERENCES journal_entries(id),
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_asset_dep_date UNIQUE (asset_id, depreciation_date)
);

CREATE TABLE budgets (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    name VARCHAR(160) NOT NULL,
    fiscal_year INTEGER NOT NULL,
    currency_code CHAR(3) NOT NULL REFERENCES currencies(code),
    status VARCHAR(24) NOT NULL DEFAULT 'active' CHECK (status IN ('draft', 'active', 'archived')),
    notes TEXT NOT NULL DEFAULT '',
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_budget_org_name_year UNIQUE (organization_id, name, fiscal_year)
);

CREATE TABLE budget_lines (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    budget_id UUID NOT NULL REFERENCES budgets(id) ON DELETE CASCADE,
    account_id UUID NOT NULL REFERENCES chart_of_accounts(id),
    month_index INTEGER NOT NULL CHECK (month_index BETWEEN 1 AND 12),
    budget_amount NUMERIC(20, 4) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_budget_line_acct_month UNIQUE (budget_id, account_id, month_index)
);

CREATE INDEX idx_fixed_assets_org ON fixed_assets (tenant_id, organization_id, status);
CREATE INDEX idx_budgets_org_year ON budgets (tenant_id, organization_id, fiscal_year);

CREATE TRIGGER set_fixed_assets_updated_at
    BEFORE UPDATE ON fixed_assets
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

CREATE TRIGGER set_budgets_updated_at
    BEFORE UPDATE ON budgets
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

INSERT INTO permissions (code, module, description) VALUES
    ('asset:read', 'fixed_assets', 'View fixed asset register and depreciation schedules'),
    ('asset:manage', 'fixed_assets', 'Register assets, run monthly depreciation, and dispose assets'),
    ('budget:read', 'budgets', 'View budgets and Budget vs Actual variance reports'),
    ('budget:manage', 'budgets', 'Create and edit organizational account budgets')
ON CONFLICT (code) DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('super_admin', 'org_admin', 'finance_manager', 'accountant')
  AND p.code IN ('asset:read', 'asset:manage', 'budget:read', 'budget:manage')
ON CONFLICT DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('auditor', 'read_only')
  AND p.code IN ('asset:read', 'budget:read')
ON CONFLICT DO NOTHING;
