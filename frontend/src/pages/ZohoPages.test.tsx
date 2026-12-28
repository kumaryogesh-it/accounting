import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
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
      "price_list:read",
      "tag:read",
      "tag:manage",
      "workflow:read",
      "portal:manage",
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
  vi.spyOn(api, "listSuppliers").mockResolvedValue({ items: [], page: 1, per_page: 100, total: 0 });
  vi.spyOn(api, "listInvoices").mockResolvedValue({ items: [], page: 1, per_page: 100, total: 0 });
  vi.spyOn(api, "listAccounts").mockResolvedValue({ items: [], page: 1, per_page: 200, total: 0 });
  vi.spyOn(api, "listInventoryItems").mockResolvedValue([]);
  vi.spyOn(api, "listExpenseClaims").mockResolvedValue([]);
  vi.spyOn(api, "listProjects").mockResolvedValue([]);
  vi.spyOn(api, "listSalesOrders").mockResolvedValue([]);
  vi.spyOn(api, "listDeliveryChallans").mockResolvedValue([]);
  vi.spyOn(api, "listRetainers").mockResolvedValue([]);
  vi.spyOn(api, "listPriceLists").mockResolvedValue([]);
  vi.spyOn(api, "listInventoryAdjustments").mockResolvedValue([]);
  vi.spyOn(api, "listReportingTags").mockResolvedValue([
    {
      tag: { id: "tag1", name: "Department", description: "", is_mandatory: false, is_active: true },
      values: [{ id: "tv1", tag_id: "tag1", code: "ENG", label: "Engineering", is_active: true }],
    },
  ]);
  vi.spyOn(api, "getTagPnlSummary").mockResolvedValue([]);
  vi.spyOn(api, "listModuleLocks").mockResolvedValue([]);
  vi.spyOn(api, "listWorkflowRules").mockResolvedValue([]);
  vi.spyOn(api, "listScheduledReports").mockResolvedValue([]);
  vi.spyOn(api, "listPortalTokens").mockResolvedValue([]);
  vi.spyOn(api, "listTdsDeductions").mockResolvedValue([]);
  vi.spyOn(api, "listGstr2b").mockResolvedValue([]);
  vi.spyOn(api, "listEInvoices").mockResolvedValue([]);
}

describe("Zoho Suite Pages", () => {
  it("renders OperationsHubPage across all 5 tabs and triggers CSV import preview", async () => {
    mockContext();
    const previewSpy = vi.spyOn(api, "previewCsvImport").mockResolvedValue({
      entity_type: "customers",
      total_rows: 1,
      ready_count: 1,
      duplicate_count: 0,
      invalid_count: 0,
      rows: [{ row_number: 1, key: "CUST-CSV-1", label: "Alpine Traders", status: "ready", message: null }],
    });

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

    fireEvent.click(screen.getByRole("button", { name: /Projects & Time/i }));
    expect(await screen.findByText(/Projects & Time Tracking/i)).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /Orders, Retainers & Challans/i }));
    expect(await screen.findByText("Retainer Invoices (Customer Deposits)")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /Price Lists & Stock Adj/i }));
    expect(await screen.findByText("Inventory Stock Adjustments")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /CSV Onboarding Import/i }));
    const previewBtn = await screen.findByRole("button", { name: "Preview CSV" });
    fireEvent.click(previewBtn);

    await waitFor(() => {
      expect(previewSpy).toHaveBeenCalledWith(
        "o1",
        expect.objectContaining({ entity_type: "customers" })
      );
    });
  });

  it("renders ControlsCompliancePage across all 5 tabs and submits module lock", async () => {
    mockContext();
    const lockSpy = vi.spyOn(api, "setModuleLock").mockResolvedValue({
      id: "lk1",
      module_name: "sales",
      lock_before_date: "2026-06-30",
      reason: "Mid-year statutory review",
      is_locked: true,
      locked_at: new Date().toISOString(),
    });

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

    expect(await screen.findByText("Department")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /Module Locks/i }));
    const lockBtn = await screen.findByRole("button", { name: "Lock" });
    fireEvent.click(lockBtn);
    await waitFor(() => {
      expect(lockSpy).toHaveBeenCalled();
    });

    fireEvent.click(screen.getByRole("button", { name: /Workflows & Schedules/i }));
    expect(await screen.findByText(/Workflow Rules & Automated Reminders/i)).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /Customer & Vendor Portals/i }));
    expect(await screen.findByText(/Customer & Vendor Self-Service Portals/i)).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /India TDS/i }));
    expect(await screen.findByText(/India TDS Deductions/i)).toBeInTheDocument();
  });
});
