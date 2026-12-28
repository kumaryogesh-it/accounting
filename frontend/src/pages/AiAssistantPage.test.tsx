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
  it("loads OpenRouter config, renders starter prompts, sends message, and displays tool execution trace", async () => {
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
      provider: "openrouter",
      default_model: "openai/gpt-4o",
      has_api_key: true,
      key_source: "environment",
      key_hint: "sk-or-v1••••f75c",
      temperature: "0.20",
      max_tokens: 2048,
      allow_tool_execution: true,
      custom_system_prompt: null,
      available_models: [
        {
          id: "openai/gpt-4o",
          label: "GPT-4o (OpenAI via OpenRouter)",
          provider: "OpenAI",
          recommended_for: "Accounting reasoning",
        },
        {
          id: "google/gemini-2.5-pro",
          label: "Gemini 2.5 Pro (Google via OpenRouter)",
          provider: "Google",
          recommended_for: "Deep analysis",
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
        title: "Balance sheet check",
        model: "openai/gpt-4o",
        created_at: new Date().toISOString(),
        updated_at: new Date().toISOString(),
      },
      messages: [
        {
          id: "m1",
          session_id: "sess-1",
          tenant_id: "t1",
          organization_id: "o1",
          role: "user",
          content: "Check Balance Sheet",
          actions_executed: [],
          token_usage: null,
          model: "openai/gpt-4o",
          created_at: new Date().toISOString(),
        },
        {
          id: "m2",
          session_id: "sess-1",
          tenant_id: "t1",
          organization_id: "o1",
          role: "assistant",
          content: "**Assets = Liabilities + Equity**: `266024.00 USD` balanced.",
          actions_executed: [
            {
              tool_name: "report_balance_sheet",
              arguments: { organization_id: "o1", as_of: "2026-12-31" },
              success: true,
              result_preview: '{"is_balanced":true}',
            },
          ],
          token_usage: { total_tokens: 312 },
          model: "openai/gpt-4o",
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
        model: "openai/gpt-4o",
        created_at: new Date().toISOString(),
        updated_at: new Date().toISOString(),
      },
      user_message: {
        id: "m1",
        session_id: "sess-1",
        tenant_id: "t1",
        organization_id: "o1",
        role: "user",
        content: "Check Balance Sheet",
        actions_executed: [],
        token_usage: null,
        model: "openai/gpt-4o",
        created_at: new Date().toISOString(),
      },
      assistant_message: {
        id: "m2",
        session_id: "sess-1",
        tenant_id: "t1",
        organization_id: "o1",
        role: "assistant",
        content: "**Assets = Liabilities + Equity**: `266024.00 USD` balanced.",
        actions_executed: [
          {
            tool_name: "report_balance_sheet",
            arguments: { organization_id: "o1", as_of: "2026-12-31" },
            success: true,
            result_preview: '{"is_balanced":true}',
          },
        ],
        token_usage: { total_tokens: 312 },
        model: "openai/gpt-4o",
        created_at: new Date().toISOString(),
      },
      actions_executed: [
        {
          tool_name: "report_balance_sheet",
          arguments: { organization_id: "o1", as_of: "2026-12-31" },
          success: true,
          result_preview: '{"is_balanced":true}',
        },
      ],
      model: "openai/gpt-4o",
      token_usage: { total_tokens: 312 },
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
        model: "openai/gpt-4o",
        execute_actions: true,
      })
    );

    expect(await screen.findByText(/Assets = Liabilities \+ Equity/)).toBeInTheDocument();
    const traceBtn = await screen.findByRole("button", { name: /1 tool action executed/i });
    fireEvent.click(traceBtn);
    expect(await screen.findByText("report_balance_sheet")).toBeInTheDocument();
  });
});
