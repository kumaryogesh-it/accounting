import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { MemoryRouter } from "react-router-dom";
import { I18nProvider } from "../hooks/useI18n";
import { AuthProvider } from "../hooks/useAuth";
import { ActiveOrgProvider } from "../hooks/useActiveOrg";
import { DashboardPage } from "./DashboardPage";
import { api, setStoredTokens } from "../services/api";

describe("DashboardPage", () => {
  it("renders KPI strip, trial balance badge, financial charts, and recent audit activity", async () => {
    setStoredTokens("tok", "ref");
    vi.spyOn(api, "me").mockResolvedValue({
      user: {
        id: "u1",
        email: "admin@apexglobal.io",
        full_name: "Elena Vance",
        preferred_language: "en",
        is_active: true,
        is_super_admin: false,
        last_login_at: null,
        created_at: new Date().toISOString(),
      },
      tenant: {
        id: "t1",
        name: "Apex Global",
        slug: "apex-global",
        status: "active",
        plan: "enterprise",
        settings: {},
        created_at: new Date().toISOString(),
        updated_at: new Date().toISOString(),
      },
      permissions: [
        "organization:list",
        "organization:create",
        "ledger:read",
        "report:read",
        "invoice:read",
        "bill:read",
        "mcp_token:read",
        "audit:read",
      ],
      available_tenants: [],
    });
    vi.spyOn(api, "listOrganizations").mockResolvedValue({
      items: [
        {
          id: "o1",
          tenant_id: "t1",
          name: "Apex North America",
          code: "APEX-US",
          legal_name: "Apex NA Inc.",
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
    vi.spyOn(api, "getAccountingSummary").mockResolvedValue({
      organization_id: "o1",
      currency_code: "USD",
      posted_journal_count: 8,
      draft_journal_count: 1,
      total_assets: "250000.00",
      total_liabilities: "40000.00",
      total_equity: "210000.00",
      total_revenue: "95000.00",
      total_expenses: "42000.00",
      net_profit: "53000.00",
      trial_balance_balanced: true,
    });
    vi.spyOn(api, "getProfitAndLoss").mockResolvedValue({
      organization_id: "o1",
      organization_name: "Apex North America",
      from_date: "2026-01-01",
      to_date: "2026-12-31",
      compare_from_date: null,
      compare_to_date: null,
      currency_code: "USD",
      revenue_lines: [],
      cogs_lines: [],
      operating_expense_lines: [],
      other_income_lines: [],
      other_expense_lines: [],
      total_revenue: "95000.00",
      total_cogs: "0.00",
      gross_profit: "95000.00",
      gross_margin_percent: "100.00",
      total_other_income: "0.00",
      total_operating_expenses: "42000.00",
      operating_income: "53000.00",
      total_other_expenses: "0.00",
      net_profit: "53000.00",
      net_margin_percent: "55.79",
      comparative_net_profit: null,
    });
    vi.spyOn(api, "getCashFlow").mockResolvedValue({
      organization_id: "o1",
      organization_name: "Apex North America",
      from_date: "2026-01-01",
      to_date: "2026-12-31",
      currency_code: "USD",
      method: "indirect",
      opening_cash_balance: "10000.00",
      operating_activities: [],
      net_cash_from_operating: "53000.00",
      investing_activities: [],
      net_cash_from_investing: "0.00",
      financing_activities: [],
      net_cash_from_financing: "150000.00",
      net_change_in_cash: "203000.00",
      closing_cash_balance: "213000.00",
      reconciles_to_cash: true,
    });
    vi.spyOn(api, "getArAging").mockResolvedValue({
      organization_id: "o1",
      functional_currency: "USD",
      as_of_date: "2026-12-31",
      summary: {
        current: "12000.00",
        days_1_30: "0.00",
        days_31_60: "0.00",
        days_61_90: "0.00",
        days_90_plus: "0.00",
        total: "12000.00",
      },
      parties: [],
      documents: [],
    });
    vi.spyOn(api, "getApAging").mockResolvedValue({
      organization_id: "o1",
      functional_currency: "USD",
      as_of_date: "2026-12-31",
      summary: {
        current: "4500.00",
        days_1_30: "0.00",
        days_31_60: "0.00",
        days_61_90: "0.00",
        days_90_plus: "0.00",
        total: "4500.00",
      },
      parties: [],
      documents: [],
    });
    vi.spyOn(api, "listMcpTokens").mockResolvedValue([]);
    vi.spyOn(api, "listAuditLogs").mockResolvedValue({
      items: [
        {
          id: "aud-1",
          tenant_id: "t1",
          organization_id: "o1",
          user_id: "u1",
          mcp_token_id: null,
          mcp_client_name: null,
          action: "journal_entry.posted",
          resource_type: "journal_entry",
          resource_id: "j1",
          previous_values: null,
          new_values: {},
          source_interface: "web",
          created_at: new Date().toISOString(),
        },
      ],
      page: 1,
      per_page: 25,
      total: 1,
    });

    const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <QueryClientProvider client={qc}>
        <I18nProvider>
          <AuthProvider>
            <ActiveOrgProvider>
              <MemoryRouter>
                <DashboardPage />
              </MemoryRouter>
            </ActiveOrgProvider>
          </AuthProvider>
        </I18nProvider>
      </QueryClientProvider>
    );

    expect(await screen.findByText("Double-Entry Trial Balance Verified")).toBeInTheDocument();
    expect(screen.getByText("95000.00 USD")).toBeInTheDocument();
    expect(screen.getByText("53000.00 USD")).toBeInTheDocument();
    expect(screen.getByText("Margin 55.79%")).toBeInTheDocument();
    expect(await screen.findByText("journal_entry.posted")).toBeInTheDocument();
  });
});
