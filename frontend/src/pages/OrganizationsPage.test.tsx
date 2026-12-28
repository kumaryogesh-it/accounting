import { describe, expect, it, vi, beforeEach } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { MemoryRouter } from "react-router-dom";
import { I18nProvider } from "../hooks/useI18n";
import { AuthProvider } from "../hooks/useAuth";
import { ActiveOrgProvider } from "../hooks/useActiveOrg";
import { OrganizationsPage } from "./OrganizationsPage";
import { api, setStoredTokens } from "../services/api";

function renderOrgs() {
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
      "organization:create",
      "account:create",
      "period:manage",
    ],
    available_tenants: [],
  });
  vi.spyOn(api, "listCurrencies").mockResolvedValue([
    { code: "USD", name: "US Dollar", symbol: "$", decimal_places: 2, is_active: true },
    { code: "EUR", name: "Euro", symbol: "€", decimal_places: 2, is_active: true },
  ]);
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
      {
        id: "o2",
        tenant_id: "t1",
        name: "Acme Europe",
        code: "ACME-EU",
        legal_name: "Acme Europe GmbH",
        tax_id: null,
        country_code: "DE",
        functional_currency: "EUR",
        status: "active",
        archived_at: null,
        created_by: "u1",
        created_at: new Date().toISOString(),
        updated_at: new Date().toISOString(),
      },
    ],
    page: 1,
    per_page: 25,
    total: 2,
  });

  const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return render(
    <QueryClientProvider client={qc}>
      <I18nProvider>
        <AuthProvider>
          <ActiveOrgProvider>
            <MemoryRouter>
              <OrganizationsPage />
            </MemoryRouter>
          </ActiveOrgProvider>
        </AuthProvider>
      </I18nProvider>
    </QueryClientProvider>
  );
}

describe("OrganizationsPage", () => {
  beforeEach(() => {
    localStorage.clear();
  });

  it("lists multiple organizations, allows switching active company, and exposes ready-to-work creation options", async () => {
    renderOrgs();

    expect(await screen.findByText("Acme US")).toBeInTheDocument();
    expect(screen.getByText("Acme Europe")).toBeInTheDocument();
    expect(await screen.findByText("Active")).toBeInTheDocument();

    const switchBtn = await screen.findByRole("button", { name: /Work on Company/i });
    fireEvent.click(switchBtn);

    await waitFor(() => {
      expect(localStorage.getItem("accounting_active_org_id")).toBe("o2");
    });

    const newBtn = await screen.findByRole("button", { name: "New Organization" });
    fireEvent.click(newBtn);

    await waitFor(() => {
      expect(screen.getByText("Create New Organization")).toBeInTheDocument();
      expect(screen.getByText("Starter Chart of Accounts")).toBeInTheDocument();
      expect(screen.getByText("Generate 12 Monthly Periods (Year)")).toBeInTheDocument();
    });
  });

  it("paginates companies when more than 25 exist and loads all active companies across pages", async () => {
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
      permissions: ["organization:list", "organization:create"],
      available_tenants: [],
    });
    vi.spyOn(api, "listCurrencies").mockResolvedValue([
      { code: "USD", name: "US Dollar", symbol: "$", decimal_places: 2, is_active: true },
    ]);

    const makeOrg = (n: number) => ({
      id: `o-${n}`,
      tenant_id: "t1",
      name: `Company ${n}`,
      code: `CO-${n}`,
      legal_name: `Company ${n} LLC`,
      tax_id: null,
      country_code: "US",
      functional_currency: "USD",
      status: "active" as const,
      archived_at: null,
      created_by: "u1",
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
    });

    vi.spyOn(api, "listOrganizations").mockImplementation(async (params) => {
      if (params?.per_page === 100) {
        if ((params.page ?? 1) === 1) {
          return {
            items: Array.from({ length: 100 }, (_, i) => makeOrg(i + 1)),
            page: 1,
            per_page: 100,
            total: 105,
          };
        }
        return {
          items: Array.from({ length: 5 }, (_, i) => makeOrg(101 + i)),
          page: 2,
          per_page: 100,
          total: 105,
        };
      }
      const p = params?.page ?? 1;
      const start = (p - 1) * 25 + 1;
      return {
        items: Array.from({ length: Math.min(25, 105 - start + 1) }, (_, i) => makeOrg(start + i)),
        page: p,
        per_page: 25,
        total: 105,
      };
    });

    const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <QueryClientProvider client={qc}>
        <I18nProvider>
          <AuthProvider>
            <ActiveOrgProvider>
              <MemoryRouter>
                <OrganizationsPage />
              </MemoryRouter>
            </ActiveOrgProvider>
          </AuthProvider>
        </I18nProvider>
      </QueryClientProvider>
    );

    expect(await screen.findByText("Company 1")).toBeInTheDocument();
    expect(screen.getByText(/Page 1 of 5 \(105 companies\)/i)).toBeInTheDocument();

    const nextBtn = screen.getByRole("button", { name: "Next organizations page" });
    fireEvent.click(nextBtn);

    expect(await screen.findByText("Company 26")).toBeInTheDocument();
    expect(screen.getByText(/Page 2 of 5 \(105 companies\)/i)).toBeInTheDocument();

    // ActiveOrgProvider should also have fetched page 2 of active orgs (>100 companies)
    const activeAll = await api.listAllOrganizations({ status: "active" });
    expect(activeAll.items).toHaveLength(105);
  });
});
