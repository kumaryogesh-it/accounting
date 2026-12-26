-- 0013_create_inventory_and_payroll.sql
-- Inventory Management (items, weighted-average perpetual valuation, double-entry stock movements)
-- & Payroll Management (employees, gross-to-net payroll runs, accrual/disbursement journals, RBAC).

CREATE TABLE inventory_items (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    sku VARCHAR(64) NOT NULL,
    name VARCHAR(255) NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    unit_of_measure VARCHAR(32) NOT NULL DEFAULT 'EA',
    valuation_method VARCHAR(32) NOT NULL DEFAULT 'weighted_average' CHECK (valuation_method IN ('weighted_average', 'fifo')),
    quantity_on_hand NUMERIC(19, 4) NOT NULL DEFAULT 0 CHECK (quantity_on_hand >= 0),
    unit_cost NUMERIC(19, 4) NOT NULL DEFAULT 0 CHECK (unit_cost >= 0),
    total_value NUMERIC(19, 4) NOT NULL DEFAULT 0 CHECK (total_value >= 0),
    sale_price NUMERIC(19, 4) NOT NULL DEFAULT 0 CHECK (sale_price >= 0),
    reorder_point NUMERIC(19, 4) NOT NULL DEFAULT 0 CHECK (reorder_point >= 0),
    inventory_account_id UUID REFERENCES chart_of_accounts(id) ON DELETE RESTRICT,
    cogs_account_id UUID REFERENCES chart_of_accounts(id) ON DELETE RESTRICT,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_inventory_item_org_sku UNIQUE (organization_id, sku)
);

CREATE INDEX idx_inventory_items_org ON inventory_items (tenant_id, organization_id, is_active);

CREATE TRIGGER set_inventory_items_updated_at
    BEFORE UPDATE ON inventory_items
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

CREATE TABLE inventory_movements (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    item_id UUID NOT NULL REFERENCES inventory_items(id) ON DELETE RESTRICT,
    movement_number VARCHAR(64) NOT NULL,
    movement_type VARCHAR(32) NOT NULL CHECK (movement_type IN (
        'purchase_receipt',
        'sale_issue',
        'adjustment_in',
        'adjustment_out',
        'opening_balance'
    )),
    movement_date DATE NOT NULL,
    quantity NUMERIC(19, 4) NOT NULL CHECK (quantity > 0),
    unit_cost NUMERIC(19, 4) NOT NULL CHECK (unit_cost >= 0),
    total_cost NUMERIC(19, 4) NOT NULL CHECK (total_cost >= 0),
    quantity_after NUMERIC(19, 4) NOT NULL CHECK (quantity_after >= 0),
    avg_cost_after NUMERIC(19, 4) NOT NULL CHECK (avg_cost_after >= 0),
    reference VARCHAR(128),
    notes TEXT NOT NULL DEFAULT '',
    offset_account_id UUID REFERENCES chart_of_accounts(id) ON DELETE RESTRICT,
    journal_entry_id UUID REFERENCES journal_entries(id) ON DELETE SET NULL,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_inventory_movement_org_num UNIQUE (organization_id, movement_number)
);

CREATE INDEX idx_inventory_movements_item ON inventory_movements (item_id, movement_date DESC, created_at DESC);

CREATE TABLE employees (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    employee_code VARCHAR(64) NOT NULL,
    full_name VARCHAR(255) NOT NULL,
    email VARCHAR(255),
    department VARCHAR(128) NOT NULL DEFAULT '',
    job_title VARCHAR(128) NOT NULL DEFAULT '',
    pay_frequency VARCHAR(24) NOT NULL DEFAULT 'monthly' CHECK (pay_frequency IN ('weekly', 'biweekly', 'semimonthly', 'monthly')),
    currency_code CHAR(3) NOT NULL REFERENCES currencies(code),
    base_salary NUMERIC(19, 4) NOT NULL CHECK (base_salary >= 0),
    tax_rate_percent NUMERIC(7, 4) NOT NULL DEFAULT 20.0000 CHECK (tax_rate_percent >= 0 AND tax_rate_percent <= 100),
    deduction_amount NUMERIC(19, 4) NOT NULL DEFAULT 0 CHECK (deduction_amount >= 0),
    employer_tax_rate_percent NUMERIC(7, 4) NOT NULL DEFAULT 7.6500 CHECK (employer_tax_rate_percent >= 0 AND employer_tax_rate_percent <= 100),
    expense_account_id UUID REFERENCES chart_of_accounts(id) ON DELETE RESTRICT,
    status VARCHAR(24) NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'inactive', 'terminated')),
    hired_at DATE,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_employee_org_code UNIQUE (organization_id, employee_code)
);

