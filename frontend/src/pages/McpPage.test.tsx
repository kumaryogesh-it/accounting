import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { MemoryRouter } from "react-router-dom";
import { AuthProvider } from "../hooks/useAuth";
import { McpPage } from "./McpPage";
import { api, setStoredTokens } from "../services/api";

describe("McpPage", () => {
  it("creates a scoped MCP token and displays the one-time secret", async () => {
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
      permissions: ["mcp_token:read", "mcp_token:manage"],
      available_tenants: [],
    });
    vi.spyOn(api, "listMcpTokens").mockResolvedValue([]);
    vi.spyOn(api, "listPermissions").mockResolvedValue([
      {
        id: "p1",
        code: "invoice:read",
        module: "receivables",
        description: "Read invoices",
      },
      {
        id: "p2",
        code: "sales_order:manage",
        module: "projects_orders",
        description: "Manage sales orders",
      },
    ]);
    vi.spyOn(api, "listOrganizations").mockResolvedValue({
      items: [
        {
          id: "org-1",
          tenant_id: "t1",
          name: "Acme HQ",
          code: "ACME",
          legal_name: "Acme HQ Inc",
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
      total: 1,
      page: 1,
      per_page: 100,
    });
    const createSpy = vi.spyOn(api, "createMcpToken").mockResolvedValue({
      token: {
        id: "tok1",
        tenant_id: "t1",
        user_id: "u1",
        name: "Agent Token",
        token_prefix: "mcp_abc12345",
        scopes: ["organization:list", "organization:read"],
        allowed_organization_ids: null,
        is_service_account: true,
        expires_at: null,
        revoked_at: null,
        last_used_at: null,
        created_at: new Date().toISOString(),
      },
      plaintext_token: "mcp_abc12345_secretvalue",
    });

    const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <QueryClientProvider client={qc}>
        <AuthProvider>
          <MemoryRouter>
            <McpPage />
          </MemoryRouter>
        </AuthProvider>
      </QueryClientProvider>
    );

    const input = await screen.findByPlaceholderText("Claude Desktop CFO Assistant");
    fireEvent.change(input, { target: { value: "Agent Token" } });

    const orgChip = await screen.findByRole("button", { name: "ACME — Acme HQ" });
    fireEvent.click(orgChip);

    const salesOrderScope = await screen.findByRole("button", { name: "sales_order:manage" });
    fireEvent.click(salesOrderScope);

    fireEvent.click(screen.getByRole("button", { name: "Generate MCP Token" }));

    await waitFor(() => {
      expect(createSpy).toHaveBeenCalled();
      expect(createSpy.mock.calls[0][0]).toMatchObject({
        name: "Agent Token",
        allowed_organization_ids: ["org-1"],
        scopes: expect.arrayContaining(["sales_order:manage"]),
      });
      expect(screen.getByText("mcp_abc12345_secretvalue")).toBeInTheDocument();
    });
  });
});
