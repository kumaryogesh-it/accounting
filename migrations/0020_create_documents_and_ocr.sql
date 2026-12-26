-- 0020_create_documents_and_ocr.sql
-- Phase 6: Document Management, Object Storage Metadata, OCR Processing & Extraction-to-Bill Pipeline

CREATE TABLE documents (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    category VARCHAR(48) NOT NULL DEFAULT 'supplier_invoice' CHECK (
        category IN (
            'supplier_invoice',
            'purchase_receipt',
            'customer_invoice',
            'credit_note',
            'bank_statement',
            'other'
        )
    ),
    file_name VARCHAR(255) NOT NULL,
    mime_type VARCHAR(120) NOT NULL,
    file_size BIGINT NOT NULL CHECK (file_size > 0),
    sha256_hash CHAR(64) NOT NULL,
    storage_key TEXT NOT NULL,
    ocr_status VARCHAR(32) NOT NULL DEFAULT 'uploaded' CHECK (
        ocr_status IN ('uploaded', 'processing', 'extracted', 'reviewed', 'converted_to_bill', 'failed')
    ),
    ocr_engine VARCHAR(64),
    extracted_text TEXT,
    confidence_score NUMERIC(5, 4),
    duplicate_bill_id UUID REFERENCES bills(id) ON DELETE SET NULL,
    linked_bill_id UUID REFERENCES bills(id) ON DELETE SET NULL,
    error_message TEXT,
    uploaded_by UUID NOT NULL REFERENCES users(id),
    processed_at TIMESTAMPTZ,
    approved_by UUID REFERENCES users(id) ON DELETE SET NULL,
    approved_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE document_extractions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
    organization_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    document_id UUID NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    matched_supplier_id UUID REFERENCES suppliers(id) ON DELETE SET NULL,
    supplier_name TEXT,
    supplier_tax_id VARCHAR(120),
    invoice_number VARCHAR(120),
    issue_date DATE,
    due_date DATE,
    currency_code CHAR(3),
    subtotal NUMERIC(20, 4),
    tax_total NUMERIC(20, 4),
    total_amount NUMERIC(20, 4),
    line_items_json JSONB NOT NULL DEFAULT '[]'::jsonb,
    field_confidences JSONB NOT NULL DEFAULT '{}'::jsonb,
    validation_warnings JSONB NOT NULL DEFAULT '[]'::jsonb,
    raw_extracted_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    corrected_json JSONB,
    engine_version VARCHAR(64) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_doc_extraction_doc UNIQUE (document_id)
);

ALTER TABLE bills
    ADD COLUMN IF NOT EXISTS source_document_id UUID REFERENCES documents(id) ON DELETE SET NULL;

CREATE INDEX idx_documents_org_status ON documents (tenant_id, organization_id, ocr_status, created_at DESC);
CREATE INDEX idx_documents_sha ON documents (organization_id, sha256_hash);

CREATE TRIGGER set_documents_updated_at
    BEFORE UPDATE ON documents
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

CREATE TRIGGER set_document_extractions_updated_at
    BEFORE UPDATE ON document_extractions
    FOR EACH ROW
    EXECUTE FUNCTION trigger_set_updated_at();

INSERT INTO permissions (code, module, description) VALUES
    ('document:read', 'documents', 'View uploaded financial documents, OCR text, and extracted fields'),
    ('document:upload', 'documents', 'Upload invoices, receipts, and statements for OCR processing'),
    ('document:process', 'documents', 'Run OCR extraction and edit/correct extracted fields'),
    ('document:manage', 'documents', 'Convert extracted documents into draft bills and delete unposted documents')
ON CONFLICT (code) DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('super_admin', 'org_admin', 'finance_manager', 'accountant', 'ap_officer')
  AND p.code IN ('document:read', 'document:upload', 'document:process', 'document:manage')
ON CONFLICT DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug = 'ar_officer'
  AND p.code IN ('document:read', 'document:upload')
ON CONFLICT DO NOTHING;

INSERT INTO role_permissions (role_id, permission_id)
SELECT r.id, p.id
FROM roles r
CROSS JOIN permissions p
WHERE r.slug IN ('auditor', 'read_only')
  AND p.code = 'document:read'
ON CONFLICT DO NOTHING;
