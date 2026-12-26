-- 0005_create_audit_logs.sql
-- Immutable audit trail across web, REST API, and MCP interfaces.

CREATE TABLE audit_logs (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID REFERENCES organizations(id) ON DELETE SET NULL,
    user_id UUID REFERENCES users(id) ON DELETE SET NULL,
    action VARCHAR(128) NOT NULL,
    resource_type VARCHAR(64) NOT NULL,
    resource_id UUID,
    previous_values JSONB,
    new_values JSONB,
    source_interface VARCHAR(32) NOT NULL CHECK (source_interface IN ('web', 'rest_api', 'mcp_http', 'mcp_stdio', 'worker', 'system')),
    mcp_client_name VARCHAR(128),
    mcp_token_id UUID REFERENCES mcp_tokens(id) ON DELETE SET NULL,
    ip_address VARCHAR(64),
    request_id VARCHAR(128),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_audit_logs_tenant_created ON audit_logs (tenant_id, created_at DESC);
CREATE INDEX idx_audit_logs_org_created ON audit_logs (organization_id, created_at DESC);
CREATE INDEX idx_audit_logs_resource ON audit_logs (resource_type, resource_id);

-- Enforce immutability at the database level
CREATE TRIGGER prevent_audit_log_update
    BEFORE UPDATE ON audit_logs
    FOR EACH ROW
    EXECUTE FUNCTION trigger_prevent_mutation();

CREATE TRIGGER prevent_audit_log_delete
    BEFORE DELETE ON audit_logs
    FOR EACH ROW
    EXECUTE FUNCTION trigger_prevent_mutation();
