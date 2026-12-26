-- 0009_create_ap_ar_invoicing.sql
-- Phase 4: Customers, Suppliers, Sales Invoices (AR), Supplier Bills (AP),
-- Payments, and RBAC Permissions.

CREATE TABLE customers (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    code VARCHAR(64) NOT NULL,
    name VARCHAR(255) NOT NULL,
    legal_name VARCHAR(255),
    email VARCHAR(255),
    phone VARCHAR(64),
    tax_id VARCHAR(128),
    billing_address TEXT NOT NULL DEFAULT '',
    currency_code CHAR(3) REFERENCES currencies(code),
    payment_terms_days INTEGER NOT NULL DEFAULT 30 CHECK (payment_terms_days BETWEEN 0 AND 365),
    receivable_account_id UUID REFERENCES chart_of_accounts(id) ON DELETE RESTRICT,
    notes TEXT NOT NULL DEFAULT '',
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_customer_org_code UNIQUE (organization_id, code)
);

CREATE INDEX idx_customers_tenant_org ON customers (tenant_id, organization_id, is_active);

CREATE TRIGGER set_customers_updated_at
    BEFORE UPDATE ON customers
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

CREATE TABLE suppliers (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    code VARCHAR(64) NOT NULL,
    name VARCHAR(255) NOT NULL,
    legal_name VARCHAR(255),
    email VARCHAR(255),
    phone VARCHAR(64),
    tax_id VARCHAR(128),
    billing_address TEXT NOT NULL DEFAULT '',
    currency_code CHAR(3) REFERENCES currencies(code),
    payment_terms_days INTEGER NOT NULL DEFAULT 30 CHECK (payment_terms_days BETWEEN 0 AND 365),
    payable_account_id UUID REFERENCES chart_of_accounts(id) ON DELETE RESTRICT,
    default_expense_account_id UUID REFERENCES chart_of_accounts(id) ON DELETE RESTRICT,
    notes TEXT NOT NULL DEFAULT '',
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_supplier_org_code UNIQUE (organization_id, code)
);

CREATE INDEX idx_suppliers_tenant_org ON suppliers (tenant_id, organization_id, is_active);

CREATE TRIGGER set_suppliers_updated_at
    BEFORE UPDATE ON suppliers
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

CREATE TABLE invoices (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    customer_id UUID NOT NULL REFERENCES customers(id) ON DELETE RESTRICT,
    invoice_number VARCHAR(64) NOT NULL,
    reference_number VARCHAR(128),
    issue_date DATE NOT NULL,
    due_date DATE NOT NULL CHECK (due_date >= issue_date),
    currency_code CHAR(3) NOT NULL REFERENCES currencies(code),
    exchange_rate NUMERIC(28, 10) NOT NULL DEFAULT 1.0 CHECK (exchange_rate > 0),
    subtotal NUMERIC(19, 4) NOT NULL DEFAULT 0 CHECK (subtotal >= 0),
    tax_total NUMERIC(19, 4) NOT NULL DEFAULT 0 CHECK (tax_total >= 0),
    total_amount NUMERIC(19, 4) NOT NULL DEFAULT 0 CHECK (total_amount >= 0),
    amount_paid NUMERIC(19, 4) NOT NULL DEFAULT 0 CHECK (amount_paid >= 0),
    functional_total NUMERIC(19, 4) NOT NULL DEFAULT 0 CHECK (functional_total >= 0),
    status VARCHAR(24) NOT NULL DEFAULT 'draft' CHECK (
        status IN ('draft', 'approved', 'sent', 'partially_paid', 'paid', 'cancelled')
    ),
    notes TEXT NOT NULL DEFAULT '',
    receivable_account_id UUID REFERENCES chart_of_accounts(id) ON DELETE RESTRICT,
    journal_entry_id UUID REFERENCES journal_entries(id) ON DELETE RESTRICT,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    approved_by UUID REFERENCES users(id) ON DELETE SET NULL,
    approved_at TIMESTAMPTZ,
    sent_at TIMESTAMPTZ,
    cancelled_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_invoice_org_number UNIQUE (organization_id, invoice_number)
);

CREATE INDEX idx_invoices_tenant_org ON invoices (tenant_id, organization_id, issue_date DESC);
CREATE INDEX idx_invoices_org_status ON invoices (organization_id, status);
CREATE INDEX idx_invoices_customer ON invoices (customer_id);

CREATE TRIGGER set_invoices_updated_at
    BEFORE UPDATE ON invoices
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

