-- 0014_create_taxation.sql
-- Configurable, Versioned Country GST / VAT / Sales Tax Compliance,
-- Effective-Dated Tax Rates, Invoice/Bill Tax Code Links, Tax Returns, and RBAC Permissions.

CREATE TABLE taxes (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    code VARCHAR(64) NOT NULL,
    name VARCHAR(255) NOT NULL,
    tax_type VARCHAR(32) NOT NULL CHECK (
        tax_type IN ('gst', 'vat', 'sales_tax', 'withholding', 'zero_rated', 'exempt')
    ),
    country_code CHAR(2) NOT NULL,
    applies_to VARCHAR(16) NOT NULL DEFAULT 'both' CHECK (applies_to IN ('sales', 'purchases', 'both')),
    is_reverse_charge BOOLEAN NOT NULL DEFAULT FALSE,
    is_compound BOOLEAN NOT NULL DEFAULT FALSE,
    hsn_sac_category VARCHAR(64) NOT NULL DEFAULT '',
    description TEXT NOT NULL DEFAULT '',
    output_account_id UUID REFERENCES chart_of_accounts(id) ON DELETE RESTRICT,
    input_account_id UUID REFERENCES chart_of_accounts(id) ON DELETE RESTRICT,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_tax_org_code UNIQUE (organization_id, code)
);

CREATE INDEX idx_taxes_tenant_org ON taxes (tenant_id, organization_id, is_active);

CREATE TRIGGER set_taxes_updated_at
    BEFORE UPDATE ON taxes
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

CREATE TABLE tax_rates (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    tax_id UUID NOT NULL REFERENCES taxes(id) ON DELETE CASCADE,
    rate NUMERIC(9, 4) NOT NULL CHECK (rate >= 0 AND rate <= 100),
    components JSONB NOT NULL DEFAULT '[]'::jsonb,
    effective_from DATE NOT NULL,
    effective_to DATE CHECK (effective_to IS NULL OR effective_to >= effective_from),
    notes TEXT NOT NULL DEFAULT '',
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_tax_rate_effective UNIQUE (tax_id, effective_from)
);

CREATE INDEX idx_tax_rates_lookup ON tax_rates (tax_id, effective_from DESC);

ALTER TABLE invoice_lines
    ADD COLUMN IF NOT EXISTS tax_code_id UUID REFERENCES taxes(id) ON DELETE RESTRICT;

ALTER TABLE bill_lines
    ADD COLUMN IF NOT EXISTS tax_code_id UUID REFERENCES taxes(id) ON DELETE RESTRICT;

CREATE TABLE tax_returns (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    return_number VARCHAR(64) NOT NULL,
    country_code CHAR(2) NOT NULL,
    regime VARCHAR(32) NOT NULL,
    form_name VARCHAR(64) NOT NULL,
    period_start DATE NOT NULL,
    period_end DATE NOT NULL CHECK (period_end >= period_start),
    currency_code CHAR(3) NOT NULL REFERENCES currencies(code),
    status VARCHAR(24) NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'filed', 'paid', 'cancelled')),
    taxable_sales_total NUMERIC(19, 4) NOT NULL DEFAULT 0,
    output_tax_total NUMERIC(19, 4) NOT NULL DEFAULT 0,
    taxable_purchases_total NUMERIC(19, 4) NOT NULL DEFAULT 0,
    input_tax_total NUMERIC(19, 4) NOT NULL DEFAULT 0,
    reverse_charge_tax_total NUMERIC(19, 4) NOT NULL DEFAULT 0,
    net_tax_payable NUMERIC(19, 4) NOT NULL DEFAULT 0,
    return_boxes JSONB NOT NULL DEFAULT '[]'::jsonb,
    tax_account_id UUID REFERENCES chart_of_accounts(id) ON DELETE RESTRICT,
    cash_account_id UUID REFERENCES chart_of_accounts(id) ON DELETE RESTRICT,
    settlement_journal_entry_id UUID REFERENCES journal_entries(id) ON DELETE SET NULL,
    notes TEXT NOT NULL DEFAULT '',
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    filed_by UUID REFERENCES users(id) ON DELETE SET NULL,
    filed_at TIMESTAMPTZ,
    paid_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_tax_return_org_num UNIQUE (organization_id, return_number)
);

CREATE INDEX idx_tax_returns_org ON tax_returns (tenant_id, organization_id, period_end DESC);

CREATE TRIGGER set_tax_returns_updated_at
    BEFORE UPDATE ON tax_returns
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

-- RBAC Permissions for GST / VAT & Country Tax Compliance
INSERT INTO permissions (code, module, description) VALUES
    ('tax:read', 'taxation', 'View country tax regimes, tax codes, versioned rates, and GST/VAT returns'),
    ('tax:manage', 'taxation', 'Create and version tax codes, bootstrap country templates, and generate draft returns'),
    ('tax:file', 'taxation', 'File GST/VAT returns and post double-entry tax settlement journals')
ON CONFLICT (code) DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('super_admin', 'org_admin', 'finance_manager')
  AND p.module = 'taxation'
ON CONFLICT DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT '00000000-0000-0000-0000-000000000004', p.id
FROM permissions p
WHERE p.code IN ('tax:read', 'tax:manage')
ON CONFLICT DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('ap_officer', 'ar_officer', 'auditor', 'read_only')
  AND p.code = 'tax:read'
ON CONFLICT DO NOTHING;
