-- 0029_ai_chat_attachments.sql
-- Links uploaded/OCR-processed financial documents to AI Assistant chat sessions and messages.

CREATE TABLE ai_chat_attachments (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    session_id UUID NOT NULL REFERENCES ai_chat_sessions(id) ON DELETE CASCADE,
    message_id UUID NOT NULL REFERENCES ai_chat_messages(id) ON DELETE CASCADE,
    document_id UUID NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_ai_chat_attachment_msg_doc UNIQUE (message_id, document_id)
);

CREATE INDEX idx_ai_chat_attachments_session
    ON ai_chat_attachments (session_id, created_at ASC);

CREATE INDEX idx_ai_chat_attachments_document
    ON ai_chat_attachments (document_id);
