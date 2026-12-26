-- 0007_create_core_accounting.sql
-- Phase 2: Chart of Accounts, Accounting Periods, Double-Entry Journal Entries, Journal Lines,
-- PostgreSQL-enforced double-entry balancing & posted immutability triggers, and Phase 2 RBAC permissions.

CREATE TABLE chart_of_accounts (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    parent_id UUID REFERENCES chart_of_accounts(id) ON DELETE RESTRICT,
    code VARCHAR(64) NOT NULL,
    name VARCHAR(255) NOT NULL,
    account_type VARCHAR(32) NOT NULL CHECK (
        account_type IN (
            'assets',
            'liabilities',
            'equity',
            'revenue',
            'expenses',
            'cost_of_goods_sold',
            'other_income',
            'other_expenses'
        )
    ),
    normal_balance VARCHAR(6) NOT NULL CHECK (normal_balance IN ('debit', 'credit')),
    currency_code CHAR(3) REFERENCES currencies(code),
    tax_classification VARCHAR(64),
    reporting_classification VARCHAR(64),
    description TEXT NOT NULL DEFAULT '',
    opening_balance NUMERIC(19, 4) NOT NULL DEFAULT 0,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    is_system BOOLEAN NOT NULL DEFAULT FALSE,
    archived_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_coa_org_code UNIQUE (organization_id, code)
);

CREATE INDEX idx_coa_tenant_org ON chart_of_accounts (tenant_id, organization_id);
CREATE INDEX idx_coa_parent_id ON chart_of_accounts (parent_id);
CREATE INDEX idx_coa_org_type ON chart_of_accounts (organization_id, account_type, is_active);

CREATE TRIGGER set_coa_updated_at
    BEFORE UPDATE ON chart_of_accounts
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

CREATE TABLE accounting_periods (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    name VARCHAR(128) NOT NULL,
    period_type VARCHAR(16) NOT NULL CHECK (period_type IN ('monthly', 'quarterly', 'annual', 'custom')),
    fiscal_year INTEGER NOT NULL CHECK (fiscal_year BETWEEN 1900 AND 2200),
    start_date DATE NOT NULL,
    end_date DATE NOT NULL,
    status VARCHAR(16) NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'locked', 'closed')),
    closed_at TIMESTAMPTZ,
    closed_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (end_date >= start_date),
    CONSTRAINT uq_period_org_dates UNIQUE (organization_id, start_date, end_date)
);

CREATE INDEX idx_periods_tenant_org ON accounting_periods (tenant_id, organization_id, start_date);
CREATE INDEX idx_periods_org_status ON accounting_periods (organization_id, status);

CREATE TRIGGER set_accounting_periods_updated_at
    BEFORE UPDATE ON accounting_periods
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

CREATE TABLE journal_entries (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    journal_number VARCHAR(64) NOT NULL,
    transaction_date DATE NOT NULL,
    posting_date DATE NOT NULL,
    period_id UUID NOT NULL REFERENCES accounting_periods(id) ON DELETE RESTRICT,
    currency_code CHAR(3) NOT NULL REFERENCES currencies(code),
    exchange_rate NUMERIC(28, 10) NOT NULL DEFAULT 1.0 CHECK (exchange_rate > 0),
    reference_number VARCHAR(128),
    description TEXT NOT NULL,
    source_type VARCHAR(32) NOT NULL DEFAULT 'manual',
    source_id UUID,
    reversed_journal_id UUID REFERENCES journal_entries(id) ON DELETE RESTRICT,
    reversed_by_journal_id UUID REFERENCES journal_entries(id) ON DELETE RESTRICT,
    status VARCHAR(24) NOT NULL DEFAULT 'draft' CHECK (
        status IN ('draft', 'pending_approval', 'approved', 'posted', 'reversed')
    ),
    total_debit NUMERIC(19, 4) NOT NULL DEFAULT 0 CHECK (total_debit >= 0),
    total_credit NUMERIC(19, 4) NOT NULL DEFAULT 0 CHECK (total_credit >= 0),
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    approved_by UUID REFERENCES users(id) ON DELETE SET NULL,
    approved_at TIMESTAMPTZ,
    posted_by UUID REFERENCES users(id) ON DELETE SET NULL,
    posted_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_journal_org_number UNIQUE (organization_id, journal_number)
);

CREATE INDEX idx_journals_tenant_org ON journal_entries (tenant_id, organization_id, posting_date DESC);
CREATE INDEX idx_journals_org_status ON journal_entries (organization_id, status);
CREATE INDEX idx_journals_period ON journal_entries (period_id);

CREATE TRIGGER set_journal_entries_updated_at
    BEFORE UPDATE ON journal_entries
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

