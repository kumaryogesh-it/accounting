import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { MemoryRouter } from "react-router-dom";
import { I18nProvider } from "../hooks/useI18n";
import { AuthProvider } from "../hooks/useAuth";
import { ActiveOrgProvider } from "../hooks/useActiveOrg";
import { AiAssistantPage } from "./AiAssistantPage";
import { api, setStoredTokens } from "../services/api";

describe("AiAssistantPage", () => {
  it("loads backend assistant config, renders starter prompts, sends message, and displays sanitized action summary", async () => {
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
      permissions: ["organization:list", "ai:chat", "ai:manage"],
      available_tenants: [],
    });
    vi.spyOn(api, "listAllOrganizations").mockResolvedValue({
      items: [
        {
          id: "o1",
          tenant_id: "t1",
          name: "Acme US",
          code: "ACME",
          legal_name: "Acme US LLC",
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
    vi.spyOn(api, "getAiConfig").mockResolvedValue({
      organization_id: "o1",
      assistant_ready: true,
      default_model: "openrouter/free",
      temperature: "0.20",
      max_tokens: 2048,
      allow_tool_execution: true,
      custom_system_prompt: null,
      available_models: [
        {
          id: "openrouter/free",
          label: "Auto Financial Copilot (Standard)",
          recommended_for: "Balanced analysis",
        },
        {
          id: "openai/gpt-4o",
          label: "GPT-4o Pro",
          recommended_for: "Complex workflows",
        },
      ],
      starter_prompts: [
        {
          title: "Financial Snapshot",
          prompt: "Summarize revenue and expenses.",
          tag: "Analysis",
        },
      ],
      updated_at: null,
    });
    vi.spyOn(api, "listAiSessions").mockResolvedValue([]);
    vi.spyOn(api, "getAiSession").mockResolvedValue({
      session: {
        id: "sess-1",
        tenant_id: "t1",
        organization_id: "o1",
        user_id: "u1",
        title: "Check Balance Sheet",
        model: "openrouter/free",
        created_at: new Date().toISOString(),
        updated_at: new Date().toISOString(),
      },
      messages: [
        {
          id: "m1",
          session_id: "sess-1",
          role: "user",
          content: "Check Balance Sheet",
          actions_summary: [],
          model: "openrouter/free",
          created_at: new Date().toISOString(),
        },
        {
          id: "m2",
          session_id: "sess-1",
          role: "assistant",
          content: "**Assets = Liabilities + Equity**: `266024.00 USD` balanced.",
          actions_summary: [
            {
              action: "Reviewed Balance Sheet",
              success: true,
            },
          ],
          model: "openrouter/free",
          created_at: new Date().toISOString(),
        },
      ],
    });
    const sendSpy = vi.spyOn(api, "sendAiChat").mockResolvedValue({
      session: {
        id: "sess-1",
        tenant_id: "t1",
        organization_id: "o1",
        user_id: "u1",
        title: "Check Balance Sheet",
        model: "openrouter/free",
        created_at: new Date().toISOString(),
        updated_at: new Date().toISOString(),
      },
      user_message: {
        id: "m1",
        session_id: "sess-1",
        role: "user",
        content: "Check Balance Sheet",
        actions_summary: [],
        model: "openrouter/free",
        created_at: new Date().toISOString(),
      },
      assistant_message: {
        id: "m2",
        session_id: "sess-1",
        role: "assistant",
        content: "**Assets = Liabilities + Equity**: `266024.00 USD` balanced.",
        actions_summary: [
          {
            action: "Reviewed Balance Sheet",
            success: true,
          },
        ],
        model: "openrouter/free",
        created_at: new Date().toISOString(),
      },
      actions_summary: [
        {
          action: "Reviewed Balance Sheet",
          success: true,
        },
      ],
      mutations_performed: false,
      model: "openrouter/free",
    });

    const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <QueryClientProvider client={qc}>
        <I18nProvider>
          <AuthProvider>
            <ActiveOrgProvider>
              <MemoryRouter>
                <AiAssistantPage />
              </MemoryRouter>
            </ActiveOrgProvider>
          </AuthProvider>
        </I18nProvider>
      </QueryClientProvider>
    );

    expect(await screen.findByText("AI Financial Assistant")).toBeInTheDocument();
    expect(await screen.findByText("Financial Snapshot")).toBeInTheDocument();

    const input = screen.getByPlaceholderText(/Ask about revenue/i);
    fireEvent.change(input, { target: { value: "Check Balance Sheet" } });
    fireEvent.click(screen.getByRole("button", { name: "Send message" }));

    await waitFor(() =>
      expect(sendSpy).toHaveBeenCalledWith("o1", {
        session_id: undefined,
        message: "Check Balance Sheet",
        model: "openrouter/free",
        execute_actions: true,
      })
    );

    expect(await screen.findByText(/Assets = Liabilities \+ Equity/)).toBeInTheDocument();
    const traceBtn = await screen.findByRole("button", { name: /1 accounting action completed/i });
    fireEvent.click(traceBtn);
    expect(await screen.findByText("Reviewed Balance Sheet")).toBeInTheDocument();
  });
});
