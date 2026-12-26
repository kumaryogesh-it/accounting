-- 0021_create_debit_notes_and_vouchers.sql
-- Debit Notes (Purchase Debit Notes & Sales Debit Notes) and Flexible
-- Standalone / On-Account Payment & Receipt Vouchers.

CREATE TABLE debit_notes (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    debit_type VARCHAR(24) NOT NULL CHECK (debit_type IN ('vendor_debit', 'sales_debit')),
    debit_note_number VARCHAR(64) NOT NULL,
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
    CONSTRAINT uq_debit_note_org_number UNIQUE (organization_id, debit_note_number),
    CONSTRAINT chk_debit_note_party CHECK (
        (debit_type = 'vendor_debit' AND supplier_id IS NOT NULL AND customer_id IS NULL) OR
        (debit_type = 'sales_debit' AND customer_id IS NOT NULL AND supplier_id IS NULL)
    )
);

CREATE TABLE debit_note_lines (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    debit_note_id UUID NOT NULL REFERENCES debit_notes(id) ON DELETE CASCADE,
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
    CONSTRAINT uq_debit_note_line_no UNIQUE (debit_note_id, line_number)
);

CREATE TABLE debit_note_applications (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    debit_note_id UUID NOT NULL REFERENCES debit_notes(id) ON DELETE CASCADE,
    target_type VARCHAR(16) NOT NULL CHECK (target_type IN ('bill', 'invoice')),
    target_id UUID NOT NULL,
    applied_amount NUMERIC(20, 4) NOT NULL CHECK (applied_amount > 0),
    applied_date DATE NOT NULL,
    applied_by UUID NOT NULL REFERENCES users(id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_debit_notes_org_type ON debit_notes (tenant_id, organization_id, debit_type, status);
CREATE INDEX idx_debit_note_apps_dn ON debit_note_applications (debit_note_id);

CREATE TRIGGER set_debit_notes_updated_at
    BEFORE UPDATE ON debit_notes
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

-- Extend payments to also support standalone receipts/payments (customer/supplier advance or direct offset GL account)
ALTER TABLE payments
    ADD COLUMN IF NOT EXISTS customer_id UUID REFERENCES customers(id) ON DELETE RESTRICT,
    ADD COLUMN IF NOT EXISTS supplier_id UUID REFERENCES suppliers(id) ON DELETE RESTRICT,
    ADD COLUMN IF NOT EXISTS offset_account_id UUID REFERENCES chart_of_accounts(id) ON DELETE RESTRICT;

DO $$
DECLARE
    con_name TEXT;
BEGIN
    FOR con_name IN
        SELECT con.conname
        FROM pg_constraint con
        JOIN pg_class rel ON rel.oid = con.conrelid
        WHERE rel.relname = 'payments'
          AND con.contype = 'c'
          AND pg_get_constraintdef(con.oid) LIKE '%customer_receipt%'
          AND pg_get_constraintdef(con.oid) LIKE '%invoice_id%'
    LOOP
        EXECUTE format('ALTER TABLE payments DROP CONSTRAINT %I', con_name);
    END LOOP;
END $$;

ALTER TABLE payments
    ADD CONSTRAINT chk_payments_voucher_target CHECK (
        (
            payment_type = 'customer_receipt'
            AND bill_id IS NULL
            AND (invoice_id IS NOT NULL OR customer_id IS NOT NULL OR offset_account_id IS NOT NULL)
        ) OR (
            payment_type = 'supplier_payment'
            AND invoice_id IS NULL
            AND (bill_id IS NOT NULL OR supplier_id IS NOT NULL OR offset_account_id IS NOT NULL)
        )
    );

CREATE INDEX IF NOT EXISTS idx_payments_customer ON payments (customer_id) WHERE customer_id IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_payments_supplier ON payments (supplier_id) WHERE supplier_id IS NOT NULL;

INSERT INTO permissions (code, module, description) VALUES
    ('debit_note:read', 'commercial', 'View purchase and sales debit notes'),
    ('debit_note:manage', 'commercial', 'Create, void, and apply debit notes'),
    ('debit_note:approve', 'commercial', 'Approve and post debit notes to the general ledger'),
    ('payment:read', 'banking', 'View incoming receipt and outgoing payment vouchers'),
    ('payment:create', 'banking', 'Create standalone or party-linked payment and receipt vouchers')
ON CONFLICT (code) DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('super_admin', 'org_admin', 'finance_manager', 'accountant')
  AND p.code IN (
      'debit_note:read', 'debit_note:manage', 'debit_note:approve',
      'payment:read', 'payment:create'
  )
ON CONFLICT DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('ar_officer', 'ap_officer')
  AND p.code IN ('debit_note:read', 'debit_note:manage', 'payment:read', 'payment:create')
ON CONFLICT DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('auditor', 'read_only')
  AND p.code IN ('debit_note:read', 'payment:read')
ON CONFLICT DO NOTHING;
