-- 0004_create_organizations.sql
-- ISO 4217 currencies, organizations (legal entities/companies), settings, and per-org role overrides.

CREATE TABLE currencies (
    code CHAR(3) PRIMARY KEY,
    name VARCHAR(128) NOT NULL,
    symbol VARCHAR(16) NOT NULL,
    decimal_places SMALLINT NOT NULL DEFAULT 2 CHECK (decimal_places BETWEEN 0 AND 6),
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

INSERT INTO currencies (code, name, symbol, decimal_places) VALUES
    ('USD', 'US Dollar', '$', 2),
    ('EUR', 'Euro', '€', 2),
    ('GBP', 'British Pound', '£', 2),
    ('INR', 'Indian Rupee', '₹', 2),
    ('AED', 'UAE Dirham', 'د.إ', 2),
    ('JPY', 'Japanese Yen', '¥', 0),
    ('CAD', 'Canadian Dollar', 'CA$', 2),
    ('AUD', 'Australian Dollar', 'A$', 2),
    ('CHF', 'Swiss Franc', 'CHF', 2),
    ('SGD', 'Singapore Dollar', 'S$', 2);

CREATE TABLE organizations (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    name VARCHAR(255) NOT NULL,
    code VARCHAR(64) NOT NULL,
    legal_name VARCHAR(255) NOT NULL,
    tax_id VARCHAR(128),
    country_code CHAR(2) NOT NULL DEFAULT 'US',
    functional_currency CHAR(3) NOT NULL REFERENCES currencies(code),
    status VARCHAR(32) NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'archived')),
    archived_at TIMESTAMPTZ,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_organizations_tenant_code UNIQUE (tenant_id, code)
);

CREATE INDEX idx_organizations_tenant_id ON organizations (tenant_id);
CREATE INDEX idx_organizations_tenant_status ON organizations (tenant_id, status);

CREATE TRIGGER set_organizations_updated_at
    BEFORE UPDATE ON organizations
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

CREATE TABLE organization_settings (
    organization_id UUID PRIMARY KEY REFERENCES organizations(id) ON DELETE CASCADE,
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    default_language VARCHAR(16) NOT NULL DEFAULT 'en',
    timezone VARCHAR(64) NOT NULL DEFAULT 'UTC',
    date_format VARCHAR(32) NOT NULL DEFAULT 'YYYY-MM-DD',
    number_format VARCHAR(32) NOT NULL DEFAULT '1,234.56',
    fiscal_year_start_month SMALLINT NOT NULL DEFAULT 1 CHECK (fiscal_year_start_month BETWEEN 1 AND 12),
    accounting_basis VARCHAR(16) NOT NULL DEFAULT 'accrual' CHECK (accounting_basis IN ('accrual', 'cash')),
    accounting_framework VARCHAR(32) NOT NULL DEFAULT 'ifrs' CHECK (accounting_framework IN ('ifrs', 'ifrs_sme', 'us_gaap', 'local')),
    require_journal_approval BOOLEAN NOT NULL DEFAULT TRUE,
    extra_settings JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_org_settings_tenant_id ON organization_settings (tenant_id);

CREATE TRIGGER set_organization_settings_updated_at
    BEFORE UPDATE ON organization_settings
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

CREATE TABLE user_organization_roles (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role_id UUID NOT NULL REFERENCES roles(id) ON DELETE RESTRICT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_user_org_role UNIQUE (organization_id, user_id)
);

CREATE INDEX idx_user_org_roles_tenant_user ON user_organization_roles (tenant_id, user_id);

CREATE TRIGGER set_user_organization_roles_updated_at
    BEFORE UPDATE ON user_organization_roles
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();