CREATE TABLE invoice_lines (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    invoice_id UUID NOT NULL REFERENCES invoices(id) ON DELETE CASCADE,
    line_number INTEGER NOT NULL CHECK (line_number > 0),
    description TEXT NOT NULL,
    quantity NUMERIC(19, 4) NOT NULL DEFAULT 1 CHECK (quantity > 0),
    unit_price NUMERIC(19, 4) NOT NULL CHECK (unit_price >= 0),
    tax_rate NUMERIC(9, 4) NOT NULL DEFAULT 0 CHECK (tax_rate >= 0 AND tax_rate <= 100),
    tax_amount NUMERIC(19, 4) NOT NULL DEFAULT 0 CHECK (tax_amount >= 0),
    line_subtotal NUMERIC(19, 4) NOT NULL DEFAULT 0 CHECK (line_subtotal >= 0),
    line_total NUMERIC(19, 4) NOT NULL DEFAULT 0 CHECK (line_total >= 0),
    revenue_account_id UUID NOT NULL REFERENCES chart_of_accounts(id) ON DELETE RESTRICT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_invoice_line_num UNIQUE (invoice_id, line_number)
);

CREATE INDEX idx_invoice_lines_invoice ON invoice_lines (invoice_id, line_number);

CREATE TABLE bills (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    supplier_id UUID NOT NULL REFERENCES suppliers(id) ON DELETE RESTRICT,
    bill_number VARCHAR(64) NOT NULL,
    supplier_invoice_number VARCHAR(128),
    issue_date DATE NOT NULL,
    due_date DATE NOT NULL CHECK (due_date >= issue_date),
    currency_code CHAR(3) NOT NULL REFERENCES currencies(code),
    exchange_rate NUMERIC(28, 10) NOT NULL DEFAULT 1.0 CHECK (exchange_rate > 0),
    subtotal NUMERIC(19, 4) NOT NULL DEFAULT 0 CHECK (subtotal >= 0),
    tax_total NUMERIC(19, 4) NOT NULL DEFAULT 0 CHECK (tax_total >= 0),
    total_amount NUMERIC(19, 4) NOT NULL DEFAULT 0 CHECK (total_amount >= 0),
    amount_paid NUMERIC(19, 4) NOT NULL DEFAULT 0 CHECK (amount_paid >= 0),
    functional_total NUMERIC(19, 4) NOT NULL DEFAULT 0 CHECK (functional_total >= 0),
    status VARCHAR(24) NOT NULL DEFAULT 'draft' CHECK (
        status IN ('draft', 'approved', 'partially_paid', 'paid', 'cancelled')
    ),
    notes TEXT NOT NULL DEFAULT '',
    payable_account_id UUID REFERENCES chart_of_accounts(id) ON DELETE RESTRICT,
    journal_entry_id UUID REFERENCES journal_entries(id) ON DELETE RESTRICT,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    approved_by UUID REFERENCES users(id) ON DELETE SET NULL,
    approved_at TIMESTAMPTZ,
    cancelled_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_bill_org_number UNIQUE (organization_id, bill_number)
);

CREATE INDEX idx_bills_tenant_org ON bills (tenant_id, organization_id, issue_date DESC);
CREATE INDEX idx_bills_org_status ON bills (organization_id, status);
CREATE INDEX idx_bills_supplier ON bills (supplier_id);

CREATE TRIGGER set_bills_updated_at
    BEFORE UPDATE ON bills
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

CREATE TABLE bill_lines (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    bill_id UUID NOT NULL REFERENCES bills(id) ON DELETE CASCADE,
    line_number INTEGER NOT NULL CHECK (line_number > 0),
    description TEXT NOT NULL,
    quantity NUMERIC(19, 4) NOT NULL DEFAULT 1 CHECK (quantity > 0),
    unit_price NUMERIC(19, 4) NOT NULL CHECK (unit_price >= 0),
    tax_rate NUMERIC(9, 4) NOT NULL DEFAULT 0 CHECK (tax_rate >= 0 AND tax_rate <= 100),
    tax_amount NUMERIC(19, 4) NOT NULL DEFAULT 0 CHECK (tax_amount >= 0),
    line_subtotal NUMERIC(19, 4) NOT NULL DEFAULT 0 CHECK (line_subtotal >= 0),
    line_total NUMERIC(19, 4) NOT NULL DEFAULT 0 CHECK (line_total >= 0),
    expense_account_id UUID NOT NULL REFERENCES chart_of_accounts(id) ON DELETE RESTRICT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_bill_line_num UNIQUE (bill_id, line_number)
);

CREATE INDEX idx_bill_lines_bill ON bill_lines (bill_id, line_number);

