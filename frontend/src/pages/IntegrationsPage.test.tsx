import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { MemoryRouter } from "react-router-dom";
import { I18nProvider } from "../hooks/useI18n";
import { AuthProvider } from "../hooks/useAuth";
import { ActiveOrgProvider } from "../hooks/useActiveOrg";
import { IntegrationsPage } from "./IntegrationsPage";
import { api, setStoredTokens } from "../services/api";

function renderIntegrations() {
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
      "integration:read",
      "integration:write",
      "integration:sync",
      "integration:manage",
    ],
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
  vi.spyOn(api, "listIntegrationProviders").mockResolvedValue([
    {
      provider: "xero",
      aliases: ["xero"],
      display_name: "Xero Accounting",
      auth_type: "oauth2",
      authorize_url: "https://login.xero.com/identity/connect/authorize",
      token_url: "https://identity.xero.com/connect/token",
      default_api_base: "https://api.xero.com/api.xro/2.0",
      sandbox_api_base: null,
      default_scopes: ["offline_access", "accounting.transactions"],
      required_headers: ["Xero-Tenant-Id"],
      supported_entities: ["accounts", "invoices", "bills", "journals"],
      supports_read: true,
      supports_write: true,
      documentation_notes: "Xero v2 API",
    },
    {
      provider: "quickbooks_online",
      aliases: ["quickbooks", "qbo"],
      display_name: "QuickBooks Online",
      auth_type: "oauth2",
      authorize_url: "https://appcenter.intuit.com/connect/oauth2",
      token_url: "https://oauth.platform.intuit.com/oauth2/v1/tokens/bearer",
      default_api_base: "https://quickbooks.api.intuit.com/v3",
      sandbox_api_base: "https://sandbox-quickbooks.api.intuit.com/v3",
      default_scopes: ["com.intuit.quickbooks.accounting"],
      required_headers: ["Accept"],
      supported_entities: ["accounts", "customers", "invoices"],
      supports_read: true,
      supports_write: true,
      documentation_notes: "QuickBooks Online v3",
    },
    {
      provider: "tally_prime",
      aliases: ["tally"],
      display_name: "TallyPrime",
      auth_type: "api_key",
      authorize_url: "",
      token_url: "",
      default_api_base: "http://localhost:9000",
      sandbox_api_base: null,
      default_scopes: [],
      required_headers: [],
      supported_entities: ["accounts", "journals"],
      supports_read: true,
      supports_write: true,
      documentation_notes: "TallyPrime XML Gateway",
    },
    {
      provider: "sap_business_one",
      aliases: ["sap_b1", "sap"],
      display_name: "SAP Business One Service Layer",
      auth_type: "api_key",
      authorize_url: "https://sap-b1.local:50000/b1s/v2/Login",
      token_url: "https://sap-b1.local:50000/b1s/v2/Login",
      default_api_base: "https://sap-b1.local:50000/b1s/v2",
      sandbox_api_base: null,
      default_scopes: ["b1s.full"],
      required_headers: ["B1S-CompanyDB"],
      supported_entities: ["accounts", "customers", "suppliers", "invoices", "bills", "journals"],
      supports_read: true,
      supports_write: true,
      documentation_notes: "SAP Business One Service Layer",
    },
    {
      provider: "sap_s4hana",
      aliases: ["sap_s4", "s4hana"],
      display_name: "SAP S/4HANA Cloud Finance",
      auth_type: "oauth2",
      authorize_url: "https://authentication.eu10.hana.ondemand.com/oauth/authorize",
      token_url: "https://your-tenant.authentication.eu10.hana.ondemand.com/oauth/token",
      default_api_base: "https://my-tenant-api.s4hana.cloud.sap/sap/opu/odata/sap",
      sandbox_api_base: null,
      default_scopes: ["API_JOURNALENTRY_SRV"],
      required_headers: ["sap-client"],
      supported_entities: ["accounts", "customers", "suppliers", "invoices", "bills", "journals"],
      supports_read: true,
      supports_write: true,
      documentation_notes: "SAP S/4HANA Cloud OData",
    },
  ]);
  vi.spyOn(api, "listIntegrations").mockResolvedValue([
    {
      id: "int-1",
      tenant_id: "t1",
      organization_id: "o1",
      provider: "xero",
      display_name: "Xero Live",
      environment: "sandbox",
      api_base_url: null,
      external_realm_id: "xero-tenant-123",
      status: "connected",
      ai_read_enabled: false,
      ai_write_enabled: false,
      config: {},
      last_sync_at: null,
      last_error: null,
      created_by: "u1",
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
    },
  ]);
  vi.spyOn(api, "getIntegration").mockResolvedValue({
    integration: {
      id: "int-1",
      tenant_id: "t1",
      organization_id: "o1",
      provider: "xero",
      display_name: "Xero Live",
      environment: "sandbox",
      api_base_url: null,
      external_realm_id: "xero-tenant-123",
      status: "connected",
      ai_read_enabled: false,
      ai_write_enabled: false,
      config: {},
      last_sync_at: null,
      last_error: null,
      created_by: "u1",
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
    },
    credentials: null,
    recent_jobs: [],
    recent_logs: [],
    mappings_count: 0,
  });
  const permSpy = vi.spyOn(api, "updateIntegrationAiPermissions").mockResolvedValue({
    id: "int-1",
    tenant_id: "t1",
    organization_id: "o1",
    provider: "xero",
    display_name: "Xero Live",
    environment: "sandbox",
    api_base_url: null,
    external_realm_id: "xero-tenant-123",
    status: "connected",
    ai_read_enabled: true,
    ai_write_enabled: false,
    config: {},
    last_sync_at: null,
    last_error: null,
    created_by: "u1",
    created_at: new Date().toISOString(),
    updated_at: new Date().toISOString(),
  });
  const readSpy = vi.spyOn(api, "readRemoteIntegrationData").mockResolvedValue({
    integration_id: "int-1",
    provider: "xero",
    entity_type: "accounts",
    count: 1,
    records: [{ external_id: "xa1", code: "200", name: "Sales" }],
  });

  const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={qc}>
      <I18nProvider>
        <AuthProvider>
          <ActiveOrgProvider>
            <MemoryRouter>
              <IntegrationsPage />
            </MemoryRouter>
          </ActiveOrgProvider>
        </AuthProvider>
      </I18nProvider>
    </QueryClientProvider>
  );
  return { permSpy, readSpy };
}

