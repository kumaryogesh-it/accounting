-- 0011_add_reporting_permissions.sql
-- Adds dedicated RBAC permissions for centralized financial statements and report exports.

INSERT INTO permissions (code, module, description) VALUES
    ('report:read', 'reporting', 'View Profit & Loss, Balance Sheet, Cash Flow, and Aging financial statements'),
    ('report:export', 'reporting', 'Export financial statements to PDF, Excel XLSX, CSV, and JSON')
ON CONFLICT (code) DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('super_admin', 'org_admin', 'finance_manager', 'accountant', 'auditor')
  AND p.module = 'reporting'
ON CONFLICT DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('ap_officer', 'ar_officer', 'read_only')
  AND p.code = 'report:read'
ON CONFLICT DO NOTHING;
