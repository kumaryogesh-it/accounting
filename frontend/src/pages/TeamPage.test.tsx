import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { MemoryRouter } from "react-router-dom";
import { AuthProvider } from "../hooks/useAuth";
import { TeamPage } from "./TeamPage";
import { api, setStoredTokens } from "../services/api";

describe("TeamPage", () => {
  it("displays members and RBAC permissions, and adds a new member", async () => {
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
      permissions: ["tenant:read", "tenant:manage_users", "role:read"],
      available_tenants: [],
    });

    vi.spyOn(api, "listMembers").mockResolvedValue([
      {
        id: "m1",
        tenant_id: "t1",
        user_id: "u1",
        email: "admin@apexglobal.io",
        full_name: "Elena Vance",
        role_id: "r1",
        role_name: "Organization Admin",
        role_slug: "org_admin",
        status: "active",
        created_at: new Date().toISOString(),
      },
    ]);
    vi.spyOn(api, "listRoles").mockResolvedValue([
      {
        id: "r2",
        tenant_id: "t1",
        name: "Accountant",
        slug: "accountant",
        description: "Full bookkeeping & reconciliation access",
        is_system: true,
        permissions: ["journal:create", "journal:post", "ledger:read"],
        created_at: new Date().toISOString(),
      },
    ]);
    const addSpy = vi.spyOn(api, "addMember").mockResolvedValue({
      id: "m2",
      tenant_id: "t1",
      user_id: "u2",
      email: "cpa@apexglobal.io",
      full_name: "Sam CPA",
      role_id: "r2",
      role_name: "Accountant",
      role_slug: "accountant",
      status: "active",
      created_at: new Date().toISOString(),
    });

    const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <QueryClientProvider client={qc}>
        <AuthProvider>
          <MemoryRouter>
            <TeamPage />
          </MemoryRouter>
        </AuthProvider>
      </QueryClientProvider>
    );

    expect(await screen.findByText("Elena Vance")).toBeInTheDocument();
    expect(await screen.findByText("journal:post")).toBeInTheDocument();

    fireEvent.change(screen.getByPlaceholderText("Email address"), {
      target: { value: "cpa@apexglobal.io" },
    });
    fireEvent.change(screen.getByPlaceholderText("Full name (for new user)"), {
      target: { value: "Sam CPA" },
    });
    fireEvent.change(screen.getByPlaceholderText("Initial password (min 8)"), {
      target: { value: "SecurePass123!" },
    });

    fireEvent.click(screen.getByRole("button", { name: "Add" }));

    await waitFor(() => {
      expect(addSpy).toHaveBeenCalled();
      expect(addSpy.mock.calls[0][0]).toEqual({
        email: "cpa@apexglobal.io",
        full_name: "Sam CPA",
        password: "SecurePass123!",
        role_slug: "accountant",
      });
    });
  });
});
