-- 0016_create_quotes_pos_credits.sql
-- Milestone 1: Sales Quotes / Estimates, Purchase Orders, and Sales & Vendor Credit Notes

CREATE TABLE quotes (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    customer_id UUID NOT NULL REFERENCES customers(id),
    quote_number VARCHAR(64) NOT NULL,
    reference_number VARCHAR(120),
    issue_date DATE NOT NULL,
    expiry_date DATE NOT NULL,
    currency_code CHAR(3) NOT NULL REFERENCES currencies(code),
    exchange_rate NUMERIC(18, 8) NOT NULL DEFAULT 1.0,
    subtotal NUMERIC(20, 4) NOT NULL DEFAULT 0,
    tax_total NUMERIC(20, 4) NOT NULL DEFAULT 0,
    total_amount NUMERIC(20, 4) NOT NULL DEFAULT 0,
    functional_total NUMERIC(20, 4) NOT NULL DEFAULT 0,
    status VARCHAR(32) NOT NULL DEFAULT 'draft' CHECK (
        status IN ('draft', 'sent', 'accepted', 'declined', 'expired', 'converted')
    ),
    notes TEXT NOT NULL DEFAULT '',
    converted_invoice_id UUID REFERENCES invoices(id) ON DELETE SET NULL,
    created_by UUID NOT NULL REFERENCES users(id),
    sent_at TIMESTAMPTZ,
    accepted_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_quote_org_number UNIQUE (organization_id, quote_number)
);