CREATE TABLE payments (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    payment_number VARCHAR(64) NOT NULL,
    payment_type VARCHAR(24) NOT NULL CHECK (payment_type IN ('customer_receipt', 'supplier_payment')),
    invoice_id UUID REFERENCES invoices(id) ON DELETE RESTRICT,
    bill_id UUID REFERENCES bills(id) ON DELETE RESTRICT,
    payment_date DATE NOT NULL,
    currency_code CHAR(3) NOT NULL REFERENCES currencies(code),
    exchange_rate NUMERIC(28, 10) NOT NULL DEFAULT 1.0 CHECK (exchange_rate > 0),
    amount NUMERIC(19, 4) NOT NULL CHECK (amount > 0),
    functional_amount NUMERIC(19, 4) NOT NULL CHECK (functional_amount > 0),
    payment_method VARCHAR(32) NOT NULL DEFAULT 'bank_transfer',
    reference VARCHAR(128),
    notes TEXT NOT NULL DEFAULT '',
    cash_account_id UUID NOT NULL REFERENCES chart_of_accounts(id) ON DELETE RESTRICT,
    journal_entry_id UUID NOT NULL REFERENCES journal_entries(id) ON DELETE RESTRICT,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_payment_org_number UNIQUE (organization_id, payment_number),
    CHECK (
        (payment_type = 'customer_receipt' AND invoice_id IS NOT NULL AND bill_id IS NULL)
        OR (payment_type = 'supplier_payment' AND bill_id IS NOT NULL AND invoice_id IS NULL)
    )
);

CREATE INDEX idx_payments_tenant_org ON payments (tenant_id, organization_id, payment_date DESC);
CREATE INDEX idx_payments_invoice ON payments (invoice_id) WHERE invoice_id IS NOT NULL;
CREATE INDEX idx_payments_bill ON payments (bill_id) WHERE bill_id IS NOT NULL;

-- Seed Phase 4 AP & AR RBAC permissions
INSERT INTO permissions (code, module, description) VALUES
    ('customer:read', 'accounts_receivable', 'View customers and receivable history'),
    ('customer:manage', 'accounts_receivable', 'Create and update customers'),
    ('invoice:read', 'accounts_receivable', 'View sales invoices and payments'),
    ('invoice:create', 'accounts_receivable', 'Create and edit draft sales invoices'),
    ('invoice:approve', 'accounts_receivable', 'Approve sales invoices and post receivable journals'),
    ('invoice:send', 'accounts_receivable', 'Mark approved sales invoices as sent'),
    ('invoice:pay', 'accounts_receivable', 'Record customer payments against invoices'),
    ('invoice:cancel', 'accounts_receivable', 'Cancel draft or posted invoices via journal reversal'),
    ('supplier:read', 'accounts_payable', 'View suppliers and payable history'),
    ('supplier:manage', 'accounts_payable', 'Create and update suppliers'),
    ('bill:read', 'accounts_payable', 'View supplier bills and payments'),
    ('bill:create', 'accounts_payable', 'Create and edit draft supplier bills'),
    ('bill:approve', 'accounts_payable', 'Approve supplier bills and post payable journals'),
    ('bill:pay', 'accounts_payable', 'Record vendor payments against bills'),
    ('bill:cancel', 'accounts_payable', 'Cancel draft or posted bills via journal reversal')
ON CONFLICT (code) DO NOTHING;

-- Super Admin, Org Admin, Finance Manager get all AP & AR permissions
INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('super_admin', 'org_admin', 'finance_manager')
  AND p.module IN ('accounts_receivable', 'accounts_payable')
ON CONFLICT DO NOTHING;

-- Accountant gets operational AR & AP access (separation of duties: approval/cancel reserved for Finance Manager+)
INSERT INTO role_permissions (role_id, permission_id)
SELECT '00000000-0000-0000-0000-000000000004', p.id
FROM permissions p
WHERE p.code IN (
    'customer:read', 'customer:manage', 'invoice:read', 'invoice:create', 'invoice:send', 'invoice:pay',
    'supplier:read', 'supplier:manage', 'bill:read', 'bill:create', 'bill:pay'
)
ON CONFLICT DO NOTHING;

-- AR Officer gets customer & invoice operations (except approve/cancel)
INSERT INTO role_permissions (role_id, permission_id)
SELECT '00000000-0000-0000-0000-000000000006', p.id
FROM permissions p
WHERE p.code IN (
    'customer:read', 'customer:manage', 'invoice:read', 'invoice:create', 'invoice:send', 'invoice:pay'
)
ON CONFLICT DO NOTHING;

-- AP Officer gets supplier & bill operations (except approve/cancel)
INSERT INTO role_permissions (role_id, permission_id)
SELECT '00000000-0000-0000-0000-000000000005', p.id
FROM permissions p
WHERE p.code IN (
    'supplier:read', 'supplier:manage', 'bill:read', 'bill:create', 'bill:pay'
)
ON CONFLICT DO NOTHING;

-- Auditor & Read-Only get read access
INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('auditor', 'read_only')
  AND p.code IN ('customer:read', 'invoice:read', 'supplier:read', 'bill:read')
ON CONFLICT DO NOTHING;
