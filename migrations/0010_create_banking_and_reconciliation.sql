-- 0010_create_banking_and_reconciliation.sql
-- Banking & Bank Reconciliation: bank accounts, imported statement transactions with
-- duplicate detection hashes, reconciliation sessions, match allocations, and RBAC permissions.

CREATE TABLE bank_accounts (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    account_name VARCHAR(255) NOT NULL,
    account_code VARCHAR(64) NOT NULL,
    bank_name VARCHAR(255) NOT NULL,
    account_number_last4 VARCHAR(16) NOT NULL DEFAULT '',
    currency_code CHAR(3) NOT NULL REFERENCES currencies(code),
    gl_account_id UUID NOT NULL REFERENCES chart_of_accounts(id) ON DELETE RESTRICT,
    opening_balance NUMERIC(19, 4) NOT NULL DEFAULT 0,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_bank_account_org_code UNIQUE (organization_id, account_code)
);

CREATE INDEX idx_bank_accounts_tenant_org ON bank_accounts (tenant_id, organization_id, is_active);

CREATE TRIGGER set_bank_accounts_updated_at
    BEFORE UPDATE ON bank_accounts
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

CREATE TABLE bank_reconciliations (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    bank_account_id UUID NOT NULL REFERENCES bank_accounts(id) ON DELETE RESTRICT,
    statement_start_date DATE NOT NULL,
    statement_end_date DATE NOT NULL CHECK (statement_end_date >= statement_start_date),
    opening_balance NUMERIC(19, 4) NOT NULL DEFAULT 0,
    statement_ending_balance NUMERIC(19, 4) NOT NULL,
    cleared_balance NUMERIC(19, 4) NOT NULL DEFAULT 0,
    difference NUMERIC(19, 4) NOT NULL DEFAULT 0,
    status VARCHAR(24) NOT NULL DEFAULT 'in_progress' CHECK (status IN ('in_progress', 'completed', 'cancelled')),
    notes TEXT NOT NULL DEFAULT '',
    started_by UUID REFERENCES users(id) ON DELETE SET NULL,
    completed_by UUID REFERENCES users(id) ON DELETE SET NULL,
    completed_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_bank_reconciliations_bank ON bank_reconciliations (bank_account_id, statement_end_date DESC);

CREATE TRIGGER set_bank_reconciliations_updated_at
    BEFORE UPDATE ON bank_reconciliations
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

CREATE TABLE bank_transactions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    bank_account_id UUID NOT NULL REFERENCES bank_accounts(id) ON DELETE CASCADE,
    transaction_date DATE NOT NULL,
    description TEXT NOT NULL,
    reference VARCHAR(128),
    amount NUMERIC(19, 4) NOT NULL CHECK (amount <> 0),
    currency_code CHAR(3) NOT NULL REFERENCES currencies(code),
    external_id VARCHAR(128),
    import_hash VARCHAR(64) NOT NULL,
    status VARCHAR(24) NOT NULL DEFAULT 'unmatched' CHECK (status IN ('unmatched', 'matched', 'reconciled')),
    matched_amount NUMERIC(19, 4) NOT NULL DEFAULT 0 CHECK (matched_amount >= 0),
    reconciliation_id UUID REFERENCES bank_reconciliations(id) ON DELETE SET NULL,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_bank_tx_import_hash UNIQUE (bank_account_id, import_hash)
);

CREATE INDEX idx_bank_tx_account_date ON bank_transactions (bank_account_id, transaction_date DESC);
CREATE INDEX idx_bank_tx_status ON bank_transactions (bank_account_id, status);

CREATE TRIGGER set_bank_transactions_updated_at
    BEFORE UPDATE ON bank_transactions
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

CREATE TABLE bank_reconciliation_matches (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    reconciliation_id UUID NOT NULL REFERENCES bank_reconciliations(id) ON DELETE CASCADE,
    bank_transaction_id UUID NOT NULL REFERENCES bank_transactions(id) ON DELETE CASCADE,
    journal_line_id UUID NOT NULL REFERENCES journal_lines(id) ON DELETE RESTRICT,
    matched_amount NUMERIC(19, 4) NOT NULL CHECK (matched_amount > 0),
    match_type VARCHAR(24) NOT NULL DEFAULT 'manual' CHECK (match_type IN ('auto', 'manual', 'partial', 'adjustment')),
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_recon_tx_jline UNIQUE (reconciliation_id, bank_transaction_id, journal_line_id)
);

CREATE INDEX idx_bank_recon_matches_recon ON bank_reconciliation_matches (reconciliation_id);
CREATE INDEX idx_bank_recon_matches_jline ON bank_reconciliation_matches (journal_line_id);

-- Seed Banking RBAC permissions
INSERT INTO permissions (code, module, description) VALUES
    ('banking:read', 'banking', 'View bank accounts, imported statement transactions, and reconciliation reports'),
    ('banking:manage', 'banking', 'Create bank accounts, import transactions, match items, and complete reconciliations')
ON CONFLICT (code) DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('super_admin', 'org_admin', 'finance_manager', 'accountant')
  AND p.module = 'banking'
ON CONFLICT DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('ap_officer', 'ar_officer', 'auditor', 'read_only')
  AND p.code = 'banking:read'
ON CONFLICT DO NOTHING;
