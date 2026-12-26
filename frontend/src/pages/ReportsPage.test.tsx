import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { MemoryRouter } from "react-router-dom";
import { I18nProvider } from "../hooks/useI18n";
import { AuthProvider } from "../hooks/useAuth";
import { ActiveOrgProvider } from "../hooks/useActiveOrg";
import { ReportsPage } from "./ReportsPage";
import { api, setStoredTokens } from "../services/api";

function renderReports() {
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
    permissions: ["organization:list", "report:read", "report:export", "ledger:read"],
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
  vi.spyOn(api, "listCurrencies").mockResolvedValue([
    { code: "USD", name: "US Dollar", symbol: "$", decimal_places: 2, is_active: true },
    { code: "EUR", name: "Euro", symbol: "€", decimal_places: 2, is_active: true },
  ]);
  vi.spyOn(api, "getProfitAndLoss").mockResolvedValue({
    organization_id: "o1",
    organization_name: "Acme US",
    currency_code: "USD",
    from_date: "2026-01-01",
    to_date: "2026-12-31",
    compare_from_date: null,
    compare_to_date: null,
    revenue_lines: [
      {
        account_id: "acc-rev",
        code: "4000",
        name: "Consulting Revenue",
        account_type: "revenue",
        reporting_classification: "operating_revenue",
        amount: "12000.00",
        comparative_amount: null,
        variance: null,
        percentage_of_revenue: "100.00",
      },
    ],
    cogs_lines: [],
    operating_expense_lines: [
      {
        account_id: "acc-exp",
        code: "6100",
        name: "Cloud Hosting",
        account_type: "expense",
        reporting_classification: "operating_expense",
        amount: "2500.00",
        comparative_amount: null,
        variance: null,
        percentage_of_revenue: "20.83",
      },
    ],
    other_income_lines: [],
    other_expense_lines: [],
    total_revenue: "12000.00",
    total_cogs: "0.00",
    gross_profit: "12000.00",
    gross_margin_percent: "100.00",
    total_operating_expenses: "2500.00",
    operating_income: "9500.00",
    total_other_income: "0.00",
    total_other_expenses: "0.00",
    net_profit: "9500.00",
    comparative_net_profit: null,
    net_margin_percent: "79.17",
  });
  vi.spyOn(api, "getBalanceSheet").mockResolvedValue({
    organization_id: "o1",
    organization_name: "Acme US",
    currency_code: "USD",
    as_of_date: "2026-12-31",
    comparative_as_of_date: null,
    current_assets: [
      {
        account_id: "acc-cash",
        code: "1000",
        name: "Operating Cash",
        account_type: "asset",
        reporting_classification: "current_asset",
        amount: "9500.00",
        comparative_amount: null,
        variance: null,
        percentage_of_revenue: null,
      },
    ],
    non_current_assets: [],
    current_liabilities: [],
    non_current_liabilities: [],
    equity_lines: [
      {
        account_id: null,
        code: "NET_INCOME",
        name: "Current Period Net Profit / (Loss)",
        account_type: "equity",
        reporting_classification: "current_year_earnings",
        amount: "9500.00",
        comparative_amount: null,
        variance: null,
        percentage_of_revenue: null,
      },
    ],
    total_current_assets: "9500.00",
    total_non_current_assets: "0.00",
    total_assets: "9500.00",
    total_current_liabilities: "0.00",
    total_non_current_liabilities: "0.00",
    total_liabilities: "0.00",
    current_period_earnings: "9500.00",
    total_equity: "9500.00",
    total_liabilities_and_equity: "9500.00",
    comparative_total_assets: null,
    is_balanced: true,
  });
  vi.spyOn(api, "getCashFlow").mockResolvedValue({
    organization_id: "o1",
    organization_name: "Acme US",
    currency_code: "USD",
    method: "indirect",
    from_date: "2026-01-01",
    to_date: "2026-12-31",
    operating_activities: [
      { label: "Net Profit / (Loss)", account_code: null, amount: "9500.00" },
    ],
    investing_activities: [],
    financing_activities: [],
    net_cash_from_operating: "9500.00",
    net_cash_from_investing: "0.00",
    net_cash_from_financing: "0.00",
    net_change_in_cash: "9500.00",
    opening_cash_balance: "0.00",
    closing_cash_balance: "9500.00",
    reconciles_to_cash: true,
  });
  vi.spyOn(api, "getLedgerActivity").mockResolvedValue({
    organization_id: "o1",
    organization_name: "Acme US",
    currency_code: "USD",
    from_date: "2026-01-01",
    to_date: "2026-12-31",
    active_ledger_count: 1,
    total_transaction_count: 2,
    total_debits: "12000.00",
    total_credits: "12000.00",
    accounts: [
      {
        account_id: "acc-rev",
        code: "4000",
        name: "Consulting Revenue",
        account_type: "revenue",
        normal_balance: "credit",
        opening_balance: "0.00",
        transaction_count: 2,
        journal_line_count: 2,
        debit_total: "0.00",
        credit_total: "12000.00",
        net_change: "12000.00",
        closing_balance: "12000.00",
        last_transaction_date: "2026-06-01",
      },
    ],
  });
  vi.spyOn(api, "listLedgerEntries").mockResolvedValue({
    items: [
      {
        line_id: "l1",
        journal_entry_id: "j1",
        journal_number: "JE-0001",
        posting_date: "2026-06-01",
        transaction_date: "2026-06-01",
        account_id: "acc-rev",
        account_code: "4000",
        account_name: "Consulting Revenue",
        account_type: "revenue",
        journal_description: "Retainer fee",
        line_description: "June retainer",
        currency_code: "USD",
        functional_debit: "0.00",
        functional_credit: "12000.00",
        journal_status: "posted",
        posted_at: new Date().toISOString(),
      },
    ],
    page: 1,
    per_page: 25,
    total: 1,
  });
  const exportSpy = vi.spyOn(api, "downloadReportExport").mockResolvedValue();

  const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={qc}>
      <I18nProvider>
        <AuthProvider>
          <ActiveOrgProvider>
            <MemoryRouter>
              <ReportsPage />
            </MemoryRouter>
          </ActiveOrgProvider>
        </AuthProvider>
      </I18nProvider>
    </QueryClientProvider>
  );
  return { exportSpy };
}

