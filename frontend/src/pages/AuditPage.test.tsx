import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { MemoryRouter } from "react-router-dom";
import { AuthProvider } from "../hooks/useAuth";
import { ActiveOrgProvider } from "../hooks/useActiveOrg";
import { AuditPage } from "./AuditPage";
import { api, setStoredTokens } from "../services/api";

describe("AuditPage", () => {
  it("renders audit events with MCP client badge and pagination summary", async () => {
    vi.spyOn(api, "listAuditLogs").mockResolvedValue({
      items: [
        {
          id: "a1",
          tenant_id: "t1",
          organization_id: "o1",
          user_id: "u1",
          action: "organization.created",
          resource_type: "organization",
          resource_id: "o1",
          previous_values: null,
          new_values: { code: "APEX-AE" },
          source_interface: "mcp_http",
          mcp_client_name: "Claude CFO Assistant",
          mcp_token_id: "tok1",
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
        <AuditPage />
      </QueryClientProvider>
    );

    expect(await screen.findByText("organization.created")).toBeInTheDocument();
    expect(screen.getByText("Claude CFO Assistant")).toBeInTheDocument();
    expect(screen.getByText("Page 1 of 1 (1 total events)")).toBeInTheDocument();
  });

  it("renders automated Audit Workbench controls and anomaly findings when active org is present", async () => {
    setStoredTokens("tok", "ref");
    vi.spyOn(api, "me").mockResolvedValue({
      user: {
        id: "u1",
        email: "auditor@acme.com",
        full_name: "Auditor",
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
      permissions: ["organization:list", "audit:read", "audit:review"],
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
    vi.spyOn(api, "getAuditWorkbench").mockResolvedValue({
      organization_id: "o1",
      organization_name: "Acme US",
      currency_code: "USD",
      health_score: 90,
      controls_passed: 7,
      total_controls: 8,
      open_findings_count: 1,
      cleared_findings_count: 0,
      mcp_assisted_events_count: 2,
      generated_at: new Date().toISOString(),
      control_checks: [
        {
          check_code: "CTRL-DE-01",
          title: "Double-Entry & Trial Balance Equilibrium",
          category: "integrity",
          status: "passed",
          summary: "All posted journals balance.",
          issue_count: 0,
        },
      ],
      findings: [
        {
          finding_key: "sod_je:j1",
          category: "segregation_of_duties",
          severity: "medium",
          title: "Self-approved manual journal JE-2026-00010",
          description: "Creator equals approver.",
          recommendation: "Verify dual control.",
          resource_type: "journal_entry",
          resource_id: "j1",
          reference: "JE-2026-00010",
          amount: "5000.00",
          currency_code: "USD",
          event_date: "2026-12-20",
          workpaper_status: "open",
          auditor_notes: "",
        },
      ],
      workpapers: [],
    });
    vi.spyOn(api, "listAuditLogs").mockResolvedValue({
      items: [],
      page: 1,
      per_page: 25,
      total: 0,
    });

    const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <QueryClientProvider client={qc}>
        <AuthProvider>
          <ActiveOrgProvider>
            <MemoryRouter>
              <AuditPage />
            </MemoryRouter>
          </ActiveOrgProvider>
        </AuthProvider>
      </QueryClientProvider>
    );

    await waitFor(() => {
      expect(screen.getByText("CTRL-DE-01")).toBeTruthy();
      expect(screen.getByText("Self-approved manual journal JE-2026-00010")).toBeTruthy();
    });

    fireEvent.click(screen.getByText("Review"));
    expect(await screen.findByText("Auditor Workpaper Review & Sign-Off")).toBeTruthy();
  });
});