CREATE TABLE quote_lines (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    quote_id UUID NOT NULL REFERENCES quotes(id) ON DELETE CASCADE,
    line_number INTEGER NOT NULL,
    description TEXT NOT NULL,
    quantity NUMERIC(18, 4) NOT NULL DEFAULT 1,
    unit_price NUMERIC(20, 4) NOT NULL DEFAULT 0,
    tax_rate NUMERIC(8, 4) NOT NULL DEFAULT 0,
    tax_code_id UUID REFERENCES taxes(id) ON DELETE SET NULL,
    line_subtotal NUMERIC(20, 4) NOT NULL DEFAULT 0,
    tax_amount NUMERIC(20, 4) NOT NULL DEFAULT 0,
    line_total NUMERIC(20, 4) NOT NULL DEFAULT 0,
    revenue_account_id UUID NOT NULL REFERENCES chart_of_accounts(id),
    inventory_item_id UUID REFERENCES inventory_items(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_quote_line_no UNIQUE (quote_id, line_number)
);

CREATE TABLE purchase_orders (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    supplier_id UUID NOT NULL REFERENCES suppliers(id),
    po_number VARCHAR(64) NOT NULL,
    reference_number VARCHAR(120),
    issue_date DATE NOT NULL,
    expected_date DATE NOT NULL,
    currency_code CHAR(3) NOT NULL REFERENCES currencies(code),
    exchange_rate NUMERIC(18, 8) NOT NULL DEFAULT 1.0,
    subtotal NUMERIC(20, 4) NOT NULL DEFAULT 0,
    tax_total NUMERIC(20, 4) NOT NULL DEFAULT 0,
    total_amount NUMERIC(20, 4) NOT NULL DEFAULT 0,
    functional_total NUMERIC(20, 4) NOT NULL DEFAULT 0,
    status VARCHAR(32) NOT NULL DEFAULT 'draft' CHECK (
        status IN ('draft', 'sent', 'approved', 'received', 'converted', 'cancelled')
    ),
    notes TEXT NOT NULL DEFAULT '',
    converted_bill_id UUID REFERENCES bills(id) ON DELETE SET NULL,
    created_by UUID NOT NULL REFERENCES users(id),
    approved_by UUID REFERENCES users(id) ON DELETE SET NULL,
    approved_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_po_org_number UNIQUE (organization_id, po_number)
);

CREATE TABLE purchase_order_lines (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    purchase_order_id UUID NOT NULL REFERENCES purchase_orders(id) ON DELETE CASCADE,
    line_number INTEGER NOT NULL,
    description TEXT NOT NULL,
    quantity NUMERIC(18, 4) NOT NULL DEFAULT 1,
    unit_price NUMERIC(20, 4) NOT NULL DEFAULT 0,
    tax_rate NUMERIC(8, 4) NOT NULL DEFAULT 0,
    tax_code_id UUID REFERENCES taxes(id) ON DELETE SET NULL,
    line_subtotal NUMERIC(20, 4) NOT NULL DEFAULT 0,
    tax_amount NUMERIC(20, 4) NOT NULL DEFAULT 0,
    line_total NUMERIC(20, 4) NOT NULL DEFAULT 0,
    expense_account_id UUID NOT NULL REFERENCES chart_of_accounts(id),
    inventory_item_id UUID REFERENCES inventory_items(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_po_line_no UNIQUE (purchase_order_id, line_number)
);

CREATE TABLE credit_notes (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    credit_type VARCHAR(24) NOT NULL CHECK (credit_type IN ('sales_credit', 'vendor_credit')),
    credit_note_number VARCHAR(64) NOT NULL,
    customer_id UUID REFERENCES customers(id),
    supplier_id UUID REFERENCES suppliers(id),
    invoice_id UUID REFERENCES invoices(id) ON DELETE SET NULL,
    bill_id UUID REFERENCES bills(id) ON DELETE SET NULL,
    reference_number VARCHAR(120),
    issue_date DATE NOT NULL,
    currency_code CHAR(3) NOT NULL REFERENCES currencies(code),
    exchange_rate NUMERIC(18, 8) NOT NULL DEFAULT 1.0,
    subtotal NUMERIC(20, 4) NOT NULL DEFAULT 0,
    tax_total NUMERIC(20, 4) NOT NULL DEFAULT 0,
    total_amount NUMERIC(20, 4) NOT NULL DEFAULT 0,
    amount_applied NUMERIC(20, 4) NOT NULL DEFAULT 0,
    functional_total NUMERIC(20, 4) NOT NULL DEFAULT 0,
    status VARCHAR(32) NOT NULL DEFAULT 'draft' CHECK (
        status IN ('draft', 'approved', 'partially_applied', 'applied', 'void')
    ),
    reason TEXT NOT NULL DEFAULT '',
    control_account_id UUID REFERENCES chart_of_accounts(id),
    journal_entry_id UUID REFERENCES journal_entries(id),
    created_by UUID NOT NULL REFERENCES users(id),
    approved_by UUID REFERENCES users(id) ON DELETE SET NULL,
    approved_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_credit_note_org_number UNIQUE (organization_id, credit_note_number),
    CONSTRAINT chk_credit_note_party CHECK (
        (credit_type = 'sales_credit' AND customer_id IS NOT NULL AND supplier_id IS NULL) OR
        (credit_type = 'vendor_credit' AND supplier_id IS NOT NULL AND customer_id IS NULL)
    )
);

CREATE TABLE credit_note_lines (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    credit_note_id UUID NOT NULL REFERENCES credit_notes(id) ON DELETE CASCADE,
    line_number INTEGER NOT NULL,
    description TEXT NOT NULL,
    quantity NUMERIC(18, 4) NOT NULL DEFAULT 1,
    unit_price NUMERIC(20, 4) NOT NULL DEFAULT 0,
    tax_rate NUMERIC(8, 4) NOT NULL DEFAULT 0,
    tax_code_id UUID REFERENCES taxes(id) ON DELETE SET NULL,
    line_subtotal NUMERIC(20, 4) NOT NULL DEFAULT 0,
    tax_amount NUMERIC(20, 4) NOT NULL DEFAULT 0,
    line_total NUMERIC(20, 4) NOT NULL DEFAULT 0,
    account_id UUID NOT NULL REFERENCES chart_of_accounts(id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_credit_note_line_no UNIQUE (credit_note_id, line_number)
);

CREATE TABLE credit_note_applications (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    credit_note_id UUID NOT NULL REFERENCES credit_notes(id) ON DELETE CASCADE,
    target_type VARCHAR(16) NOT NULL CHECK (target_type IN ('invoice', 'bill')),
    target_id UUID NOT NULL,
    applied_amount NUMERIC(20, 4) NOT NULL CHECK (applied_amount > 0),
    applied_date DATE NOT NULL,
    applied_by UUID NOT NULL REFERENCES users(id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

ALTER TABLE invoices
    ADD COLUMN IF NOT EXISTS quote_id UUID REFERENCES quotes(id) ON DELETE SET NULL;

ALTER TABLE bills
    ADD COLUMN IF NOT EXISTS purchase_order_id UUID REFERENCES purchase_orders(id) ON DELETE SET NULL;

CREATE INDEX idx_quotes_org_status ON quotes (tenant_id, organization_id, status);
CREATE INDEX idx_pos_org_status ON purchase_orders (tenant_id, organization_id, status);
CREATE INDEX idx_credit_notes_org_type ON credit_notes (tenant_id, organization_id, credit_type, status);
CREATE INDEX idx_credit_note_apps_cn ON credit_note_applications (credit_note_id);

CREATE TRIGGER set_quotes_updated_at
    BEFORE UPDATE ON quotes
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

CREATE TRIGGER set_purchase_orders_updated_at
    BEFORE UPDATE ON purchase_orders
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

CREATE TRIGGER set_credit_notes_updated_at
    BEFORE UPDATE ON credit_notes
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

INSERT INTO permissions (code, module, description) VALUES
    ('quote:read', 'accounts_receivable', 'View sales quotes and estimates'),
    ('quote:manage', 'accounts_receivable', 'Create, send, accept, and convert sales quotes to invoices'),
    ('purchase_order:read', 'accounts_payable', 'View purchase orders'),
    ('purchase_order:manage', 'accounts_payable', 'Create, send, and convert purchase orders to bills'),
    ('purchase_order:approve', 'accounts_payable', 'Approve purchase orders'),
    ('credit_note:read', 'commercial', 'View sales credit notes and vendor credits'),
    ('credit_note:manage', 'commercial', 'Create and apply sales credit notes and vendor credits'),
    ('credit_note:approve', 'commercial', 'Approve and post credit notes to the general ledger')
ON CONFLICT (code) DO NOTHING;

-- Full privileges for Super Admin, Org Admin, Finance Manager, Accountant
INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('super_admin', 'org_admin', 'finance_manager', 'accountant')
  AND p.code IN (
      'quote:read', 'quote:manage',
      'purchase_order:read', 'purchase_order:manage', 'purchase_order:approve',
      'credit_note:read', 'credit_note:manage', 'credit_note:approve'
  )
ON CONFLICT DO NOTHING;

-- AR Officer
INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug = 'ar_officer'
  AND p.code IN ('quote:read', 'quote:manage', 'credit_note:read', 'credit_note:manage')
ON CONFLICT DO NOTHING;

-- AP Officer
INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug = 'ap_officer'
  AND p.code IN ('purchase_order:read', 'purchase_order:manage', 'credit_note:read', 'credit_note:manage')
ON CONFLICT DO NOTHING;

-- Auditor & Read-Only User
INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('auditor', 'read_only')
  AND p.code IN ('quote:read', 'purchase_order:read', 'credit_note:read')
ON CONFLICT DO NOTHING;
