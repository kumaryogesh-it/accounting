import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { MemoryRouter } from "react-router-dom";
import { I18nProvider } from "../hooks/useI18n";
import { AuthProvider } from "../hooks/useAuth";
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
    permissions: ["organization:list", "organization:create"],
    available_tenants: [],
  });
  vi.spyOn(api, "listCurrencies").mockResolvedValue([
    { code: "USD", name: "US Dollar", symbol: "$", decimal_places: 2, is_active: true },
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
    ],
    page: 1,
    per_page: 25,
    total: 1,
  });

  const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return render(
    <QueryClientProvider client={qc}>
      <I18nProvider>
        <AuthProvider>
          <MemoryRouter>
            <OrganizationsPage />
          </MemoryRouter>
        </AuthProvider>
      </I18nProvider>
    </QueryClientProvider>
  );
}

describe("OrganizationsPage", () => {
  it("lists organizations and allows opening the create form", async () => {
    renderOrgs();

    expect(await screen.findByText("Acme US")).toBeInTheDocument();
    expect(screen.getByText("ACME-US")).toBeInTheDocument();

    const newBtn = await screen.findByRole("button", { name: "New Organization" });
    fireEvent.click(newBtn);

    await waitFor(() => {
      expect(screen.getByText("Create New Organization")).toBeInTheDocument();
    });
  });
});