describe("IntegrationsPage", () => {
  it("renders providers, toggles LLM Read permission, and fetches remote data", async () => {
    const { permSpy, readSpy } = renderIntegrations();

    expect(
      await screen.findByText("External Accounting Integrations")
    ).toBeInTheDocument();
    expect(await screen.findByText("Xero Live")).toBeInTheDocument();

    const xeroLogos = screen.getAllByAltText("Xero Accounting logo");
    expect(xeroLogos.length).toBeGreaterThan(0);
    expect(xeroLogos[0]).toHaveAttribute("src", "/logos/xero.svg");
    const xeroLiveLogos = screen.getAllByAltText("Xero Live logo");
    expect(xeroLiveLogos.length).toBeGreaterThan(0);
    expect(xeroLiveLogos[0]).toHaveAttribute("src", "/logos/xero.svg");
    expect(screen.getByAltText("QuickBooks Online logo")).toHaveAttribute(
      "src",
      "/logos/quickbooks_online.svg"
    );
    expect(screen.getByAltText("TallyPrime logo")).toHaveAttribute(
      "src",
      "/logos/tally_prime.png"
    );
    expect(screen.getByAltText("SAP Business One Service Layer logo")).toHaveAttribute(
      "src",
      "/logos/sap_business_one.svg"
    );
    expect(screen.getByAltText("SAP S/4HANA Cloud Finance logo")).toHaveAttribute(
      "src",
      "/logos/sap_s4hana.svg"
    );

    const blockedBtns = screen.getAllByRole("button", { name: "Blocked" });
    fireEvent.click(blockedBtns[0]);
    await waitFor(() =>
      expect(permSpy).toHaveBeenCalledWith("o1", "int-1", {
        ai_read_enabled: true,
        ai_write_enabled: false,
      })
    );

    const fetchBtn = await screen.findByRole("button", { name: "Fetch Live Records" });
    fireEvent.click(fetchBtn);
    await waitFor(() => expect(readSpy).toHaveBeenCalledWith("o1", "int-1", "accounts", 50));

    const syncSpy = vi.spyOn(api, "runIntegrationSync").mockResolvedValue({
      id: "job-1",
      integration_id: "int-1",
      direction: "import",
      entity_types: ["accounts", "customers", "suppliers", "invoices", "bills", "journals"],
      status: "completed",
      records_processed: 10,
      records_created: 10,
      records_updated: 0,
      records_failed: 0,
      source_interface: "web",
      summary: {},
      started_at: new Date().toISOString(),
      completed_at: new Date().toISOString(),
    });
    const importAllBtn = await screen.findByRole("button", { name: /Import All Books Data/i });
    fireEvent.click(importAllBtn);
    await waitFor(() =>
      expect(syncSpy).toHaveBeenCalledWith("o1", "int-1", {
        direction: "import",
        entity_types: ["accounts", "customers", "suppliers", "invoices", "bills", "journals"],
      })
    );
  });
});
