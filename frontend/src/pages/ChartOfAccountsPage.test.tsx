import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { AuthProvider } from "../hooks/useAuth";
import { ActiveOrgProvider } from "../hooks/useActiveOrg";
import { ChartOfAccountsPage } from "./ChartOfAccountsPage";
import { api, setStoredTokens } from "../services/api";

describe("ChartOfAccountsPage", () => {
  it("lists accounts for the active organization", async () => {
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
      permissions: ["organization:list", "account:read", "account:create"],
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
      items: [
        {
          id: "a1",
          tenant_id: "t1",
          organization_id: "o1",
          parent_id: null,
          code: "1010",
          name: "Cash and Cash Equivalents",
          account_type: "assets",
          normal_balance: "debit",
          currency_code: null,
          tax_classification: null,
          reporting_classification: "current_assets",
          description: "",
          opening_balance: "0.0000",
          is_active: true,
          is_system: true,
          archived_at: null,
          created_at: new Date().toISOString(),
          updated_at: new Date().toISOString(),
        },
      ],
      page: 1,
      per_page: 100,
      total: 1,
    });

    const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <QueryClientProvider client={qc}>
        <AuthProvider>
          <ActiveOrgProvider>
            <ChartOfAccountsPage />
          </ActiveOrgProvider>
        </AuthProvider>
      </QueryClientProvider>
    );

    expect(await screen.findByText("Cash and Cash Equivalents")).toBeInTheDocument();
    expect(screen.getByText("1010")).toBeInTheDocument();
  });
});
