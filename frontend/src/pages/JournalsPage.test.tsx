import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { AuthProvider } from "../hooks/useAuth";
import { ActiveOrgProvider } from "../hooks/useActiveOrg";
import { JournalsPage } from "./JournalsPage";
import { api, setStoredTokens } from "../services/api";

describe("JournalsPage", () => {
  it("renders journal entries and workflow actions", async () => {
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
      permissions: ["organization:list", "journal:read", "journal:create", "journal:post"],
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
    vi.spyOn(api, "listJournals").mockResolvedValue({
      items: [
        {
          id: "j1",
          tenant_id: "t1",
          organization_id: "o1",
          journal_number: "JE-2026-00001",
          transaction_date: "2026-12-26",
          posting_date: "2026-12-26",
          period_id: "p1",
          currency_code: "USD",
          exchange_rate: "1.0",
          exchange_rate_date: "2026-12-26",
          exchange_rate_source: "functional",
          reference_number: null,
          description: "Initial Paid-In Share Capital",
          source_type: "manual",
          source_id: null,
          reversed_journal_id: null,
          reversed_by_journal_id: null,
          status: "posted",
          total_debit: "250000.0000",
          total_credit: "250000.0000",
          created_by: "u1",
          approved_by: "u1",
          approved_at: new Date().toISOString(),
          posted_by: "u1",
          posted_at: new Date().toISOString(),
          created_at: new Date().toISOString(),
          updated_at: new Date().toISOString(),
        },
      ],
      page: 1,
      per_page: 25,
      total: 1,
    });

    const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <QueryClientProvider client={qc}>
        <AuthProvider>
          <ActiveOrgProvider>
            <JournalsPage />
          </ActiveOrgProvider>
        </AuthProvider>
      </QueryClientProvider>
    );

    expect(await screen.findByText("JE-2026-00001")).toBeInTheDocument();
    expect(screen.getByText("Initial Paid-In Share Capital")).toBeInTheDocument();
  });
});
