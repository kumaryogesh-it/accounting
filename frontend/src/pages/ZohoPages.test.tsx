import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { MemoryRouter } from "react-router-dom";
import { I18nProvider } from "../hooks/useI18n";
import { AuthProvider } from "../hooks/useAuth";
import { ActiveOrgProvider } from "../hooks/useActiveOrg";
import { OperationsHubPage } from "./OperationsHubPage";
import { ControlsCompliancePage } from "./ControlsCompliancePage";
import { api, setStoredTokens } from "../services/api";

function mockContext() {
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
      "expense:read",
      "expense:manage",
      "project:read",
      "sales_order:read",
      "tag:read",
      "tag:manage",
      "workflow:read",
      "report:read",
      "period:read",
      "customer:read",
      "supplier:read",
      "account:read",
      "inventory:read",
    ],
    available_tenants: [],
  });
  vi.spyOn(api, "listOrganizations").mockResolvedValue({
    items: [
      {
        id: "o1",
        tenant_id: "t1",
        name: "Acme India",
        code: "ACME-IN",
        legal_name: "Acme India Pvt Ltd",
        tax_id: null,
        country_code: "IN",
        functional_currency: "INR",
        status: "active",
        archived_at: null,
        created_by: "u1",
        created_at: new Date().toISOString(),
        updated_at: new Date().toISOString(),
      },
    ],
    page: 1,
    per_page: 100,
    total: 1,
  });
  vi.spyOn(api, "listCustomers").mockResolvedValue({ items: [], page: 1, per_page: 100, total: 0 });
  vi.spyOn(api, "listAccounts").mockResolvedValue({ items: [], page: 1, per_page: 200, total: 0 });
  vi.spyOn(api, "listInventoryItems").mockResolvedValue([]);
  vi.spyOn(api, "listExpenseClaims").mockResolvedValue([]);
  vi.spyOn(api, "listReportingTags").mockResolvedValue([
    {
      tag: { id: "tag1", name: "Department", description: "", is_mandatory: false, is_active: true },
      values: [{ id: "tv1", tag_id: "tag1", code: "ENG", label: "Engineering", is_active: true }],
    },
  ]);
  vi.spyOn(api, "getTagPnlSummary").mockResolvedValue([]);
}

describe("Zoho Suite Pages", () => {
  it("renders OperationsHubPage tabs cleanly", async () => {
    mockContext();
    const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <QueryClientProvider client={qc}>
        <I18nProvider>
          <AuthProvider>
            <ActiveOrgProvider>
              <MemoryRouter>
                <OperationsHubPage />
              </MemoryRouter>
            </ActiveOrgProvider>
          </AuthProvider>
        </I18nProvider>
      </QueryClientProvider>
    );
    expect(await screen.findByText(/Operations, Projects & Orders/i)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Expense Claims/i })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Projects & Time/i })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /CSV Onboarding Import/i })).toBeInTheDocument();
  });

  it("renders ControlsCompliancePage reporting tags and India tax tabs", async () => {
    mockContext();
    const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <QueryClientProvider client={qc}>
        <I18nProvider>
          <AuthProvider>
            <ActiveOrgProvider>
              <MemoryRouter>
                <ControlsCompliancePage />
              </MemoryRouter>
            </ActiveOrgProvider>
          </AuthProvider>
        </I18nProvider>
      </QueryClientProvider>
    );
    expect(await screen.findByText(/Controls, Automation, Portals & India Compliance/i)).toBeInTheDocument();
    expect(await screen.findByText("Department")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Module Locks/i })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /India TDS/i })).toBeInTheDocument();
  });
});
