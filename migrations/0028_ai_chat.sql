-- 0028_ai_chat.sql
-- Adds OpenRouter AI assistant provider configurations, persistent chat sessions, messages, and RBAC permissions.

CREATE TABLE ai_provider_configs (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    provider VARCHAR(64) NOT NULL DEFAULT 'openrouter',
    default_model VARCHAR(128) NOT NULL DEFAULT 'openai/gpt-4o',
    api_key_encrypted TEXT,
    temperature NUMERIC(3, 2) NOT NULL DEFAULT 0.20,
    max_tokens INTEGER NOT NULL DEFAULT 2048,
    allow_tool_execution BOOLEAN NOT NULL DEFAULT TRUE,
    custom_system_prompt TEXT,
    updated_by UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_ai_provider_configs_org UNIQUE (tenant_id, organization_id),
    CONSTRAINT chk_ai_temperature CHECK (temperature >= 0.0 AND temperature <= 2.0),
    CONSTRAINT chk_ai_max_tokens CHECK (max_tokens >= 128 AND max_tokens <= 32768)
);

CREATE TABLE ai_chat_sessions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    title VARCHAR(255) NOT NULL DEFAULT 'New Financial Chat',
    model VARCHAR(128) NOT NULL DEFAULT 'openai/gpt-4o',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_ai_chat_sessions_org_user ON ai_chat_sessions (tenant_id, organization_id, user_id, updated_at DESC);

CREATE TABLE ai_chat_messages (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    session_id UUID NOT NULL REFERENCES ai_chat_sessions(id) ON DELETE CASCADE,
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    role VARCHAR(32) NOT NULL CHECK (role IN ('system', 'user', 'assistant', 'tool')),
    content TEXT NOT NULL DEFAULT '',
    tool_calls JSONB,
    tool_call_id VARCHAR(128),
    tool_name VARCHAR(128),
    actions_executed JSONB NOT NULL DEFAULT '[]'::jsonb,
    token_usage JSONB,
    model VARCHAR(128),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_ai_chat_messages_session ON ai_chat_messages (session_id, created_at ASC);

CREATE TRIGGER trg_ai_provider_configs_updated_at
    BEFORE UPDATE ON ai_provider_configs
    FOR EACH ROW EXECUTE FUNCTION trigger_set_updated_at();

CREATE TRIGGER trg_ai_chat_sessions_updated_at
    BEFORE UPDATE ON ai_chat_sessions
    FOR EACH ROW EXECUTE FUNCTION trigger_set_updated_at();

INSERT INTO permissions (code, module, description) VALUES
    ('ai:chat', 'ai_chat', 'Chat with the AI financial assistant and inspect authorized accounting data'),
    ('ai:manage', 'ai_chat', 'Configure organization OpenRouter AI models, credentials, and execution policies')
ON CONFLICT (code) DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('super_admin', 'org_admin', 'finance_manager')
  AND p.module = 'ai_chat'
ON CONFLICT DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('accountant', 'ap_officer', 'ar_officer', 'auditor', 'read_only')
  AND p.code = 'ai:chat'
ON CONFLICT DO NOTHING;
