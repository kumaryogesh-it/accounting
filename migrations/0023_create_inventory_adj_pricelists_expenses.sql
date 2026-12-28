-- 0023_create_inventory_adj_pricelists_expenses.sql
-- Milestone B: Inventory Adjustments, Price Lists, Employee Expense Claims & Billable Expenses

CREATE TABLE price_lists (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    name VARCHAR(160) NOT NULL,
    currency_code CHAR(3) REFERENCES currencies(code),
    pricing_mode VARCHAR(24) NOT NULL DEFAULT 'percentage' CHECK (pricing_mode IN ('percentage', 'fixed')),
    markup_percent NUMERIC(8, 4) NOT NULL DEFAULT 0,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_price_list_org_name UNIQUE (organization_id, name)
);

CREATE TABLE price_list_items (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    price_list_id UUID NOT NULL REFERENCES price_lists(id) ON DELETE CASCADE,
    inventory_item_id UUID NOT NULL REFERENCES inventory_items(id) ON DELETE CASCADE,
    custom_rate NUMERIC(20, 4) NOT NULL CHECK (custom_rate >= 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_price_list_item UNIQUE (price_list_id, inventory_item_id)
);

ALTER TABLE customers
    ADD COLUMN IF NOT EXISTS price_list_id UUID REFERENCES price_lists(id) ON DELETE SET NULL;

CREATE TABLE inventory_adjustments (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    adjustment_number VARCHAR(64) NOT NULL,
    adjustment_date DATE NOT NULL,
    reason VARCHAR(160) NOT NULL,
    notes TEXT NOT NULL DEFAULT '',
    adjustment_account_id UUID NOT NULL REFERENCES chart_of_accounts(id),
    total_value_impact NUMERIC(20, 4) NOT NULL DEFAULT 0,
    status VARCHAR(24) NOT NULL DEFAULT 'posted' CHECK (status IN ('posted')),
    journal_entry_id UUID REFERENCES journal_entries(id),
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_inv_adj_org_number UNIQUE (organization_id, adjustment_number)
);

CREATE TABLE inventory_adjustment_lines (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    adjustment_id UUID NOT NULL REFERENCES inventory_adjustments(id) ON DELETE CASCADE,
    inventory_item_id UUID NOT NULL REFERENCES inventory_items(id) ON DELETE RESTRICT,
    quantity_delta NUMERIC(18, 4) NOT NULL CHECK (quantity_delta <> 0),
    unit_cost NUMERIC(20, 4) NOT NULL DEFAULT 0,
    value_impact NUMERIC(20, 4) NOT NULL DEFAULT 0,
    movement_id UUID REFERENCES inventory_movements(id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE expense_claims (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    claim_number VARCHAR(64) NOT NULL,
    employee_name VARCHAR(160) NOT NULL,
    expense_date DATE NOT NULL,
    currency_code CHAR(3) NOT NULL REFERENCES currencies(code),
    exchange_rate NUMERIC(18, 8) NOT NULL DEFAULT 1.0,
    subtotal NUMERIC(20, 4) NOT NULL DEFAULT 0,
    tax_total NUMERIC(20, 4) NOT NULL DEFAULT 0,
    total_amount NUMERIC(20, 4) NOT NULL DEFAULT 0,
    functional_total NUMERIC(20, 4) NOT NULL DEFAULT 0,
    is_billable BOOLEAN NOT NULL DEFAULT FALSE,
    customer_id UUID REFERENCES customers(id) ON DELETE SET NULL,
    markup_percent NUMERIC(8, 4) NOT NULL DEFAULT 0,
    billed_invoice_id UUID REFERENCES invoices(id) ON DELETE SET NULL,
    paid_through_account_id UUID REFERENCES chart_of_accounts(id),
    status VARCHAR(24) NOT NULL DEFAULT 'draft' CHECK (
        status IN ('draft', 'approved', 'reimbursed', 'billed', 'rejected')
    ),
    notes TEXT NOT NULL DEFAULT '',
    journal_entry_id UUID REFERENCES journal_entries(id),
    reimbursement_journal_id UUID REFERENCES journal_entries(id),
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    approved_by UUID REFERENCES users(id) ON DELETE SET NULL,
    approved_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_expense_claim_org_num UNIQUE (organization_id, claim_number)
);

CREATE TABLE expense_claim_lines (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    claim_id UUID NOT NULL REFERENCES expense_claims(id) ON DELETE CASCADE,
    line_number INTEGER NOT NULL,
    description TEXT NOT NULL,
    category VARCHAR(80) NOT NULL DEFAULT 'general',
    amount NUMERIC(20, 4) NOT NULL CHECK (amount > 0),
    tax_amount NUMERIC(20, 4) NOT NULL DEFAULT 0,
    expense_account_id UUID NOT NULL REFERENCES chart_of_accounts(id),
    tag_value_id UUID REFERENCES reporting_tag_values(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_expense_claim_line_no UNIQUE (claim_id, line_number)
);

CREATE INDEX idx_price_lists_org ON price_lists (tenant_id, organization_id, is_active);
CREATE INDEX idx_inv_adj_org ON inventory_adjustments (tenant_id, organization_id, adjustment_date DESC);
CREATE INDEX idx_expense_claims_org ON expense_claims (tenant_id, organization_id, status, expense_date DESC);

CREATE TRIGGER set_price_lists_updated_at
    BEFORE UPDATE ON price_lists
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

CREATE TRIGGER set_expense_claims_updated_at
    BEFORE UPDATE ON expense_claims
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

INSERT INTO permissions (code, module, description) VALUES
    ('price_list:read', 'inventory', 'View custom price lists and tier rates'),
    ('price_list:manage', 'inventory', 'Create price lists and assign SKU custom prices'),
    ('expense:read', 'expenses', 'View direct/employee expense claims and billable expenses'),
    ('expense:manage', 'expenses', 'Create expense claims and convert billable expenses to invoices'),
    ('expense:approve', 'expenses', 'Approve and reimburse expense claims to the general ledger')
ON CONFLICT (code) DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('super_admin', 'org_admin', 'finance_manager', 'accountant')
  AND p.code IN ('price_list:read', 'price_list:manage', 'expense:read', 'expense:manage', 'expense:approve')
ON CONFLICT DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('ap_officer', 'ar_officer')
  AND p.code IN ('price_list:read', 'expense:read', 'expense:manage')
ON CONFLICT DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('auditor', 'read_only')
  AND p.code IN ('price_list:read', 'expense:read')
ON CONFLICT DO NOTHING;
