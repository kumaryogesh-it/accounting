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
        voice_mode: false,
      })
    );

    expect(await screen.findByText(/Assets = Liabilities \+ Equity/)).toBeInTheDocument();
    const traceBtn = await screen.findByRole("button", { name: /1 accounting action completed/i });
    fireEvent.click(traceBtn);
    expect(await screen.findByText("Reviewed Balance Sheet")).toBeInTheDocument();
  });

  it("supports voice mode toggle, microphone dictation, voice_mode flag, and spoken playback", async () => {
    setStoredTokens("tok", "ref");
    vi.restoreAllMocks();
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
      ],
      starter_prompts: [],
      updated_at: null,
    });
    vi.spyOn(api, "listAiSessions").mockResolvedValue([]);
    vi.spyOn(api, "getAiSession").mockResolvedValue({
      session: {
        id: "sess-voice",
        tenant_id: "t1",
        organization_id: "o1",
        user_id: "u1",
        title: "What is our net profit",
        model: "openrouter/free",
        created_at: new Date().toISOString(),
        updated_at: new Date().toISOString(),
      },
      messages: [
        {
          id: "mv1",
          session_id: "sess-voice",
          role: "user",
          content: "What is our net profit",
          actions_summary: [],
          model: "openrouter/free",
          created_at: new Date().toISOString(),
        },
        {
          id: "mv2",
          session_id: "sess-voice",
          role: "assistant",
          content: "Net loss is **$11,524.00 USD**.",
          spoken_summary: "Net loss is $11,524.00 USD.",
          actions_summary: [],
          model: "openrouter/free",
          created_at: new Date().toISOString(),
        },
      ],
    });
    const sendSpy = vi.spyOn(api, "sendAiChat").mockResolvedValue({
      session: {
        id: "sess-voice",
        tenant_id: "t1",
        organization_id: "o1",
        user_id: "u1",
        title: "What is our net profit",
        model: "openrouter/free",
        created_at: new Date().toISOString(),
        updated_at: new Date().toISOString(),
      },
      user_message: {
        id: "mv1",
        session_id: "sess-voice",
        role: "user",
        content: "What is our net profit",
        actions_summary: [],
        model: "openrouter/free",
        created_at: new Date().toISOString(),
      },
      assistant_message: {
        id: "mv2",
        session_id: "sess-voice",
        role: "assistant",
        content: "Net loss is **$11,524.00 USD**.",
        spoken_summary: "Net loss is $11,524.00 USD.",
        actions_summary: [],
        model: "openrouter/free",
        created_at: new Date().toISOString(),
      },
      actions_summary: [],
      mutations_performed: false,
      model: "openrouter/free",
    });

    const speakMock = vi.fn();
    const cancelMock = vi.fn();
    class FakeUtterance {
      text: string;
      lang = "en-US";
      rate = 1;
      onstart: (() => void) | null = null;
      onend: (() => void) | null = null;
      onerror: (() => void) | null = null;
      constructor(t: string) {
        this.text = t;
      }
    }
    vi.stubGlobal("SpeechSynthesisUtterance", FakeUtterance);
    vi.stubGlobal("speechSynthesis", {
      speak: speakMock,
      cancel: cancelMock,
    });

    let lastRec: {
      onstart: (() => void) | null;
      onresult: ((ev: unknown) => void) | null;
      onend: (() => void) | null;
      start: () => void;
      stop: () => void;
      abort: () => void;
    } | null = null;

    class FakeSpeechRecognition {
      lang = "en-US";
      continuous = false;
      interimResults = true;
      maxAlternatives = 1;
      onstart: (() => void) | null = null;
      onresult: ((ev: unknown) => void) | null = null;
      onerror: ((ev: unknown) => void) | null = null;
      onend: (() => void) | null = null;
      start() {
        lastRec = this;
        this.onstart?.();
      }
      stop() {
        this.onend?.();
      }
      abort() {}
    }
    vi.stubGlobal("SpeechRecognition", FakeSpeechRecognition);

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

    const voiceBtn = await screen.findByRole("button", { name: /^Voice$/i });
    fireEvent.click(voiceBtn);
    expect(screen.getByRole("button", { name: /Voice On/i })).toBeInTheDocument();

    const micBtn = screen.getByRole("button", { name: "Start voice input" });
    fireEvent.click(micBtn);
    expect(lastRec).not.toBeNull();
    lastRec!.onresult?.({
      resultIndex: 0,
      results: {
        length: 1,
        0: { isFinal: true, length: 1, 0: { transcript: "What is our net profit", confidence: 0.96 } },
      },
    });
    lastRec!.onend?.();

    await waitFor(() =>
      expect(sendSpy).toHaveBeenCalledWith("o1", {
        session_id: undefined,
        message: "What is our net profit",
        model: "openrouter/free",
        execute_actions: true,
        voice_mode: true,
      })
    );

    await waitFor(() => expect(speakMock).toHaveBeenCalled());
    const spokenArg = speakMock.mock.calls[0][0] as { text: string };
    expect(spokenArg.text).toBe("Net loss is $11,524.00 USD.");

    const listenBtn = await screen.findByRole("button", { name: "Listen to response" });
    expect(listenBtn).toBeInTheDocument();

    vi.unstubAllGlobals();
  });

  it("attaches a bill file, sends base64 payload, and displays Pushed to Bill card", async () => {
    setStoredTokens("tok", "ref");
    vi.restoreAllMocks();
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
      ],
      starter_prompts: [],
      updated_at: null,
    });
    vi.spyOn(api, "listAiSessions").mockResolvedValue([]);
    vi.spyOn(api, "getAiSession").mockResolvedValue({
      session: {
        id: "sess-att",
        tenant_id: "t1",
        organization_id: "o1",
        user_id: "u1",
        title: "Push attached bill",
        model: "openrouter/free",
        created_at: new Date().toISOString(),
        updated_at: new Date().toISOString(),
      },
      messages: [
        {
          id: "ma1",
          session_id: "sess-att",
          role: "user",
          content: "Push this attached bill into our system as a draft supplier bill.",
          actions_summary: [],
          attachments: [
            {
              document_id: "doc-1",
              file_name: "vendor_invoice.txt",
              mime_type: "text/plain",
              file_size: 245,
              ocr_status: "converted_to_bill",
              supplier_name: "Northstar Cloud",
              invoice_number: "INV-AT-1",
              currency_code: "USD",
              total_amount: "660.00",
              linked_bill_id: "bill-1",
              duplicate_bill_id: null,
            },
          ],
          model: "openrouter/free",
          created_at: new Date().toISOString(),
        },
        {
          id: "ma2",
          session_id: "sess-att",
          role: "assistant",
          content: "Created draft bill BILL-2026-00012 for $660.00 USD.",
          spoken_summary: "Created draft bill BILL-2026-00012 for $660.00 USD.",
          actions_summary: [
            { action: "Created Draft Supplier Bill from Attachment", success: true },
          ],
          model: "openrouter/free",
          created_at: new Date().toISOString(),
        },
      ],
    });
    const sendSpy = vi.spyOn(api, "sendAiChat").mockResolvedValue({
      session: {
        id: "sess-att",
        tenant_id: "t1",
        organization_id: "o1",
        user_id: "u1",
        title: "Push attached bill",
        model: "openrouter/free",
        created_at: new Date().toISOString(),
        updated_at: new Date().toISOString(),
      },
      user_message: {
        id: "ma1",
        session_id: "sess-att",
        role: "user",
        content: "Push this attached bill into our system as a draft supplier bill.",
        actions_summary: [],
        attachments: [
          {
            document_id: "doc-1",
            file_name: "vendor_invoice.txt",
            mime_type: "text/plain",
            file_size: 245,
            ocr_status: "converted_to_bill",
            supplier_name: "Northstar Cloud",
            invoice_number: "INV-AT-1",
            currency_code: "USD",
            total_amount: "660.00",
            linked_bill_id: "bill-1",
            duplicate_bill_id: null,
          },
        ],
        model: "openrouter/free",
        created_at: new Date().toISOString(),
      },
      assistant_message: {
        id: "ma2",
        session_id: "sess-att",
        role: "assistant",
        content: "Created draft bill BILL-2026-00012 for $660.00 USD.",
        spoken_summary: "Created draft bill BILL-2026-00012 for $660.00 USD.",
        actions_summary: [
          { action: "Created Draft Supplier Bill from Attachment", success: true },
        ],
        model: "openrouter/free",
        created_at: new Date().toISOString(),
      },
      actions_summary: [
        { action: "Created Draft Supplier Bill from Attachment", success: true },
      ],
      mutations_performed: true,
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

    const fileInput = await screen.findByLabelText("Upload attachment file");
    const sampleFile = new File(["Vendor: Northstar Cloud\nTotal: $660.00"], "vendor_invoice.txt", {
      type: "text/plain",
    });
    fireEvent.change(fileInput, { target: { files: [sampleFile] } });

    expect(await screen.findByText("vendor_invoice.txt")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Push to Bill" }));
    fireEvent.click(screen.getByRole("button", { name: "Send message" }));

    await waitFor(() =>
      expect(sendSpy).toHaveBeenCalledWith(
        "o1",
        expect.objectContaining({
          message: "Push this attached bill into our system as a draft supplier bill.",
          attachment: expect.objectContaining({
            file_name: "vendor_invoice.txt",
            mime_type: "text/plain",
            category: "supplier_invoice",
          }),
        })
      )
    );

    expect(await screen.findByText("Pushed to Bill")).toBeInTheDocument();
    expect(await screen.findByText(/Created draft bill BILL-2026-00012/)).toBeInTheDocument();
  });
});
