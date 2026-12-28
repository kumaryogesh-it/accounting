-- 0027_shared_demo_company.sql
-- Ensures the canonical shared Demo Sandbox workspace exists and assigns all users to it.

INSERT INTO tenants (name, slug, status, plan)
VALUES ('Demo Sandbox', 'demo-sandbox', 'active', 'standard')
ON CONFLICT (slug) DO NOTHING;

INSERT INTO tenant_users (tenant_id, user_id, role_id, status)
SELECT t.id, u.id, '00000000-0000-0000-0000-000000000002'::uuid, 'active'
FROM tenants t
CROSS JOIN users u
WHERE t.slug = 'demo-sandbox'
  AND u.is_active = TRUE
ON CONFLICT (tenant_id, user_id) DO NOTHING;
