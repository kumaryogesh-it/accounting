import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { MemoryRouter } from "react-router-dom";
import { I18nProvider } from "../hooks/useI18n";
import { AuthProvider } from "../hooks/useAuth";
import { ActiveOrgProvider } from "../hooks/useActiveOrg";
import { BankingPage } from "./BankingPage";
import { api, setStoredTokens } from "../services/api";

function renderBanking() {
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
      "banking:read",
      "banking:manage",
      "account:read",
      "journal:post",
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
  vi.spyOn(api, "listBankAccounts").mockResolvedValue([
    {
      id: "ba1",
      tenant_id: "t1",
      organization_id: "o1",
      account_name: "Operating Checking",
      account_code: "BANK-CHK",
      bank_name: "Mercury",
      account_number_last4: "4821",
      currency_code: "USD",
      gl_account_id: "a1",
      gl_account_code: "1010",
      gl_account_name: "Cash and Cash Equivalents",
      opening_balance: "0.0000",
      is_active: true,
      created_by: "u1",
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
    },
  ]);
  vi.spyOn(api, "listBankTransactions").mockResolvedValue({
    items: [],
    page: 1,
    per_page: 25,
    total: 0,
  });
  vi.spyOn(api, "listBankReconciliations").mockResolvedValue([
    {
      id: "rec1",
      tenant_id: "t1",
      organization_id: "o1",
      bank_account_id: "ba1",
      statement_start_date: "2026-12-01",
      statement_end_date: "2026-12-31",
      opening_balance: "0.0000",
      statement_ending_balance: "5000.0000",
      cleared_balance: "5000.0000",
      difference: "0.0000",
      status: "in_progress",
      notes: "",
      started_by: "u1",
      completed_by: null,
      completed_at: null,
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
    },
  ]);
  vi.spyOn(api, "getBankReconciliation").mockResolvedValue({
    id: "rec1",
    tenant_id: "t1",
    organization_id: "o1",
    bank_account_id: "ba1",
    statement_start_date: "2026-12-01",
    statement_end_date: "2026-12-31",
    opening_balance: "0.0000",
    statement_ending_balance: "5000.0000",
    cleared_balance: "5000.0000",
    difference: "0.0000",
    status: "in_progress",
    notes: "",
    started_by: "u1",
    completed_by: null,
    completed_at: null,
    created_at: new Date().toISOString(),
    updated_at: new Date().toISOString(),
    bank_account: {
      id: "ba1",
      tenant_id: "t1",
      organization_id: "o1",
      account_name: "Operating Checking",
      account_code: "BANK-CHK",
      bank_name: "Mercury",
      account_number_last4: "4821",
      currency_code: "USD",
      gl_account_id: "a1",
      gl_account_code: "1010",
      gl_account_name: "Cash and Cash Equivalents",
      opening_balance: "0.0000",
      is_active: true,
      created_by: "u1",
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
    },
    matches: [],
    unmatched_bank_transactions: [],
    unreconciled_gl_lines: [],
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
              <BankingPage />
            </MemoryRouter>
          </ActiveOrgProvider>
        </AuthProvider>
      </I18nProvider>
    </QueryClientProvider>
  );
}

describe("BankingPage", () => {
  it("renders bank account selector, reconciliation metrics, and action buttons", async () => {
    renderBanking();
    expect(await screen.findByText(/BANK-CHK — Operating Checking/)).toBeInTheDocument();
    expect(await screen.findByText("Cleared Balance")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Auto-Match Exact Items" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Complete Reconciliation" })).toBeInTheDocument();
  });
});