describe("ReportsPage", () => {
  it("renders Profit & Loss, switches to Balance Sheet & Cash Flow, drills down, and triggers PDF export", async () => {
    const { exportSpy } = renderReports();

    expect(await screen.findByText("Financial Reports")).toBeInTheDocument();
    expect(await screen.findByText("Consulting Revenue")).toBeInTheDocument();
    expect(screen.getAllByText("9500.00 USD").length).toBeGreaterThanOrEqual(2);

    fireEvent.click(screen.getByText("Consulting Revenue"));
    expect(await screen.findByText("JE-0001")).toBeInTheDocument();
    fireEvent.click(screen.getByLabelText("Close drill-down"));

    fireEvent.click(screen.getByRole("button", { name: "PDF" }));
    expect(exportSpy).toHaveBeenCalledWith(
      "o1",
      expect.objectContaining({ report: "profit_and_loss", format: "pdf" })
    );

    fireEvent.click(screen.getByRole("button", { name: "Balance Sheet" }));
    expect(await screen.findByText("Assets = Liabilities + Equity")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Cash Flow" }));
    expect(await screen.findByText("Operating Cash Flow")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Per-Ledger Activity" }));
    expect(await screen.findByText("Per-Ledger Transaction Volume & Balances")).toBeInTheDocument();
    expect((await screen.findAllByText("2 tx")).length).toBeGreaterThanOrEqual(1);
  });
});
