import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { AuthProvider } from "../hooks/useAuth";
import { ErrorLogsPage } from "./ErrorLogsPage";
import { api, setStoredTokens } from "../services/api";

describe("ErrorLogsPage", () => {
  it("renders error logs and marks an error resolved", async () => {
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
      permissions: ["error_log:read", "error_log:manage"],
      available_tenants: [],
    });

    vi.spyOn(api, "listErrorLogs").mockResolvedValue({
      items: [
        {
          id: "err-1",
          tenant_id: "t1",
          organization_id: null,
          user_id: "u1",
          severity: "error",
          source: "proxy",
          error_code: "HTTP_500",
          http_status: 500,
          method: "POST",
          path: "/api/v1/auth/login",
          request_id: "req-abc",
          message: "Proxy ECONNREFUSED",
          details: {},
          user_agent: null,
          ip_address: null,
          resolved: false,
          resolved_at: null,
          created_at: new Date().toISOString(),
        },
      ],
      page: 1,
      per_page: 25,
      total: 1,
    });

    const resolveSpy = vi.spyOn(api, "resolveErrorLog").mockResolvedValue({
      id: "err-1",
      tenant_id: "t1",
      organization_id: null,
      user_id: "u1",
      severity: "error",
      source: "proxy",
      error_code: "HTTP_500",
      http_status: 500,
      method: "POST",
      path: "/api/v1/auth/login",
      request_id: "req-abc",
      message: "Proxy ECONNREFUSED",
      details: {},
      user_agent: null,
      ip_address: null,
      resolved: true,
      resolved_at: new Date().toISOString(),
      created_at: new Date().toISOString(),
    });

    const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <QueryClientProvider client={qc}>
        <AuthProvider>
          <ErrorLogsPage />
        </AuthProvider>
      </QueryClientProvider>
    );

    expect(await screen.findByText("Proxy ECONNREFUSED")).toBeInTheDocument();
    fireEvent.click(await screen.findByRole("button", { name: "Mark Resolved" }));

    await waitFor(() => {
      expect(resolveSpy).toHaveBeenCalledWith("err-1");
    });
  });
});
