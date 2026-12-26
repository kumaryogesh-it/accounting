import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { AuthProvider } from "../hooks/useAuth";
import { ActiveOrgProvider } from "../hooks/useActiveOrg";
import { LedgerPage } from "./LedgerPage";
import { api, setStoredTokens } from "../services/api";

describe("LedgerPage", () => {
  it("renders a balanced Trial Balance report", async () => {
    setStoredTokens("tok", "ref");
    vi.spyOn(api, "me").mockResolvedValue({
      user: {
        id: "u1",
        email: "admin@apexglobal.io",
        full_name: "Elena",
        preferred_language: "en",
        is_active: true,
        is_super_admin: false,
        last_login_at: null,
        created_at: new Date().toISOString(),
      },
      tenant: {
        id: "t1",
        name: "Apex",
        slug: "apex",
        status: "active",
        plan: "standard",
        settings: {},
        created_at: new Date().toISOString(),
        updated_at: new Date().toISOString(),
      },
      permissions: ["organization:list", "ledger:read"],
      available_tenants: [],
    });
    vi.spyOn(api, "listOrganizations").mockResolvedValue({
      items: [
        {
          id: "o1",
          tenant_id: "t1",
          name: "Apex US",
          code: "APEX-US",
          legal_name: "Apex US Inc",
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
    vi.spyOn(api, "listAccounts").mockResolvedValue({
      items: [],
      page: 1,
      per_page: 100,
      total: 0,
    });
    vi.spyOn(api, "getTrialBalance").mockResolvedValue({
      organization_id: "o1",
      as_of_date: null,
      lines: [
        {
          account_id: "a1",
          code: "1010",
          name: "Cash",
          account_type: "assets",
          normal_balance: "debit",
          debit_total: "250000.0000",
          credit_total: "0.0000",
          ending_debit: "250000.0000",
          ending_credit: "0.0000",
        },
        {
          account_id: "a2",
          code: "3010",
          name: "Common Stock",
          account_type: "equity",
          normal_balance: "credit",
          debit_total: "0.0000",
          credit_total: "250000.0000",
          ending_debit: "0.0000",
          ending_credit: "250000.0000",
        },
      ],
      total_debits: "250000.0000",
      total_credits: "250000.0000",
      total_ending_debits: "250000.0000",
      total_ending_credits: "250000.0000",
      is_balanced: true,
    });

    const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <QueryClientProvider client={qc}>
        <AuthProvider>
          <ActiveOrgProvider>
            <LedgerPage />
          </ActiveOrgProvider>
        </AuthProvider>
      </QueryClientProvider>
    );

    expect(await screen.findByText("Debits = Credits (Balanced)")).toBeInTheDocument();
    expect(screen.getByText("Common Stock")).toBeInTheDocument();
  });
});
