import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { MemoryRouter } from "react-router-dom";
import { I18nProvider } from "../hooks/useI18n";
import { AuthProvider } from "../hooks/useAuth";
import { ActiveOrgProvider } from "../hooks/useActiveOrg";
import { TaxationPage } from "./TaxationPage";
import { api, setStoredTokens } from "../services/api";

function renderTaxation() {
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
    permissions: ["organization:list", "tax:read", "tax:manage", "tax:file"],
    available_tenants: [],
  });
  vi.spyOn(api, "listOrganizations").mockResolvedValue({
    items: [
      {
        id: "o1",
        tenant_id: "t1",
        name: "Apex India Pvt Ltd",
        code: "APEX-IN",
        legal_name: "Apex India Pvt Ltd",
        tax_id: "27AABCA9281K1Z5",
        country_code: "IN",
        functional_currency: "INR",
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
  vi.spyOn(api, "listTaxRegimes").mockResolvedValue([]);
  vi.spyOn(api, "getOrgTaxProfile").mockResolvedValue({
    organization_id: "o1",
    organization_name: "Apex India Pvt Ltd",
    country_code: "IN",
    tax_id: "27AABCA9281K1Z5",
    currency_code: "INR",
    active_tax_codes: 2,
    regime_info: {
      country_code: "IN",
      country_name: "India",
      regime: "GST",
      tax_authority: "CBIC / GST Council",
      statutory_id_label: "GSTIN (15-digit)",
      return_form_name: "GSTR-3B / GSTR-1",
      compliance_disclaimer: "Configurable statutory workflows.",
      default_codes: [],
    },
  });
  vi.spyOn(api, "listTaxCodes").mockResolvedValue([
    {
      id: "tax-1",
      tenant_id: "t1",
      organization_id: "o1",
      code: "IN-GST-18",
      name: "GST 18% (Standard Services & Goods)",
      tax_type: "gst",
      country_code: "IN",
      applies_to: "both",
      is_reverse_charge: false,
      is_compound: false,
      hsn_sac_category: "SAC 9983",
      description: "9% CGST + 9% SGST",
      output_account_id: null,
      input_account_id: null,
      is_active: true,
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
      current_rate: "18.0000",
      current_components: [
        { code: "CGST", name: "Central GST", rate: "9.0000" },
        { code: "SGST", name: "State GST", rate: "9.0000" },
      ],
      current_effective_from: "2020-01-01",
    },
  ]);
  vi.spyOn(api, "listTaxReturns").mockResolvedValue([
    {
      id: "ret-1",
      tenant_id: "t1",
      organization_id: "o1",
      return_number: "TAX-2026-00001",
      country_code: "IN",
      regime: "GST",
      form_name: "GSTR-3B / GSTR-1",
      period_start: "2026-12-01",
      period_end: "2026-12-31",
      currency_code: "INR",
      status: "draft",
      taxable_sales_total: "10000.00",
      output_tax_total: "1800.00",
      taxable_purchases_total: "5000.00",
      input_tax_total: "600.00",
      reverse_charge_tax_total: "0.00",
      net_tax_payable: "1200.00",
      return_boxes: [
        { box_code: "3.1-CGST", label: "Output CGST Component", amount: "900.00", category: "tax_out" },
        { box_code: "6.1", label: "Net GST Payable", amount: "1200.00", category: "net" },
      ],
      settlement_journal_entry_id: null,
      notes: "Dec 2026 GSTR-3B",
      filed_at: null,
      paid_at: null,
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
    },
  ]);
  vi.spyOn(api, "getTaxSummary").mockResolvedValue({
    output_tax_total: "1800.00",
    input_tax_total: "600.00",
    net_tax_payable: "1200.00",
    active_codes_count: 1,
    filed_returns_count: 0,
  });

  const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={qc}>
      <I18nProvider>
        <AuthProvider>
          <ActiveOrgProvider>
            <MemoryRouter>
              <TaxationPage />
            </MemoryRouter>
          </ActiveOrgProvider>
        </AuthProvider>
      </I18nProvider>
    </QueryClientProvider>
  );
}

describe("TaxationPage", () => {
  it("renders country GST/VAT regime, returns, and tax codes tab", async () => {
    renderTaxation();

    await waitFor(() => {
      expect(screen.getByText("TAX-2026-00001")).toBeTruthy();
      expect(screen.getByText("GSTR-3B / GSTR-1")).toBeTruthy();
    });

    fireEvent.click(screen.getByText("Tax Codes & Rates"));

    await waitFor(() => {
      expect(screen.getByText("IN-GST-18")).toBeTruthy();
      expect(screen.getByText("GST 18% (Standard Services & Goods)")).toBeTruthy();
    });
  });
});
