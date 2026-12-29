import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { MemoryRouter } from "react-router-dom";
import { I18nProvider } from "../hooks/useI18n";
import { AuthProvider } from "../hooks/useAuth";
import { ActiveOrgProvider } from "../hooks/useActiveOrg";
import { AssetsPage } from "./AssetsPage";
import { api, setStoredTokens } from "../services/api";

describe("AssetsPage", () => {
  it("renders fixed asset register, KPI cards, and depreciation trigger", async () => {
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
      permissions: ["organization:list", "asset:read", "asset:manage", "account:read"],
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
    vi.spyOn(api, "listFixedAssets").mockResolvedValue([
      {
        id: "fa1",
        tenant_id: "t1",
        organization_id: "o1",
        asset_code: "FA-2026-01",
        name: "Enterprise Compute Cluster",
        category: "IT Hardware",
        purchase_date: "2026-12-01",
        in_service_date: "2026-12-01",
        purchase_cost: "18000.00",
        salvage_value: "0.00",
        useful_life_months: 36,
        depreciation_method: "straight_line",
        accumulated_depreciation: "500.00",
        net_book_value: "17500.00",
        asset_account_id: "a1",
        depreciation_expense_account_id: "a2",
        accumulated_depreciation_account_id: "a3",
        status: "active",
        disposal_date: null,
        disposal_proceeds: null,
        last_depreciation_date: "2026-12-31",
        created_at: new Date().toISOString(),
        updated_at: new Date().toISOString(),
      },
    ]);
    vi.spyOn(api, "listAccounts").mockResolvedValue({ items: [], page: 1, per_page: 25, total: 0 });
    vi.spyOn(api, "getFixedAssetsSummary").mockResolvedValue({
      total_assets_count: 1,
      active_assets_count: 1,
      total_purchase_cost: "18000.00",
      total_accumulated_depreciation: "500.00",
      total_net_book_value: "17500.00",
    });

    const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <QueryClientProvider client={qc}>
        <I18nProvider>
          <AuthProvider>
            <ActiveOrgProvider>
              <MemoryRouter>
                <AssetsPage />
              </MemoryRouter>
            </ActiveOrgProvider>
          </AuthProvider>
        </I18nProvider>
      </QueryClientProvider>
    );

    expect(await screen.findByText("Fixed Assets & Depreciation")).toBeInTheDocument();
    expect(await screen.findByText("FA-2026-01")).toBeInTheDocument();
    expect(screen.getByText("17500.00 USD")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Run Depreciation" })).toBeInTheDocument();
  });
});
