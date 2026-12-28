-- 0024_create_projects_orders_retainers.sql
-- Milestone C: Projects & Timesheets, Sales Orders, Delivery Challans, and Retainer Invoices

CREATE TABLE projects (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    code VARCHAR(64) NOT NULL,
    name VARCHAR(180) NOT NULL,
    customer_id UUID NOT NULL REFERENCES customers(id) ON DELETE RESTRICT,
    billing_method VARCHAR(24) NOT NULL DEFAULT 'hourly' CHECK (billing_method IN ('hourly', 'fixed_fee', 'non_billable')),
    hourly_rate NUMERIC(20, 4) NOT NULL DEFAULT 0,
    budget_hours NUMERIC(12, 2) NOT NULL DEFAULT 0,
    budget_amount NUMERIC(20, 4) NOT NULL DEFAULT 0,
    currency_code CHAR(3) NOT NULL REFERENCES currencies(code),
    tag_value_id UUID REFERENCES reporting_tag_values(id) ON DELETE SET NULL,
    status VARCHAR(24) NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'completed', 'archived')),
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_project_org_code UNIQUE (organization_id, code)
);

CREATE TABLE time_entries (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    project_id UUID NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    task_name VARCHAR(160) NOT NULL,
    staff_name VARCHAR(160) NOT NULL,
    work_date DATE NOT NULL,
    hours NUMERIC(10, 2) NOT NULL CHECK (hours > 0),
    hourly_rate NUMERIC(20, 4) NOT NULL DEFAULT 0,
    billable BOOLEAN NOT NULL DEFAULT TRUE,
    billing_status VARCHAR(24) NOT NULL DEFAULT 'unbilled' CHECK (
        billing_status IN ('unbilled', 'billed', 'non_billable')
    ),
    billed_invoice_id UUID REFERENCES invoices(id) ON DELETE SET NULL,
    notes TEXT NOT NULL DEFAULT '',
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE sales_orders (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    so_number VARCHAR(64) NOT NULL,
    customer_id UUID NOT NULL REFERENCES customers(id) ON DELETE RESTRICT,
    quote_id UUID REFERENCES quotes(id) ON DELETE SET NULL,
    reference_number VARCHAR(120),
    order_date DATE NOT NULL,
    expected_shipment_date DATE,
    currency_code CHAR(3) NOT NULL REFERENCES currencies(code),
    exchange_rate NUMERIC(18, 8) NOT NULL DEFAULT 1.0,
    subtotal NUMERIC(20, 4) NOT NULL DEFAULT 0,
    tax_total NUMERIC(20, 4) NOT NULL DEFAULT 0,
    total_amount NUMERIC(20, 4) NOT NULL DEFAULT 0,
    status VARCHAR(24) NOT NULL DEFAULT 'draft' CHECK (
        status IN ('draft', 'confirmed', 'invoiced', 'cancelled')
    ),
    converted_invoice_id UUID REFERENCES invoices(id) ON DELETE SET NULL,
    notes TEXT NOT NULL DEFAULT '',
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_sales_order_org_num UNIQUE (organization_id, so_number)
);

CREATE TABLE sales_order_lines (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    sales_order_id UUID NOT NULL REFERENCES sales_orders(id) ON DELETE CASCADE,
    line_number INTEGER NOT NULL,
    description TEXT NOT NULL,
    quantity NUMERIC(18, 4) NOT NULL DEFAULT 1,
    unit_price NUMERIC(20, 4) NOT NULL DEFAULT 0,
    tax_rate NUMERIC(8, 4) NOT NULL DEFAULT 0,
    line_subtotal NUMERIC(20, 4) NOT NULL DEFAULT 0,
    tax_amount NUMERIC(20, 4) NOT NULL DEFAULT 0,
    line_total NUMERIC(20, 4) NOT NULL DEFAULT 0,
    revenue_account_id UUID NOT NULL REFERENCES chart_of_accounts(id),
    inventory_item_id UUID REFERENCES inventory_items(id) ON DELETE SET NULL,
    CONSTRAINT uq_so_line_no UNIQUE (sales_order_id, line_number)
);

CREATE TABLE delivery_challans (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    challan_number VARCHAR(64) NOT NULL,
    challan_type VARCHAR(32) NOT NULL DEFAULT 'supply_on_approval' CHECK (
        challan_type IN ('supply_on_approval', 'job_work', 'stock_transfer', 'delivery')
    ),
    customer_id UUID REFERENCES customers(id) ON DELETE SET NULL,
    sales_order_id UUID REFERENCES sales_orders(id) ON DELETE SET NULL,
    challan_date DATE NOT NULL,
    transporter_name VARCHAR(160) NOT NULL DEFAULT '',
    vehicle_number VARCHAR(64) NOT NULL DEFAULT '',
    eway_bill_number VARCHAR(64),
    status VARCHAR(24) NOT NULL DEFAULT 'draft' CHECK (
        status IN ('draft', 'dispatched', 'delivered', 'invoiced', 'returned')
    ),
    converted_invoice_id UUID REFERENCES invoices(id) ON DELETE SET NULL,
    notes TEXT NOT NULL DEFAULT '',
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_delivery_challan_org_num UNIQUE (organization_id, challan_number)
);

CREATE TABLE delivery_challan_lines (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    challan_id UUID NOT NULL REFERENCES delivery_challans(id) ON DELETE CASCADE,
    line_number INTEGER NOT NULL,
    description TEXT NOT NULL,
    quantity NUMERIC(18, 4) NOT NULL DEFAULT 1,
    unit_rate NUMERIC(20, 4) NOT NULL DEFAULT 0,
    inventory_item_id UUID REFERENCES inventory_items(id) ON DELETE SET NULL,
    revenue_account_id UUID NOT NULL REFERENCES chart_of_accounts(id),
    CONSTRAINT uq_dc_line_no UNIQUE (challan_id, line_number)
);

CREATE TABLE retainer_invoices (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    retainer_number VARCHAR(64) NOT NULL,
    customer_id UUID NOT NULL REFERENCES customers(id) ON DELETE RESTRICT,
    project_id UUID REFERENCES projects(id) ON DELETE SET NULL,
    issue_date DATE NOT NULL,
    currency_code CHAR(3) NOT NULL REFERENCES currencies(code),
    exchange_rate NUMERIC(18, 8) NOT NULL DEFAULT 1.0,
    amount NUMERIC(20, 4) NOT NULL CHECK (amount > 0),
    amount_collected NUMERIC(20, 4) NOT NULL DEFAULT 0,
    amount_applied NUMERIC(20, 4) NOT NULL DEFAULT 0,
    status VARCHAR(24) NOT NULL DEFAULT 'draft' CHECK (
        status IN ('draft', 'collected', 'partially_applied', 'applied', 'void')
    ),
    deposit_account_id UUID REFERENCES chart_of_accounts(id),
    collection_journal_id UUID REFERENCES journal_entries(id),
    notes TEXT NOT NULL DEFAULT '',
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_retainer_org_num UNIQUE (organization_id, retainer_number)
);

CREATE TABLE retainer_applications (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    retainer_id UUID NOT NULL REFERENCES retainer_invoices(id) ON DELETE CASCADE,
    invoice_id UUID NOT NULL REFERENCES invoices(id) ON DELETE CASCADE,
    applied_amount NUMERIC(20, 4) NOT NULL CHECK (applied_amount > 0),
    applied_date DATE NOT NULL,
    journal_entry_id UUID REFERENCES journal_entries(id),
    applied_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_projects_org ON projects (tenant_id, organization_id, status);
CREATE INDEX idx_time_entries_proj ON time_entries (project_id, billing_status);
CREATE INDEX idx_sales_orders_org ON sales_orders (tenant_id, organization_id, status);
CREATE INDEX idx_challans_org ON delivery_challans (tenant_id, organization_id, status);
CREATE INDEX idx_retainers_org ON retainer_invoices (tenant_id, organization_id, status);

CREATE TRIGGER set_projects_updated_at BEFORE UPDATE ON projects FOR EACH ROW EXECUTE FUNCTION trigger_set_updated_at();
CREATE TRIGGER set_sales_orders_updated_at BEFORE UPDATE ON sales_orders FOR EACH ROW EXECUTE FUNCTION trigger_set_updated_at();
CREATE TRIGGER set_delivery_challans_updated_at BEFORE UPDATE ON delivery_challans FOR EACH ROW EXECUTE FUNCTION trigger_set_updated_at();
CREATE TRIGGER set_retainer_invoices_updated_at BEFORE UPDATE ON retainer_invoices FOR EACH ROW EXECUTE FUNCTION trigger_set_updated_at();

INSERT INTO permissions (code, module, description) VALUES
    ('project:read', 'projects', 'View projects, timesheets, and project profitability'),
    ('project:manage', 'projects', 'Create projects, log time entries, and bill hours to invoices'),
    ('sales_order:read', 'sales', 'View sales orders, delivery challans, and retainer invoices'),
    ('sales_order:manage', 'sales', 'Create, confirm, dispatch, collect retainers, and convert orders/challans')
ON CONFLICT (code) DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('super_admin', 'org_admin', 'finance_manager', 'accountant', 'ar_officer')
  AND p.code IN ('project:read', 'project:manage', 'sales_order:read', 'sales_order:manage')
ON CONFLICT DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('auditor', 'read_only')
  AND p.code IN ('project:read', 'sales_order:read')
ON CONFLICT DO NOTHING;
