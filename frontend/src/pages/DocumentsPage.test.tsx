import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { MemoryRouter } from "react-router-dom";
import { I18nProvider } from "../hooks/useI18n";
import { AuthProvider } from "../hooks/useAuth";
import { ActiveOrgProvider } from "../hooks/useActiveOrg";
import { DocumentsPage } from "./DocumentsPage";
import { api, setStoredTokens } from "../services/api";

describe("DocumentsPage", () => {
  it("renders OCR document inbox and lets reviewer inspect extracted bill fields", async () => {
    setStoredTokens("tok", "ref");
    vi.spyOn(api, "me").mockResolvedValue({
      user: {
        id: "u1",
        email: "admin@acme.com",
        full_name: "Admin",
        preferred_language: "en",
        is_active: true,
        is_super_admin: false,
        last_login_at: null,
        created_at: new Date().toISOString(),
      },
      tenant: {
        id: "t1",
        name: "Acme",
        slug: "acme",
        status: "active",
        plan: "standard",
        settings: {},
        created_at: new Date().toISOString(),
        updated_at: new Date().toISOString(),
      },
      permissions: [
        "organization:list",
        "document:read",
        "document:upload",
        "document:process",
        "document:manage",
        "supplier:read",
        "account:read",
      ],
      available_tenants: [],
    });
    vi.spyOn(api, "listOrganizations").mockResolvedValue({
      items: [
        {
          id: "o1",
          tenant_id: "t1",
          name: "Acme US",
          code: "ACME-US",
          legal_name: "Acme US Inc",
          tax_id: null,
          country_code: "US",
          functional_currency: "USD",
          status: "active",
          archived_at: null,
          created_by: "u1",
          created_at: new Date().toISOString(),
          updated_at: new Date().toISOString(),
        },
      ],
      page: 1,
      per_page: 25,
      total: 1,
    });
    vi.spyOn(api, "listDocuments").mockResolvedValue([
      {
        id: "doc1",
        tenant_id: "t1",
        organization_id: "o1",
        category: "supplier_invoice",
        file_name: "aws-dec-2026.pdf",
        mime_type: "application/pdf",
        file_size: 4096,
        sha256_hash: "abc",
        storage_key: "t1/o1/doc1_aws-dec-2026.pdf",
        ocr_status: "extracted",
        ocr_engine: "rust_pdf_text_v1",
        extracted_text: "Vendor: AWS Cloud\nInvoice #: AWS-99\nTotal Due: 450.00",
        confidence_score: "0.95",
        duplicate_bill_id: null,
        linked_bill_id: null,
        error_message: null,
        uploaded_by: "u1",
        processed_at: new Date().toISOString(),
        created_at: new Date().toISOString(),
        updated_at: new Date().toISOString(),
      },
    ]);
    vi.spyOn(api, "getDocument").mockResolvedValue({
      document: {
        id: "doc1",
        tenant_id: "t1",
        organization_id: "o1",
        category: "supplier_invoice",
        file_name: "aws-dec-2026.pdf",
        mime_type: "application/pdf",
        file_size: 4096,
        sha256_hash: "abc",
        storage_key: "t1/o1/doc1_aws-dec-2026.pdf",
        ocr_status: "extracted",
        ocr_engine: "rust_pdf_text_v1",
        extracted_text: "Vendor: AWS Cloud\nInvoice #: AWS-99\nTotal Due: 450.00",
        confidence_score: "0.95",
        duplicate_bill_id: null,
        linked_bill_id: null,
        error_message: null,
        uploaded_by: "u1",
        processed_at: new Date().toISOString(),
        created_at: new Date().toISOString(),
        updated_at: new Date().toISOString(),
      },
      extraction: {
        id: "ext1",
        tenant_id: "t1",
        organization_id: "o1",
        document_id: "doc1",
        matched_supplier_id: null,
        supplier_name: "AWS Cloud",
        supplier_tax_id: null,
        invoice_number: "AWS-99",
        issue_date: "2026-12-10",
        due_date: "2027-01-09",
        currency_code: "USD",
        subtotal: "450.00",
        tax_total: "0.00",
        total_amount: "450.00",
        line_items_json: [
          {
            description: "Cloud Compute",
            quantity: "1",
            unit_price: "450.00",
            tax_rate: "0",
            line_total: "450.00",
          },
        ],
        field_confidences: { total_amount: 0.91 },
        validation_warnings: [],
        engine_version: "rust_pdf_text_v1",
        created_at: new Date().toISOString(),
        updated_at: new Date().toISOString(),
      },
    });
    vi.spyOn(api, "listSuppliers").mockResolvedValue({ items: [], page: 1, per_page: 25, total: 0 });
    vi.spyOn(api, "listAccounts").mockResolvedValue({ items: [], page: 1, per_page: 25, total: 0 });

    const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <QueryClientProvider client={qc}>
        <I18nProvider>
          <AuthProvider>
            <ActiveOrgProvider>
              <MemoryRouter>
                <DocumentsPage />
              </MemoryRouter>
            </ActiveOrgProvider>
          </AuthProvider>
        </I18nProvider>
      </QueryClientProvider>
    );

    expect(await screen.findByText("Documents & Bill OCR Reader")).toBeInTheDocument();
    expect(await screen.findByText("aws-dec-2026.pdf")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Review & Push Bill" }));
    expect(await screen.findByDisplayValue("AWS-99")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Push Bill to AP (Draft)" })).toBeInTheDocument();
  });
});