CREATE TABLE journal_lines (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    journal_entry_id UUID NOT NULL REFERENCES journal_entries(id) ON DELETE CASCADE,
    line_number INTEGER NOT NULL CHECK (line_number > 0),
    account_id UUID NOT NULL REFERENCES chart_of_accounts(id) ON DELETE RESTRICT,
    description TEXT NOT NULL DEFAULT '',
    currency_code CHAR(3) NOT NULL REFERENCES currencies(code),
    debit_amount NUMERIC(19, 4) NOT NULL DEFAULT 0 CHECK (debit_amount >= 0),
    credit_amount NUMERIC(19, 4) NOT NULL DEFAULT 0 CHECK (credit_amount >= 0),
    functional_debit NUMERIC(19, 4) NOT NULL DEFAULT 0 CHECK (functional_debit >= 0),
    functional_credit NUMERIC(19, 4) NOT NULL DEFAULT 0 CHECK (functional_credit >= 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK ((debit_amount > 0 AND credit_amount = 0) OR (credit_amount > 0 AND debit_amount = 0)),
    CHECK ((functional_debit > 0 AND functional_credit = 0) OR (functional_credit > 0 AND functional_debit = 0)),
    CONSTRAINT uq_journal_line_num UNIQUE (journal_entry_id, line_number)
);

CREATE INDEX idx_journal_lines_entry ON journal_lines (journal_entry_id, line_number);
CREATE INDEX idx_journal_lines_account ON journal_lines (organization_id, account_id);

-- Enforce double-entry invariants and posted journal immutability at the PostgreSQL layer
CREATE OR REPLACE FUNCTION trigger_enforce_journal_invariants()
RETURNS TRIGGER AS $$
DECLARE
    line_count INTEGER;
    sum_debit NUMERIC(19, 4);
    sum_credit NUMERIC(19, 4);
    sum_fn_debit NUMERIC(19, 4);
    sum_fn_credit NUMERIC(19, 4);
    p_status VARCHAR(16);
    p_start DATE;
    p_end DATE;
BEGIN
    IF TG_OP = 'DELETE' THEN
        IF OLD.status IN ('posted', 'reversed') THEN
            RAISE EXCEPTION 'Posted or reversed journal entries cannot be deleted';
        END IF;
        RETURN OLD;
    END IF;

    -- Posted entries are immutable except for marking status = 'reversed' with reversed_by_journal_id
    IF TG_OP = 'UPDATE' AND OLD.status = 'posted' THEN
        IF NEW.status = 'reversed'
           AND NEW.reversed_by_journal_id IS NOT NULL
           AND OLD.reversed_by_journal_id IS NULL
           AND NEW.tenant_id = OLD.tenant_id
           AND NEW.organization_id = OLD.organization_id
           AND NEW.journal_number = OLD.journal_number
           AND NEW.transaction_date = OLD.transaction_date
           AND NEW.posting_date = OLD.posting_date
           AND NEW.period_id = OLD.period_id
           AND NEW.currency_code = OLD.currency_code
           AND NEW.exchange_rate = OLD.exchange_rate
           AND NEW.description = OLD.description
           AND NEW.total_debit = OLD.total_debit
           AND NEW.total_credit = OLD.total_credit THEN
            RETURN NEW;
        END IF;
        RAISE EXCEPTION 'Posted journal entries are immutable; create a reversing entry instead';
    END IF;

    IF TG_OP = 'UPDATE' AND OLD.status = 'reversed' THEN
        RAISE EXCEPTION 'Reversed journal entries are immutable';
    END IF;

    -- Validate double-entry balancing and open period whenever transitioning to 'posted'
    IF NEW.status = 'posted' AND (TG_OP = 'INSERT' OR OLD.status <> 'posted') THEN
        SELECT status, start_date, end_date
        INTO p_status, p_start, p_end
        FROM accounting_periods
        WHERE id = NEW.period_id AND organization_id = NEW.organization_id;

        IF NOT FOUND THEN
            RAISE EXCEPTION 'Accounting period % not found for organization %', NEW.period_id, NEW.organization_id;
        END IF;

        IF p_status <> 'open' THEN
            RAISE EXCEPTION 'Cannot post journal entry into % accounting period', p_status;
        END IF;

        IF NEW.posting_date < p_start OR NEW.posting_date > p_end THEN
            RAISE EXCEPTION 'Posting date % is outside accounting period [% .. %]', NEW.posting_date, p_start, p_end;
        END IF;

        SELECT COUNT(*),
               COALESCE(SUM(debit_amount), 0),
               COALESCE(SUM(credit_amount), 0),
               COALESCE(SUM(functional_debit), 0),
               COALESCE(SUM(functional_credit), 0)
        INTO line_count, sum_debit, sum_credit, sum_fn_debit, sum_fn_credit
        FROM journal_lines
        WHERE journal_entry_id = NEW.id;

        IF line_count < 2 THEN
            RAISE EXCEPTION 'Double-entry requires at least 2 journal lines (found %)', line_count;
        END IF;

        IF sum_debit <= 0 OR sum_debit <> sum_credit THEN
            RAISE EXCEPTION 'Journal entry does not balance: debits (%) != credits (%)', sum_debit, sum_credit;
        END IF;

        IF sum_fn_debit <= 0 OR sum_fn_debit <> sum_fn_credit THEN
            RAISE EXCEPTION 'Functional currency lines do not balance: debits (%) != credits (%)', sum_fn_debit, sum_fn_credit;
        END IF;

        NEW.total_debit := sum_fn_debit;
        NEW.total_credit := sum_fn_credit;
    END IF;

    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER enforce_journal_invariants_upd_del
    BEFORE INSERT OR UPDATE OR DELETE ON journal_entries
    FOR EACH ROW
    EXECUTE FUNCTION trigger_enforce_journal_invariants();

-- Protect journal_lines belonging to posted or reversed entries
CREATE OR REPLACE FUNCTION trigger_protect_posted_journal_lines()
RETURNS TRIGGER AS $$
DECLARE
    parent_status VARCHAR(24);
    target_je UUID;
BEGIN
    target_je := CASE WHEN TG_OP = 'DELETE' THEN OLD.journal_entry_id ELSE NEW.journal_entry_id END;
    SELECT status INTO parent_status FROM journal_entries WHERE id = target_je;

    IF parent_status IN ('posted', 'reversed') THEN
        RAISE EXCEPTION 'Cannot % lines of a % journal entry', TG_OP, parent_status;
    END IF;

    RETURN CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER protect_posted_journal_lines
    BEFORE INSERT OR UPDATE OR DELETE ON journal_lines
    FOR EACH ROW
    EXECUTE FUNCTION trigger_protect_posted_journal_lines();

-- Seed Phase 2 RBAC permissions
INSERT INTO permissions (code, module, description) VALUES
    ('account:read', 'chart_of_accounts', 'View chart of accounts, hierarchy, and balances'),
    ('account:create', 'chart_of_accounts', 'Create accounts and apply chart templates'),
    ('account:update', 'chart_of_accounts', 'Modify account details'),
    ('account:archive', 'chart_of_accounts', 'Archive unused accounts'),
    ('period:read', 'accounting_periods', 'View accounting periods'),
    ('period:manage', 'accounting_periods', 'Create and lock accounting periods'),
    ('period:close', 'accounting_periods', 'Close accounting periods'),
    ('period:reopen', 'accounting_periods', 'Reopen closed or locked accounting periods'),
    ('journal:read', 'journal_entries', 'View journal entries and lines'),
    ('journal:create', 'journal_entries', 'Create draft journal entries'),
    ('journal:update', 'journal_entries', 'Edit draft journal entries'),
    ('journal:submit', 'journal_entries', 'Submit draft journal entries for approval'),
    ('journal:approve', 'journal_entries', 'Approve pending journal entries'),
    ('journal:post', 'journal_entries', 'Post validated journal entries to the general ledger'),
    ('journal:reverse', 'journal_entries', 'Reverse posted journal entries'),
    ('journal:delete_draft', 'journal_entries', 'Delete unposted draft journal entries'),
    ('ledger:read', 'general_ledger', 'View general ledger transactions and trial balance')
ON CONFLICT (code) DO NOTHING;

-- Super Admin & Org Admin: all Phase 2 permissions
INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('super_admin', 'org_admin')
  AND p.module IN ('chart_of_accounts', 'accounting_periods', 'journal_entries', 'general_ledger')
ON CONFLICT DO NOTHING;

-- Finance Manager: all Phase 2 permissions (including approval, posting, reversal, period close/reopen)
INSERT INTO role_permissions (role_id, permission_id)
SELECT '00000000-0000-0000-0000-000000000003', p.id
FROM permissions p
WHERE p.module IN ('chart_of_accounts', 'accounting_periods', 'journal_entries', 'general_ledger')
ON CONFLICT DO NOTHING;

-- Accountant: COA CRUD (except archive), periods read/manage, journal create/update/submit/delete_draft, ledger:read
-- (Separation of duties: cannot approve or reopen closed periods, can post only if permitted or org doesn't require approval)
INSERT INTO role_permissions (role_id, permission_id)
SELECT '00000000-0000-0000-0000-000000000004', p.id
FROM permissions p
WHERE p.code IN (
    'account:read', 'account:create', 'account:update',
    'period:read', 'period:manage',
    'journal:read', 'journal:create', 'journal:update', 'journal:submit', 'journal:post', 'journal:delete_draft',
    'ledger:read'
)
ON CONFLICT DO NOTHING;

-- AP/AR Officers: read COA, periods, journals, ledger + create drafts
INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('ap_officer', 'ar_officer')
  AND p.code IN ('account:read', 'period:read', 'journal:read', 'journal:create', 'ledger:read')
ON CONFLICT DO NOTHING;

-- Auditor & Read-Only: read-only access to accounts, periods, journals, and general ledger
INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('auditor', 'read_only')
  AND p.code IN ('account:read', 'period:read', 'journal:read', 'ledger:read')
ON CONFLICT DO NOTHING;
