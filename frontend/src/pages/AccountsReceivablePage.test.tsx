import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { MemoryRouter } from "react-router-dom";
import { I18nProvider } from "../hooks/useI18n";
import { AuthProvider } from "../hooks/useAuth";
import { ActiveOrgProvider } from "../hooks/useActiveOrg";
import { AccountsReceivablePage } from "./AccountsReceivablePage";
import { api, setStoredTokens } from "../services/api";

function renderAR() {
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
      "customer:read",
      "customer:manage",
      "invoice:read",
      "invoice:create",
      "account:read",
      "quote:read",
      "quote:manage",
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
  vi.spyOn(api, "getArAging").mockResolvedValue({
    organization_id: "o1",
    functional_currency: "USD",
    as_of_date: "2026-12-31",
    summary: {
      current: "5400.00",
      days_1_30: "300.00",
      days_31_60: "0.00",
      days_61_90: "0.00",
      days_90_plus: "0.00",
      total: "5700.00",
    },
    parties: [
      {
        party_id: "c1",
        party_code: "CUST-01",
        party_name: "Horizon Enterprise",
        document_count: 1,
        buckets: {
          current: "5400.00",
          days_1_30: "0.00",
          days_31_60: "0.00",
          days_61_90: "0.00",
          days_90_plus: "0.00",
          total: "5400.00",
        },
      },
    ],
    documents: [],
  });
  vi.spyOn(api, "listCustomers").mockResolvedValue({ items: [], page: 1, per_page: 25, total: 0 });
  vi.spyOn(api, "listInvoices").mockResolvedValue({ items: [], page: 1, per_page: 25, total: 0 });
  vi.spyOn(api, "listQuotes").mockResolvedValue({
    items: [
      {
        id: "q1",
        tenant_id: "t1",
        organization_id: "o1",
        customer_id: "c1",
        customer_name: "Horizon Enterprise",
        quote_number: "QUO-2026-00001",
        reference_number: null,
        issue_date: "2026-12-10",
        expiry_date: "2027-01-10",
        currency_code: "USD",
        exchange_rate: "1.0",
        subtotal: "1000.00",
        tax_total: "0.00",
        total_amount: "1000.00",
        functional_total: "1000.00",
        status: "accepted",
        notes: "",
        converted_invoice_id: null,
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
              <AccountsReceivablePage />
            </MemoryRouter>
          </ActiveOrgProvider>
        </AuthProvider>
      </I18nProvider>
    </QueryClientProvider>
  );
}

describe("AccountsReceivablePage", () => {
  it("renders dedicated AR KPI strip, tabs, and Aging view", async () => {
    renderAR();
    expect(await screen.findByText("Accounts Receivable (AR)")).toBeInTheDocument();
    expect(await screen.findByText("5700.00 USD")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "AR Aging Report" }));
    expect(await screen.findByText("Horizon Enterprise")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Quotes & Estimates" }));
    expect(await screen.findByText("QUO-2026-00001")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Credit Notes" }));
    expect(await screen.findByText("Sales Credit Notes")).toBeInTheDocument();
  });
});
