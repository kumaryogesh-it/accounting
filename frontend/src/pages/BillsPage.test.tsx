import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { MemoryRouter } from "react-router-dom";
import { I18nProvider } from "../hooks/useI18n";
import { AuthProvider } from "../hooks/useAuth";
import { ActiveOrgProvider } from "../hooks/useActiveOrg";
import { BillsPage } from "./BillsPage";
import { api, setStoredTokens } from "../services/api";

function renderBills() {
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
      "bill:approve",
      "bill:pay",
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
  vi.spyOn(api, "listSuppliers").mockResolvedValue({
    items: [
      {
        id: "s1",
        tenant_id: "t1",
        organization_id: "o1",
        code: "SUP-01",
        name: "Cloud Infra Corp",
        legal_name: null,
        email: "ap@cloudinfra.io",
        phone: null,
        tax_id: null,
        billing_address: "",
        currency_code: "USD",
        payment_terms_days: 30,
        payable_account_id: null,
        default_expense_account_id: null,
        notes: "",
        is_active: true,
        created_by: "u1",
        created_at: new Date().toISOString(),
        updated_at: new Date().toISOString(),
      },
    ],
    page: 1,
    per_page: 25,
    total: 1,
  });
  vi.spyOn(api, "listBills").mockResolvedValue({
    items: [
      {
        id: "b1",
        tenant_id: "t1",
        organization_id: "o1",
        supplier_id: "s1",
        supplier_name: "Cloud Infra Corp",
        bill_number: "BILL-2026-00001",
        supplier_invoice_number: "CI-900",
        issue_date: "2026-12-10",
        due_date: "2027-01-09",
        currency_code: "USD",
        exchange_rate: "1.0000000000",
        subtotal: "600.0000",
        tax_total: "0.0000",
        total_amount: "600.0000",
        amount_paid: "0.0000",
        functional_total: "600.0000",
        status: "draft",
        notes: "",
        payable_account_id: null,
        journal_entry_id: null,
        created_by: "u1",
        approved_by: null,
        approved_at: null,
        cancelled_at: null,
        created_at: new Date().toISOString(),
        updated_at: new Date().toISOString(),
      },
    ],
    page: 1,
    per_page: 25,
    total: 1,
  });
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
              <BillsPage />
            </MemoryRouter>
          </ActiveOrgProvider>
        </AuthProvider>
      </I18nProvider>
    </QueryClientProvider>
  );
}

describe("BillsPage", () => {
  it("renders supplier bills and bill/supplier creation controls", async () => {
    renderBills();
    expect(await screen.findByText("BILL-2026-00001")).toBeInTheDocument();
    expect(screen.getByText("Cloud Infra Corp")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Enter Bill" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "New Supplier" })).toBeInTheDocument();
  });
});
