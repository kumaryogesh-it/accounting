import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { MemoryRouter } from "react-router-dom";
import { I18nProvider } from "../hooks/useI18n";
import { AuthProvider } from "../hooks/useAuth";
import { ActiveOrgProvider } from "../hooks/useActiveOrg";
import { AccountsPayablePage } from "./AccountsPayablePage";
import { api, setStoredTokens } from "../services/api";

function renderAP() {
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
      "supplier:read",
      "supplier:manage",
      "bill:read",
      "bill:create",
      "account:read",
      "purchase_order:read",
      "purchase_order:manage",
      "credit_note:read",
      "credit_note:manage",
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
  vi.spyOn(api, "getApAging").mockResolvedValue({
    organization_id: "o1",
    functional_currency: "USD",
    as_of_date: "2026-12-31",
    summary: {
      current: "3360.00",
      days_1_30: "0.00",
      days_31_60: "0.00",
      days_61_90: "0.00",
      days_90_plus: "0.00",
      total: "3360.00",
    },
    parties: [
      {
        party_id: "s1",
        party_code: "SUP-LAW",
        party_name: "Meridian Counsel LLP",
        document_count: 1,
        buckets: {
          current: "3360.00",
          days_1_30: "0.00",
          days_31_60: "0.00",
          days_61_90: "0.00",
          days_90_plus: "0.00",
          total: "3360.00",
        },
      },
    ],
    documents: [],
  });
  vi.spyOn(api, "listSuppliers").mockResolvedValue({ items: [], page: 1, per_page: 25, total: 0 });
  vi.spyOn(api, "listBills").mockResolvedValue({ items: [], page: 1, per_page: 25, total: 0 });
  vi.spyOn(api, "listPurchaseOrders").mockResolvedValue({
    items: [
      {
        id: "po1",
        tenant_id: "t1",
        organization_id: "o1",
        supplier_id: "s1",
        supplier_name: "Meridian Counsel LLP",
        po_number: "PO-2026-00001",
        reference_number: null,
        issue_date: "2026-12-12",
        expected_date: "2026-12-28",
        currency_code: "USD",
        exchange_rate: "1.0",
        subtotal: "2000.00",
        tax_total: "0.00",
        total_amount: "2000.00",
        functional_total: "2000.00",
        status: "approved",
        notes: "",
        converted_bill_id: null,
        created_at: new Date().toISOString(),
        updated_at: new Date().toISOString(),
      },
    ],
    page: 1,
    per_page: 25,
    total: 1,
  });
  vi.spyOn(api, "listCreditNotes").mockResolvedValue({ items: [], page: 1, per_page: 25, total: 0 });
  vi.spyOn(api, "listAccounts").mockResolvedValue({ items: [], page: 1, per_page: 25, total: 0 });
  vi.spyOn(api, "listCurrencies").mockResolvedValue([
    { code: "USD", name: "US Dollar", symbol: "$", decimal_places: 2, is_active: true },
  ]);

  const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return render(
    <QueryClientProvider client={qc}>
      <I18nProvider>
        <AuthProvider>
          <ActiveOrgProvider>
            <MemoryRouter>
              <AccountsPayablePage />
            </MemoryRouter>
          </ActiveOrgProvider>
        </AuthProvider>
      </I18nProvider>
    </QueryClientProvider>
  );
}

describe("AccountsPayablePage", () => {
  it("renders dedicated AP KPI strip, tabs, and Aging view", async () => {
    renderAP();
    expect(await screen.findByText("Accounts Payable (AP)")).toBeInTheDocument();
    expect(await screen.findByText("3360.00 USD")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "AP Aging Report" }));
    expect(await screen.findByText("Meridian Counsel LLP")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Purchase Orders" }));
    expect(await screen.findByText("PO-2026-00001")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Vendor Credits" }));
    expect(await screen.findByText("New Vendor Credit")).toBeInTheDocument();
  });
});
