import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { MemoryRouter } from "react-router-dom";
import { I18nProvider } from "../hooks/useI18n";
import { AuthProvider } from "../hooks/useAuth";
import { ActiveOrgProvider } from "../hooks/useActiveOrg";
import { InventoryPage } from "./InventoryPage";
import { api, setStoredTokens } from "../services/api";

function renderInventory() {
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
      "inventory:read",
      "inventory:manage",
      "inventory:adjust",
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
  vi.spyOn(api, "getInventoryValuation").mockResolvedValue({
    organization_id: "o1",
    currency_code: "USD",
    total_skus: 1,
    total_units: "12.0000",
    total_valuation: "1440.00",
    low_stock_count: 0,
    items: [
      {
        id: "item-1",
        tenant_id: "t1",
        organization_id: "o1",
        sku: "SKU-HW-APX01",
        name: "Apex Edge AI Appliance",
        description: "Inference node",
        unit_of_measure: "unit",
        valuation_method: "weighted_average",
        quantity_on_hand: "12.0000",
        unit_cost: "120.0000",
        total_value: "1440.00",
        sale_price: "2499.00",
        reorder_point: "5.0000",
        inventory_account_id: "acc-inv",
        cogs_account_id: "acc-cogs",
        is_active: true,
        created_at: new Date().toISOString(),
        updated_at: new Date().toISOString(),
      },
    ],
  });
  vi.spyOn(api, "listInventoryMovements").mockResolvedValue([
    {
      id: "mov-1",
      tenant_id: "t1",
      organization_id: "o1",
      item_id: "item-1",
      movement_number: "INV-2026-00001",
      movement_type: "purchase_receipt",
      movement_date: "2026-12-05",
      quantity: "12.0000",
      unit_cost: "120.0000",
      total_cost: "1440.00",
      quantity_after: "12.0000",
      avg_cost_after: "120.0000",
      reference: "PO-1001",
      notes: "Initial stock",
      offset_account_id: "acc-ap",
      journal_entry_id: "je-111",
      created_at: new Date().toISOString(),
    },
  ]);

  const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={qc}>
      <I18nProvider>
        <AuthProvider>
          <ActiveOrgProvider>
            <MemoryRouter>
              <InventoryPage />
            </MemoryRouter>
          </ActiveOrgProvider>
        </AuthProvider>
      </I18nProvider>
    </QueryClientProvider>
  );
}

describe("InventoryPage", () => {
  it("renders perpetual valuation summary, SKUs, and stock movements tab", async () => {
    renderInventory();

    await waitFor(() => {
      expect(screen.getByText("SKU-HW-APX01")).toBeTruthy();
      expect(screen.getByText("Apex Edge AI Appliance")).toBeTruthy();
    });

    fireEvent.click(screen.getByText("Stock Movements"));

    await waitFor(() => {
      expect(screen.getByText("INV-2026-00001")).toBeTruthy();
      expect(screen.getByText("purchase_receipt")).toBeTruthy();
    });
  });
});
