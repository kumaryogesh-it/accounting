import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { I18nProvider } from "../hooks/useI18n";
import { AuthProvider } from "../hooks/useAuth";
import { ActiveOrgProvider } from "../hooks/useActiveOrg";
import { CurrenciesPage } from "./CurrenciesPage";
import { api, setStoredTokens } from "../services/api";

describe("CurrenciesPage", () => {
  it("displays exchange rates and runs backend currency conversion", async () => {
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
      permissions: ["organization:list", "organization:update", "currency:read", "currency:manage"],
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
    vi.spyOn(api, "listCurrencies").mockResolvedValue([
      { code: "USD", name: "US Dollar", symbol: "$", decimal_places: 2, is_active: true },
      { code: "EUR", name: "Euro", symbol: "€", decimal_places: 2, is_active: true },
    ]);
    vi.spyOn(api, "listExchangeRates").mockResolvedValue([
      {
        id: "r1",
        tenant_id: "t1",
        organization_id: "o1",
        from_currency: "EUR",
        to_currency: "USD",
        rate: "1.0850000000",
        effective_date: "2026-12-01",
        rate_type: "monthly",
        source: "ecb",
        created_by: "u1",
        created_at: new Date().toISOString(),
      },
    ]);
    vi.spyOn(api, "listRevaluations").mockResolvedValue([]);
    const updateOrgSpy = vi.spyOn(api, "updateOrganization").mockResolvedValue({
      id: "o1",
      tenant_id: "t1",
      name: "Apex US",
      code: "APEX-US",
      legal_name: "Apex US Inc",
      tax_id: null,
      country_code: "US",
      functional_currency: "EUR",
      status: "active",
      archived_at: null,
      created_by: "u1",
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
    });
    const convSpy = vi.spyOn(api, "convertCurrency").mockResolvedValue({
      original_amount: "1000.00",
      from_currency: "EUR",
      converted_amount: "1085.00",
      to_currency: "USD",
      rate_used: "1.0850000000",
      effective_date: "2026-12-01",
      source: "ecb",
    });

    const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <QueryClientProvider client={qc}>
        <I18nProvider>
          <AuthProvider>
            <ActiveOrgProvider>
              <CurrenciesPage />
            </ActiveOrgProvider>
          </AuthProvider>
        </I18nProvider>
      </QueryClientProvider>
    );

    expect(await screen.findByText("1.0850000000")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Convert" }));

    await waitFor(() => {
      expect(convSpy).toHaveBeenCalled();
      expect(screen.getByText("1085.00 USD")).toBeInTheDocument();
    });

    const baseSelect = screen.getByLabelText("Base Currency");
    fireEvent.change(baseSelect, { target: { value: "EUR" } });
    fireEvent.click(screen.getByRole("button", { name: "Update Base Currency" }));

    await waitFor(() => {
      expect(updateOrgSpy).toHaveBeenCalledWith("o1", { functional_currency: "EUR" });
    });
  });
});
