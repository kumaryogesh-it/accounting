-- 0008_multi_currency_and_localization.sql
-- Phase 5 Foundation: Multi-Currency Exchange Rates, FX Revaluation, Regional Formatting, & Permissions.

INSERT INTO currencies (code, name, symbol, decimal_places) VALUES
    ('SAR', 'Saudi Riyal', 'ر.س', 2),
    ('CNY', 'Chinese Yuan', '¥', 2),
    ('HKD', 'Hong Kong Dollar', 'HK$', 2),
    ('SEK', 'Swedish Krona', 'kr', 2),
    ('NZD', 'New Zealand Dollar', 'NZ$', 2),
    ('BRL', 'Brazilian Real', 'R$', 2),
    ('MXN', 'Mexican Peso', 'MX$', 2),
    ('ZAR', 'South African Rand', 'R', 2)
ON CONFLICT (code) DO NOTHING;

-- Regional formatting and reporting currency extensions on organization_settings
ALTER TABLE organization_settings
    ADD COLUMN IF NOT EXISTS reporting_currency CHAR(3) REFERENCES currencies(code),
    ADD COLUMN IF NOT EXISTS decimal_separator VARCHAR(4) NOT NULL DEFAULT '.',
    ADD COLUMN IF NOT EXISTS thousands_separator VARCHAR(4) NOT NULL DEFAULT ',',
    ADD COLUMN IF NOT EXISTS currency_symbol_position VARCHAR(8) NOT NULL DEFAULT 'before' CHECK (currency_symbol_position IN ('before', 'after')),
    ADD COLUMN IF NOT EXISTS first_day_of_week SMALLINT NOT NULL DEFAULT 1 CHECK (first_day_of_week BETWEEN 0 AND 6);

-- Preserve exchange rate date and source on journal entries
ALTER TABLE journal_entries
    ADD COLUMN IF NOT EXISTS exchange_rate_date DATE,
    ADD COLUMN IF NOT EXISTS exchange_rate_source VARCHAR(64) NOT NULL DEFAULT 'manual';

-- Organization permitted transaction / reporting currencies
CREATE TABLE organization_currencies (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    currency_code CHAR(3) NOT NULL REFERENCES currencies(code),
    is_reporting BOOLEAN NOT NULL DEFAULT FALSE,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_org_currency UNIQUE (organization_id, currency_code)
);

CREATE INDEX idx_org_currencies_org ON organization_currencies (organization_id, is_active);

-- Historical & daily/monthly exchange rates (append-only / versioned by effective_date)
CREATE TABLE exchange_rates (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID REFERENCES organizations(id) ON DELETE CASCADE,
    from_currency CHAR(3) NOT NULL REFERENCES currencies(code),
    to_currency CHAR(3) NOT NULL REFERENCES currencies(code),
    rate NUMERIC(28, 10) NOT NULL CHECK (rate > 0),
    effective_date DATE NOT NULL,
    rate_type VARCHAR(24) NOT NULL DEFAULT 'spot' CHECK (rate_type IN ('spot', 'daily', 'monthly', 'manual', 'closing')),
    source VARCHAR(64) NOT NULL DEFAULT 'manual',
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (from_currency <> to_currency)
);

CREATE INDEX idx_exchange_rates_lookup ON exchange_rates (
    tenant_id, from_currency, to_currency, effective_date DESC, created_at DESC
);
CREATE INDEX idx_exchange_rates_org_lookup ON exchange_rates (
    organization_id, from_currency, to_currency, effective_date DESC, created_at DESC
);

-- Foreign currency revaluation audit & link to generated FX gain/loss journal
CREATE TABLE currency_revaluations (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    revaluation_date DATE NOT NULL,
    foreign_currency CHAR(3) NOT NULL REFERENCES currencies(code),
    functional_currency CHAR(3) NOT NULL REFERENCES currencies(code),
    closing_rate NUMERIC(28, 10) NOT NULL CHECK (closing_rate > 0),
    unrealized_gain_loss NUMERIC(19, 4) NOT NULL,
    journal_entry_id UUID REFERENCES journal_entries(id) ON DELETE RESTRICT,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_currency_revaluations_org ON currency_revaluations (organization_id, revaluation_date DESC);

-- Phase 5 RBAC permissions for currency management
INSERT INTO permissions (code, module, description) VALUES
    ('currency:read', 'currencies', 'View currencies and historical exchange rates'),
    ('currency:manage', 'currencies', 'Manage exchange rates, organization currencies, and FX revaluations')
ON CONFLICT (code) DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('super_admin', 'org_admin', 'finance_manager')
  AND p.module = 'currencies'
ON CONFLICT DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT '00000000-0000-0000-0000-000000000004', p.id
FROM permissions p
WHERE p.module = 'currencies'
ON CONFLICT DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('ap_officer', 'ar_officer', 'auditor', 'read_only')
  AND p.code = 'currency:read'
ON CONFLICT DO NOTHING;
