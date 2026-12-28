-- 0025_create_workflows_portals_india_compliance.sql
-- Milestone D: Workflow Automation, Scheduled Reports, Customer/Vendor Portals,
-- and India GST/TDS/e-Invoicing/e-Way Bill Compliance Pack

CREATE TABLE workflow_rules (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    name VARCHAR(160) NOT NULL,
    trigger_event VARCHAR(48) NOT NULL CHECK (
        trigger_event IN ('bill_over_threshold', 'invoice_overdue_reminder', 'scheduled_digest', 'document_uploaded')
    ),
    threshold_amount NUMERIC(20, 4),
    overdue_days INTEGER DEFAULT 7,
    action_type VARCHAR(48) NOT NULL CHECK (
        action_type IN ('flag_approval', 'send_reminder_log', 'webhook_notify', 'email_digest_log')
    ),
    webhook_url TEXT,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    execution_count INTEGER NOT NULL DEFAULT 0,
    last_executed_at TIMESTAMPTZ,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE workflow_executions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    rule_id UUID NOT NULL REFERENCES workflow_rules(id) ON DELETE CASCADE,
    status VARCHAR(24) NOT NULL DEFAULT 'executed',
    matched_count INTEGER NOT NULL DEFAULT 0,
    summary TEXT NOT NULL DEFAULT '',
    details_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    executed_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE scheduled_reports (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    name VARCHAR(160) NOT NULL,
    report_type VARCHAR(48) NOT NULL CHECK (
        report_type IN ('profit_and_loss', 'balance_sheet', 'cash_flow', 'ar_aging', 'ap_aging')
    ),
    format VARCHAR(16) NOT NULL DEFAULT 'pdf' CHECK (format IN ('pdf', 'xlsx', 'csv')),
    frequency VARCHAR(24) NOT NULL CHECK (frequency IN ('weekly', 'monthly', 'quarterly')),
    recipient_email VARCHAR(255) NOT NULL,
    next_run_date DATE NOT NULL,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    last_sent_at TIMESTAMPTZ,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Customer & Vendor Self-Service Portals
CREATE TABLE portal_tokens (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    portal_type VARCHAR(16) NOT NULL CHECK (portal_type IN ('customer', 'vendor')),
    customer_id UUID REFERENCES customers(id) ON DELETE CASCADE,
    supplier_id UUID REFERENCES suppliers(id) ON DELETE CASCADE,
    token_hash VARCHAR(64) NOT NULL UNIQUE,
    label VARCHAR(160) NOT NULL,
    expires_at TIMESTAMPTZ NOT NULL,
    is_revoked BOOLEAN NOT NULL DEFAULT FALSE,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT chk_portal_party CHECK (
        (portal_type = 'customer' AND customer_id IS NOT NULL AND supplier_id IS NULL) OR
        (portal_type = 'vendor' AND supplier_id IS NOT NULL AND customer_id IS NULL)
    )
);

CREATE TABLE portal_comments (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    portal_token_id UUID REFERENCES portal_tokens(id) ON DELETE SET NULL,
    author_type VARCHAR(24) NOT NULL CHECK (author_type IN ('customer', 'vendor', 'staff')),
    author_name VARCHAR(160) NOT NULL,
    resource_type VARCHAR(32) NOT NULL,
    resource_id UUID NOT NULL,
    comment TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- India Compliance Pack: Section-wise TDS Deductions, GSTR-2B ITC Reconciliation, e-Invoicing & e-Way Bills
CREATE TABLE tds_deductions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    deduction_number VARCHAR(64) NOT NULL,
    section_code VARCHAR(32) NOT NULL,
    supplier_id UUID NOT NULL REFERENCES suppliers(id) ON DELETE RESTRICT,
    bill_id UUID REFERENCES bills(id) ON DELETE SET NULL,
    deduction_date DATE NOT NULL,
    gross_amount NUMERIC(20, 4) NOT NULL CHECK (gross_amount > 0),
    tds_rate NUMERIC(8, 4) NOT NULL CHECK (tds_rate >= 0 AND tds_rate <= 100),
    tds_amount NUMERIC(20, 4) NOT NULL CHECK (tds_amount >= 0),
    net_payable NUMERIC(20, 4) NOT NULL,
    challan_number VARCHAR(64),
    status VARCHAR(24) NOT NULL DEFAULT 'deducted' CHECK (status IN ('deducted', 'deposited')),
    journal_entry_id UUID REFERENCES journal_entries(id),
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_tds_org_num UNIQUE (organization_id, deduction_number)
);

CREATE TABLE gstr2b_reconciliations (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    return_period VARCHAR(16) NOT NULL,
    total_entries INTEGER NOT NULL DEFAULT 0,
    matched_count INTEGER NOT NULL DEFAULT 0,
    mismatch_count INTEGER NOT NULL DEFAULT 0,
    missing_in_books_count INTEGER NOT NULL DEFAULT 0,
    eligible_itc_total NUMERIC(20, 4) NOT NULL DEFAULT 0,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE gstr2b_entries (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    reconciliation_id UUID NOT NULL REFERENCES gstr2b_reconciliations(id) ON DELETE CASCADE,
    supplier_gstin VARCHAR(32) NOT NULL,
    supplier_name VARCHAR(255) NOT NULL,
    invoice_number VARCHAR(120) NOT NULL,
    invoice_date DATE NOT NULL,
    taxable_value NUMERIC(20, 4) NOT NULL,
    tax_amount NUMERIC(20, 4) NOT NULL,
    matched_bill_id UUID REFERENCES bills(id) ON DELETE SET NULL,
    match_status VARCHAR(32) NOT NULL CHECK (
        match_status IN ('matched', 'amount_mismatch', 'missing_in_books')
    ),
    notes TEXT NOT NULL DEFAULT ''
);

CREATE TABLE india_einvoice_records (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    document_type VARCHAR(32) NOT NULL CHECK (document_type IN ('einvoice', 'eway_bill')),
    invoice_id UUID REFERENCES invoices(id) ON DELETE SET NULL,
    challan_id UUID REFERENCES delivery_challans(id) ON DELETE SET NULL,
    irn VARCHAR(128),
    ack_number VARCHAR(64),
    ack_date TIMESTAMPTZ,
    eway_bill_number VARCHAR(64),
    signed_qr_payload TEXT,
    payload_json JSONB NOT NULL,
    status VARCHAR(24) NOT NULL DEFAULT 'generated' CHECK (status IN ('generated', 'cancelled')),
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TRIGGER set_workflow_rules_updated_at BEFORE UPDATE ON workflow_rules FOR EACH ROW EXECUTE FUNCTION trigger_set_updated_at();
CREATE TRIGGER set_scheduled_reports_updated_at BEFORE UPDATE ON scheduled_reports FOR EACH ROW EXECUTE FUNCTION trigger_set_updated_at();

INSERT INTO permissions (code, module, description) VALUES
    ('workflow:read', 'workflows', 'View workflow automation rules, reminders, and scheduled reports'),
    ('workflow:manage', 'workflows', 'Create, run, and manage workflow automation rules and scheduled reports'),
    ('portal:manage', 'portals', 'Generate and revoke customer/vendor portal access links'),
    ('compliance_in:manage', 'taxation', 'Manage TDS deductions, GSTR-2B reconciliation, e-Invoice IRN, and e-Way Bill payloads')
ON CONFLICT (code) DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('super_admin', 'org_admin', 'finance_manager', 'accountant')
  AND p.code IN ('workflow:read', 'workflow:manage', 'portal:manage', 'compliance_in:manage')
ON CONFLICT DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('ar_officer', 'ap_officer')
  AND p.code IN ('workflow:read', 'portal:manage', 'compliance_in:manage')
ON CONFLICT DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('auditor', 'read_only')
  AND p.code IN ('workflow:read')
ON CONFLICT DO NOTHING;