CREATE INDEX idx_employees_org ON employees (tenant_id, organization_id, status);

CREATE TRIGGER set_employees_updated_at
    BEFORE UPDATE ON employees
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

CREATE TABLE payroll_runs (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    run_number VARCHAR(64) NOT NULL,
    period_start DATE NOT NULL,
    period_end DATE NOT NULL CHECK (period_end >= period_start),
    pay_date DATE NOT NULL,
    currency_code CHAR(3) NOT NULL REFERENCES currencies(code),
    status VARCHAR(24) NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'approved', 'paid', 'cancelled')),
    total_gross NUMERIC(19, 4) NOT NULL DEFAULT 0,
    total_employee_taxes NUMERIC(19, 4) NOT NULL DEFAULT 0,
    total_deductions NUMERIC(19, 4) NOT NULL DEFAULT 0,
    total_net NUMERIC(19, 4) NOT NULL DEFAULT 0,
    total_employer_taxes NUMERIC(19, 4) NOT NULL DEFAULT 0,
    expense_account_id UUID REFERENCES chart_of_accounts(id) ON DELETE RESTRICT,
    payable_account_id UUID REFERENCES chart_of_accounts(id) ON DELETE RESTRICT,
    tax_liability_account_id UUID REFERENCES chart_of_accounts(id) ON DELETE RESTRICT,
    cash_account_id UUID REFERENCES chart_of_accounts(id) ON DELETE RESTRICT,
    accrual_journal_entry_id UUID REFERENCES journal_entries(id) ON DELETE SET NULL,
    payment_journal_entry_id UUID REFERENCES journal_entries(id) ON DELETE SET NULL,
    notes TEXT NOT NULL DEFAULT '',
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    approved_by UUID REFERENCES users(id) ON DELETE SET NULL,
    approved_at TIMESTAMPTZ,
    paid_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_payroll_run_org_num UNIQUE (organization_id, run_number)
);

CREATE INDEX idx_payroll_runs_org ON payroll_runs (tenant_id, organization_id, pay_date DESC);

CREATE TRIGGER set_payroll_runs_updated_at
    BEFORE UPDATE ON payroll_runs
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

CREATE TABLE payroll_run_lines (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    payroll_run_id UUID NOT NULL REFERENCES payroll_runs(id) ON DELETE CASCADE,
    employee_id UUID NOT NULL REFERENCES employees(id) ON DELETE RESTRICT,
    employee_code VARCHAR(64) NOT NULL,
    employee_name VARCHAR(255) NOT NULL,
    gross_pay NUMERIC(19, 4) NOT NULL CHECK (gross_pay >= 0),
    bonus NUMERIC(19, 4) NOT NULL DEFAULT 0 CHECK (bonus >= 0),
    employee_tax NUMERIC(19, 4) NOT NULL DEFAULT 0 CHECK (employee_tax >= 0),
    other_deductions NUMERIC(19, 4) NOT NULL DEFAULT 0 CHECK (other_deductions >= 0),
    net_pay NUMERIC(19, 4) NOT NULL CHECK (net_pay >= 0),
    employer_tax NUMERIC(19, 4) NOT NULL DEFAULT 0 CHECK (employer_tax >= 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_payroll_run_lines_run ON payroll_run_lines (payroll_run_id);

-- RBAC Permissions for Inventory & Payroll
INSERT INTO permissions (code, module, description) VALUES
    ('inventory:read', 'inventory', 'View inventory items, stock levels, valuation reports, and movement history'),
    ('inventory:manage', 'inventory', 'Create and update inventory items and SKU configurations'),
    ('inventory:adjust', 'inventory', 'Record stock receipts, sales issues, and inventory adjustments posting GL entries'),
    ('payroll:read', 'payroll', 'View employee records, payroll runs, and payslip line items'),
    ('payroll:manage', 'payroll', 'Create and manage employees and draft payroll runs'),
    ('payroll:approve', 'payroll', 'Approve payroll runs and post accrual salary & tax liability journals'),
    ('payroll:pay', 'payroll', 'Disburse approved payroll runs and post cash payment journals')
ON CONFLICT (code) DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('super_admin', 'org_admin', 'finance_manager', 'accountant')
  AND p.module IN ('inventory', 'payroll')
ON CONFLICT DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('auditor', 'read_only')
  AND p.code IN ('inventory:read', 'payroll:read')
ON CONFLICT DO NOTHING;
