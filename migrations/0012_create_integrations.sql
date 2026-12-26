-- 0012_create_integrations.sql
-- Third-Party Accounting System Integrations (Xero, QuickBooks Online, DATEV, Zoho Books,
-- Sage Business Cloud, Exact Online): connection registry, encrypted OAuth2 credentials,
-- entity mappings, sync jobs/logs, explicit LLM/AI read & write permission gates, and RBAC.

CREATE TABLE integrations (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    provider VARCHAR(64) NOT NULL CHECK (provider IN (
        'quickbooks_online',
        'xero',
        'datev',
        'zoho_books',
        'sage',
        'exact_online'
    )),
    display_name VARCHAR(255) NOT NULL,
    environment VARCHAR(32) NOT NULL DEFAULT 'production' CHECK (environment IN ('production', 'sandbox', 'custom')),
    api_base_url TEXT,
    external_realm_id VARCHAR(255),
    status VARCHAR(32) NOT NULL DEFAULT 'disconnected' CHECK (status IN ('connected', 'disconnected', 'error', 'expired')),
    ai_read_enabled BOOLEAN NOT NULL DEFAULT FALSE,
    ai_write_enabled BOOLEAN NOT NULL DEFAULT FALSE,
    config JSONB NOT NULL DEFAULT '{}'::jsonb,
    last_sync_at TIMESTAMPTZ,
    last_error TEXT,
    created_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_integration_org_provider_name UNIQUE (organization_id, provider, display_name)
);

CREATE INDEX idx_integrations_tenant_org ON integrations (tenant_id, organization_id, provider, status);

CREATE TRIGGER set_integrations_updated_at
    BEFORE UPDATE ON integrations
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

CREATE TABLE integration_credentials (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    integration_id UUID NOT NULL UNIQUE REFERENCES integrations(id) ON DELETE CASCADE,
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    client_id TEXT,
    client_secret_enc TEXT,
    access_token_enc TEXT,
    refresh_token_enc TEXT,
    token_type VARCHAR(32) NOT NULL DEFAULT 'Bearer',
    expires_at TIMESTAMPTZ,
    scopes JSONB NOT NULL DEFAULT '[]'::jsonb,
    extra_headers JSONB NOT NULL DEFAULT '{}'::jsonb,
    oauth_state VARCHAR(255),
    code_verifier_enc TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_integration_credentials_org ON integration_credentials (tenant_id, organization_id);

CREATE TRIGGER set_integration_credentials_updated_at
    BEFORE UPDATE ON integration_credentials
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

CREATE TABLE integration_mappings (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    integration_id UUID NOT NULL REFERENCES integrations(id) ON DELETE CASCADE,
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    entity_type VARCHAR(64) NOT NULL CHECK (entity_type IN (
        'account',
        'customer',
        'supplier',
        'invoice',
        'bill',
        'journal',
        'payment',
        'tax_rate',
        'currency'
    )),
    local_entity_id UUID NOT NULL,
    external_entity_id VARCHAR(255) NOT NULL,
    external_code VARCHAR(255),
    external_name VARCHAR(255),
    sync_hash VARCHAR(128),
    metadata JSONB NOT NULL DEFAULT '{}'::jsonb,
    last_synced_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_integration_mapping_local UNIQUE (integration_id, entity_type, local_entity_id),
    CONSTRAINT uq_integration_mapping_external UNIQUE (integration_id, entity_type, external_entity_id)
);

CREATE INDEX idx_integration_mappings_lookup ON integration_mappings (integration_id, entity_type, external_entity_id);

CREATE TRIGGER set_integration_mappings_updated_at
    BEFORE UPDATE ON integration_mappings
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

CREATE TABLE integration_sync_jobs (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    integration_id UUID NOT NULL REFERENCES integrations(id) ON DELETE CASCADE,
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    direction VARCHAR(32) NOT NULL CHECK (direction IN ('import', 'export', 'bidirectional', 'remote_read', 'remote_write')),
    entity_types JSONB NOT NULL DEFAULT '[]'::jsonb,
    status VARCHAR(32) NOT NULL DEFAULT 'completed' CHECK (status IN ('queued', 'running', 'completed', 'partial', 'failed')),
    records_processed INTEGER NOT NULL DEFAULT 0,
    records_created INTEGER NOT NULL DEFAULT 0,
    records_updated INTEGER NOT NULL DEFAULT 0,
    records_failed INTEGER NOT NULL DEFAULT 0,
    triggered_by UUID REFERENCES users(id) ON DELETE SET NULL,
    source_interface VARCHAR(32) NOT NULL DEFAULT 'rest_api',
    summary JSONB NOT NULL DEFAULT '{}'::jsonb,
    started_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    completed_at TIMESTAMPTZ
);

CREATE INDEX idx_integration_sync_jobs_integration ON integration_sync_jobs (integration_id, started_at DESC);

CREATE TABLE integration_sync_logs (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    sync_job_id UUID REFERENCES integration_sync_jobs(id) ON DELETE CASCADE,
    integration_id UUID NOT NULL REFERENCES integrations(id) ON DELETE CASCADE,
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    level VARCHAR(16) NOT NULL CHECK (level IN ('info', 'warn', 'error')),
    entity_type VARCHAR(64),
    external_entity_id VARCHAR(255),
    local_entity_id UUID,
    message TEXT NOT NULL,
    details JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_integration_sync_logs_job ON integration_sync_logs (sync_job_id, created_at DESC);
CREATE INDEX idx_integration_sync_logs_integration ON integration_sync_logs (integration_id, created_at DESC);

-- Granular RBAC permissions for External Accounting Integrations & LLM Read/Write Governance
INSERT INTO permissions (code, module, description) VALUES
    ('integration:read', 'integrations', 'View connected external accounting integrations, mappings, sync history, and read remote accounting data'),
    ('integration:write', 'integrations', 'Write and push accounts, invoices, bills, and balanced journals to external accounting platforms'),
    ('integration:sync', 'integrations', 'Execute import, export, and bidirectional synchronization jobs with external accounting systems'),
    ('integration:manage', 'integrations', 'Connect/disconnect external accounting systems, configure OAuth credentials, mappings, and AI/LLM read/write permissions')
ON CONFLICT (code) DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('super_admin', 'org_admin')
  AND p.module = 'integrations'
ON CONFLICT DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('finance_manager', 'accountant')
  AND p.code IN ('integration:read', 'integration:write', 'integration:sync')
ON CONFLICT DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('auditor', 'ap_officer', 'ar_officer', 'read_only')
  AND p.code = 'integration:read'
ON CONFLICT DO NOTHING;
