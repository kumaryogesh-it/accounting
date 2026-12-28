import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { MemoryRouter, Route, Routes } from "react-router-dom";
import { AuthProvider } from "../hooks/useAuth";
import { OrganizationDetailPage } from "./OrganizationDetailPage";
import { api, setStoredTokens } from "../services/api";

describe("OrganizationDetailPage", () => {
  it("loads entity profile and settings and submits profile updates", async () => {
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
      permissions: ["organization:read", "organization:update", "organization:archive"],
      available_tenants: [],
    });

    vi.spyOn(api, "getOrganization").mockResolvedValue({
      id: "org-1",
      tenant_id: "t1",
      name: "Apex North America Inc.",
      code: "APEX-US",
      legal_name: "Apex North America Incorporated",
      tax_id: "EIN-94-3829104",
      country_code: "US",
      functional_currency: "USD",
      status: "active",
      archived_at: null,
      created_by: "u1",
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
      settings: {
        organization_id: "org-1",
        tenant_id: "t1",
        default_language: "en",
        timezone: "America/New_York",
        date_format: "YYYY-MM-DD",
        number_format: "1,234.56",
        fiscal_year_start_month: 1,
        accounting_basis: "accrual",
        accounting_framework: "us_gaap",
        require_journal_approval: true,
        extra_settings: {},
        created_at: new Date().toISOString(),
        updated_at: new Date().toISOString(),
      },
    });

    vi.spyOn(api, "listCurrencies").mockResolvedValue([
      { code: "USD", name: "US Dollar", symbol: "$", decimal_places: 2, is_active: true },
      { code: "INR", name: "Indian Rupee", symbol: "₹", decimal_places: 2, is_active: true },
    ]);

    const updateSpy = vi.spyOn(api, "updateOrganization").mockResolvedValue({
      id: "org-1",
      tenant_id: "t1",
      name: "Apex US Updated",
      code: "APEX-US",
      legal_name: "Apex North America Incorporated",
      tax_id: "EIN-94-3829104",
      country_code: "US",
      functional_currency: "USD",
      status: "active",
      archived_at: null,
      created_by: "u1",
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
    });

    const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <QueryClientProvider client={qc}>
        <AuthProvider>
          <MemoryRouter initialEntries={["/organizations/org-1"]}>
            <Routes>
              <Route path="/organizations/:id" element={<OrganizationDetailPage />} />
            </Routes>
          </MemoryRouter>
        </AuthProvider>
      </QueryClientProvider>
    );

    expect(await screen.findByText("Entity Profile")).toBeInTheDocument();
    const nameInput = screen.getByDisplayValue("Apex North America Inc.");
    fireEvent.change(nameInput, { target: { value: "Apex US Updated" } });
    fireEvent.click(screen.getByRole("button", { name: "Update Profile" }));

    await waitFor(() => {
      expect(updateSpy).toHaveBeenCalledWith("org-1", {
        name: "Apex US Updated",
        legal_name: "Apex North America Incorporated",
        tax_id: "EIN-94-3829104",
        country_code: "US",
      });
    });

    const baseSelect = screen.getByLabelText("Base Currency");
    fireEvent.change(baseSelect, { target: { value: "INR" } });
    fireEvent.click(screen.getByRole("button", { name: "Update Profile" }));

    await waitFor(() => {
      expect(updateSpy).toHaveBeenCalledWith("org-1", {
        name: "Apex US Updated",
        legal_name: "Apex North America Incorporated",
        tax_id: "EIN-94-3829104",
        country_code: "US",
        functional_currency: "INR",
      });
    });
  });
});
