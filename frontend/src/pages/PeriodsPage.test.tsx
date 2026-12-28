import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { MemoryRouter } from "react-router-dom";
import { AuthProvider } from "../hooks/useAuth";
import { ActiveOrgProvider } from "../hooks/useActiveOrg";
import { PeriodsPage } from "./PeriodsPage";
import { api, setStoredTokens } from "../services/api";

describe("PeriodsPage", () => {
  it("lists accounting periods, generates fiscal year, and triggers lock/close/reopen controls", async () => {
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
      permissions: [
        "organization:list",
        "period:read",
        "period:manage",
        "period:close",
        "period:reopen",
      ],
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

    const pOpen = {
      id: "p1",
      tenant_id: "t1",
      organization_id: "o1",
      name: "January 2026",
      fiscal_year: 2026,
      period_number: 1,
      period_type: "monthly" as const,
      start_date: "2026-01-01",
      end_date: "2026-01-31",
      status: "open" as const,
      closed_by: null,
      closed_at: null,
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
    };
    const pLocked = {
      ...pOpen,
      id: "p2",
      name: "February 2026",
      period_number: 2,
      start_date: "2026-02-01",
      end_date: "2026-02-28",
      status: "locked" as const,
    };

    vi.spyOn(api, "listPeriods").mockResolvedValue([pOpen, pLocked]);
    const genSpy = vi.spyOn(api, "generateFiscalYear").mockResolvedValue([pOpen, pLocked]);
    const lockSpy = vi.spyOn(api, "lockPeriod").mockResolvedValue({ ...pOpen, status: "locked" });
    const reopenSpy = vi.spyOn(api, "reopenPeriod").mockResolvedValue({ ...pLocked, status: "open" });

    const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <QueryClientProvider client={qc}>
        <AuthProvider>
          <ActiveOrgProvider>
            <MemoryRouter>
              <PeriodsPage />
            </MemoryRouter>
          </ActiveOrgProvider>
        </AuthProvider>
      </QueryClientProvider>
    );

    expect(await screen.findByText("January 2026")).toBeInTheDocument();
    expect(screen.getByText("February 2026")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Generate 12 Monthly Periods" }));
    await waitFor(() => {
      expect(genSpy).toHaveBeenCalledWith("o1", 2026);
    });

    fireEvent.click(screen.getByRole("button", { name: "Lock" }));
    await waitFor(() => {
      expect(lockSpy).toHaveBeenCalledWith("o1", "p1");
    });

    fireEvent.click(screen.getByRole("button", { name: "Reopen" }));
    await waitFor(() => {
      expect(reopenSpy).toHaveBeenCalledWith("o1", "p2");
    });
  });
});
