import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { MemoryRouter } from "react-router-dom";
import { AuthProvider } from "../hooks/useAuth";
import { AuthPage } from "./AuthPage";
import { api } from "../services/api";

function renderAuthPage() {
  const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return render(
    <QueryClientProvider client={qc}>
      <AuthProvider>
        <MemoryRouter>
          <AuthPage />
        </MemoryRouter>
      </AuthProvider>
    </QueryClientProvider>
  );
}

describe("AuthPage", () => {
  it("validates empty login form and supports switching to register mode", async () => {
    const { container } = renderAuthPage();

    fireEvent.submit(container.querySelector("form")!);
    expect(await screen.findByText("Valid email required")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Create Workspace" }));
    expect(screen.getByText("Tenant / Workspace Name")).toBeInTheDocument();
  });

  it("submits valid login credentials via api.login", async () => {
    const spy = vi.spyOn(api, "login").mockResolvedValue({
      access_token: "tok",
      refresh_token: "ref",
      token_type: "Bearer",
      expires_in: 900,
      user: {
        id: "u1",
        email: "a@b.com",
        full_name: "Alice",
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
      permissions: ["organization:list"],
    });

    const { container } = renderAuthPage();
    const emailInput = container.querySelector('input[type="email"]')!;
    const passInput = container.querySelector('input[type="password"]')!;

    fireEvent.change(emailInput, { target: { value: "a@b.com" } });
    fireEvent.change(passInput, { target: { value: "Password123!" } });
    fireEvent.submit(container.querySelector("form")!);

    await waitFor(() => {
      expect(spy).toHaveBeenCalledWith({
        email: "a@b.com",
        password: "Password123!",
      });
    });

    spy.mockRestore();
  });

  it("supports 1-click shared demo company exploration login", async () => {
    const spy = vi.spyOn(api, "login").mockResolvedValue({
      access_token: "tok-demo",
      refresh_token: "ref-demo",
      token_type: "Bearer",
      expires_in: 900,
      user: {
        id: "u-demo",
        email: "demo@ledgerai.io",
        full_name: "Demo Explorer",
        preferred_language: "en",
        is_active: true,
        is_super_admin: false,
        last_login_at: null,
        created_at: new Date().toISOString(),
      },
      tenant: {
        id: "t-demo",
        name: "Demo Sandbox",
        slug: "demo-sandbox",
        status: "active",
        plan: "standard",
        settings: {},
        created_at: new Date().toISOString(),
        updated_at: new Date().toISOString(),
      },
      permissions: ["organization:list"],
    });

    renderAuthPage();
    fireEvent.click(screen.getByRole("button", { name: /Explore Shared Demo Company/i }));

    await waitFor(() => {
      expect(spy).toHaveBeenCalledWith({
        email: "demo@ledgerai.io",
        password: "DemoPass123!",
      });
    });

    spy.mockRestore();
  });
});
