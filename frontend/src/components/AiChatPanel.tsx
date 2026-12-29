import { useEffect, useMemo, useRef, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Bot,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  Coins,
  FileSpreadsheet,
  KeyRound,
  MessageSquarePlus,
  Send,
  Settings2,
  Shield,
  Sparkles,
  Trash2,
  Wrench,
  X,
  XCircle,
} from "lucide-react";
import { api, ApiError } from "../services/api";
import { useActiveOrg } from "../hooks/useActiveOrg";
import { useAuth } from "../hooks/useAuth";
import type {
  AiActionTrace,
  AiChatMessage,
  SendAiChatResponse,
} from "../types/api";
import {
  Alert,
  Badge,
  Button,
  Field,
  Input,
  Modal,
  Select,
  Textarea,
} from "./ui";

const DEFAULT_MODEL_OPTIONS = [
  { id: "openrouter/free", label: "OpenRouter Free Auto-Router (:free)" },
  { id: "google/gemma-4-31b-it:free", label: "Gemma 4 31B (:free via OpenRouter)" },
  { id: "openai/gpt-4o", label: "GPT-4o (OpenAI via OpenRouter)" },
  { id: "google/gemini-2.5-pro", label: "Gemini 2.5 Pro (Google via OpenRouter)" },
  { id: "google/gemini-2.5-flash", label: "Gemini 2.5 Flash (Google via OpenRouter)" },
  { id: "anthropic/claude-sonnet-4", label: "Claude Sonnet 4 (Anthropic via OpenRouter)" },
  { id: "openai/gpt-4o-mini", label: "GPT-4o Mini (OpenAI via OpenRouter)" },
];

const STARTER_PROMPTS = [
  {
    title: "Financial Snapshot",
    prompt:
      "Summarize our total revenue, expenses, net profit, cash position, and Trial Balance health.",
    tag: "Analysis",
  },
  {
    title: "Balance Sheet Check",
    prompt:
      "Fetch the Balance Sheet as of 2026-12-31 and verify that Assets = Liabilities + Equity.",
    tag: "Report",
  },
  {
    title: "Open AR & AP",
    prompt:
      "List unpaid customer invoices and open supplier bills, and highlight overdue amounts.",
    tag: "Cash Flow",
  },
  {
    title: "Create Customer & Quote",
    prompt:
      "Create a customer named Northwind Robotics (code NW-01) and tell me their assigned ID.",
    tag: "Task",
  },
  {
    title: "FX Conversion",
    prompt: "Convert 2,500 EUR into our company's base currency using current exchange rates.",
    tag: "FX",
  },
  {
    title: "Audit Readiness",
    prompt:
      "Run an audit health check on the active company and summarize any open findings.",
    tag: "Audit",
  },
];

function renderInlineMarkdown(text: string): React.ReactNode[] {
  const tokens = text.split(/(\*\*[^*]+\*\*|`[^`]+`)/g);
  return tokens.map((tok, i) => {
    if (tok.startsWith("**") && tok.endsWith("**") && tok.length > 4) {
      return (
        <strong key={i} className="font-semibold text-[var(--text-primary)]">
          {tok.slice(2, -2)}
        </strong>
      );
    }
    if (tok.startsWith("`") && tok.endsWith("`") && tok.length > 2) {
      return (
        <code
          key={i}
          className="px-1.5 py-0.5 rounded bg-[var(--bg-subtle)] border border-[var(--border-subtle)] font-mono text-[12px] text-brand-700 dark:text-brand-300"
        >
          {tok.slice(1, -1)}
        </code>
      );
    }
    return <span key={i}>{tok}</span>;
  });
}

function FormattedAssistantText({ content }: { content: string }) {
  const lines = content.split("\n");
  const blocks: React.ReactNode[] = [];
  let i = 0;

  while (i < lines.length) {
    const line = lines[i];
    const trimmed = line.trim();

    if (!trimmed) {
      i += 1;
      continue;
    }

    // Markdown table block
    if (trimmed.startsWith("|") && i + 1 < lines.length && lines[i + 1].trim().startsWith("|")) {
      const tableLines: string[] = [];
      while (i < lines.length && lines[i].trim().startsWith("|")) {
        tableLines.push(lines[i].trim());
        i += 1;
      }
      const rows = tableLines
        .filter((l) => !/^\|[\s\-:|]+\|$/.test(l))
        .map((l) =>
          l
            .slice(1, -1)
            .split("|")
            .map((c) => c.trim())
        );
      if (rows.length > 0) {
        const [header, ...bodyRows] = rows;
        blocks.push(
          <div
            key={`tbl-${i}`}
            className="my-2 overflow-x-auto rounded-lg border border-[var(--border-subtle)]"
          >
            <table className="w-full text-xs text-left border-collapse">
              <thead className="bg-[var(--bg-subtle)] text-[var(--text-secondary)]">
                <tr>
                  {header.map((h, idx) => (
                    <th key={idx} className="px-2.5 py-1.5 font-semibold border-b border-[var(--border-subtle)]">
                      {renderInlineMarkdown(h)}
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {bodyRows.map((row, rIdx) => (
                  <tr key={rIdx} className="border-b last:border-b-0 border-[var(--border-subtle)]">
                    {row.map((cell, cIdx) => (
                      <td key={cIdx} className="px-2.5 py-1.5 text-[var(--text-primary)]">
                        {renderInlineMarkdown(cell)}
                      </td>
                    ))}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        );
      }
      continue;
    }

    // Headings
    if (trimmed.startsWith("### ")) {
      blocks.push(
        <h4 key={`h3-${i}`} className="text-xs font-bold uppercase tracking-wider text-[var(--text-muted)] mt-3 mb-1">
          {renderInlineMarkdown(trimmed.slice(4))}
        </h4>
      );
      i += 1;
      continue;
    }
    if (trimmed.startsWith("## ") || trimmed.startsWith("# ")) {
      const text = trimmed.replace(/^#+\s+/, "");
      blocks.push(
        <h3 key={`h2-${i}`} className="text-sm font-semibold text-[var(--text-primary)] mt-3 mb-1">
          {renderInlineMarkdown(text)}
        </h3>
      );
      i += 1;
      continue;
    }

    // Bullet list
    if (/^[-*]\s+/.test(trimmed)) {
      const items: string[] = [];
      while (i < lines.length && /^[-*]\s+/.test(lines[i].trim())) {
        items.push(lines[i].trim().replace(/^[-*]\s+/, ""));
        i += 1;
      }
      blocks.push(
        <ul key={`ul-${i}`} className="list-disc pl-5 space-y-1 my-1.5 text-sm">
          {items.map((it, idx) => (
            <li key={idx} className="leading-relaxed">
              {renderInlineMarkdown(it)}
            </li>
          ))}
        </ul>
      );
      continue;
    }

    // Numbered list
    if (/^\d+\.\s+/.test(trimmed)) {
      const items: string[] = [];
      while (i < lines.length && /^\d+\.\s+/.test(lines[i].trim())) {
        items.push(lines[i].trim().replace(/^\d+\.\s+/, ""));
        i += 1;
      }
      blocks.push(
        <ol key={`ol-${i}`} className="list-decimal pl-5 space-y-1 my-1.5 text-sm">
          {items.map((it, idx) => (
            <li key={idx} className="leading-relaxed">
              {renderInlineMarkdown(it)}
            </li>
          ))}
        </ol>
      );
      continue;
    }

    blocks.push(
      <p key={`p-${i}`} className="text-sm leading-relaxed my-1">
        {renderInlineMarkdown(line)}
      </p>
    );
    i += 1;
  }

  return <div className="space-y-0.5 text-[var(--text-primary)]">{blocks}</div>;
}

function ActionTraceList({ actions }: { actions: AiActionTrace[] }) {
  const [expanded, setExpanded] = useState(false);
  if (!actions || actions.length === 0) return null;

  return (
    <div className="mt-2.5 pt-2 border-t border-[var(--border-subtle)]">
      <button
        type="button"
        onClick={() => setExpanded((prev) => !prev)}
        className="inline-flex items-center gap-1.5 text-[11px] font-medium text-[var(--text-secondary)] hover:text-[var(--text-primary)] transition-colors"
      >
        {expanded ? (
          <ChevronDown className="w-3.5 h-3.5" />
        ) : (
          <ChevronRight className="w-3.5 h-3.5" />
        )}
        <Wrench className="w-3 h-3 text-brand-500" />
        <span>
          {actions.length} tool {actions.length === 1 ? "action" : "actions"} executed
        </span>
      </button>

      {expanded && (
        <div className="mt-2 space-y-1.5">
          {actions.map((act, idx) => (
            <div
              key={`${act.tool_name}-${idx}`}
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-subtle)]/70 p-2 text-[11px]"
            >
              <div className="flex items-center justify-between gap-2">
                <span className="font-mono font-semibold text-[var(--text-primary)] inline-flex items-center gap-1.5">
                  {act.success ? (
                    <CheckCircle2 className="w-3.5 h-3.5 text-emerald-500 shrink-0" />
                  ) : (
                    <XCircle className="w-3.5 h-3.5 text-rose-500 shrink-0" />
                  )}
                  {act.tool_name}
                </span>
                <Badge variant={act.success ? "success" : "danger"}>
                  {act.success ? "ok" : "error"}
                </Badge>
              </div>
              <div className="mt-1 font-mono text-[10px] text-[var(--text-muted)] break-all">
                args: {JSON.stringify(act.arguments)}
              </div>
              <div className="mt-1 font-mono text-[10px] text-[var(--text-secondary)] break-all line-clamp-3">
                {act.result_preview}
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

export function AiChatPanel({
  mode = "page",
  onClose,
}: {
  mode?: "page" | "drawer";
  onClose?: () => void;
}) {
  const { activeOrg, activeOrgId } = useActiveOrg();
  const { hasPermission } = useAuth();
  const queryClient = useQueryClient();

  const canChat = hasPermission("ai:chat");
  const canManageConfig = hasPermission("ai:manage");

  const [selectedSessionId, setSelectedSessionId] = useState<string | null>(null);
  const [draft, setDraft] = useState("");
  const [selectedModel, setSelectedModel] = useState("openai/gpt-4o");
  const [executeActions, setExecuteActions] = useState(true);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);
  const [optimisticUserMsg, setOptimisticUserMsg] = useState<string | null>(null);

  const [settingsOpen, setSettingsOpen] = useState(false);
  const [cfgModel, setCfgModel] = useState("openai/gpt-4o");
  const [cfgApiKey, setCfgApiKey] = useState("");
  const [cfgTemp, setCfgTemp] = useState("0.20");
  const [cfgMaxTokens, setCfgMaxTokens] = useState("2048");
  const [cfgAllowTools, setCfgAllowTools] = useState(true);
  const [cfgPrompt, setCfgPrompt] = useState("");
  const [settingsSavedMsg, setSettingsSavedMsg] = useState<string | null>(null);

  const messagesEndRef = useRef<HTMLDivElement | null>(null);

  const { data: aiConfig } = useQuery({
    queryKey: ["ai-config", activeOrgId],
    queryFn: () => api.getAiConfig(activeOrgId!),
    enabled: Boolean(activeOrgId) && canChat,
  });

  useEffect(() => {
    if (aiConfig) {
      setSelectedModel(aiConfig.default_model);
      setCfgModel(aiConfig.default_model);
      setCfgTemp(aiConfig.temperature);
      setCfgMaxTokens(String(aiConfig.max_tokens));
      setCfgAllowTools(aiConfig.allow_tool_execution);
      setCfgPrompt(aiConfig.custom_system_prompt ?? "");
      setExecuteActions(aiConfig.allow_tool_execution);
    }
  }, [aiConfig]);

  // Reset active session when switching company
  useEffect(() => {
    setSelectedSessionId(null);
    setErrorMessage(null);
  }, [activeOrgId]);

  const { data: sessions } = useQuery({
    queryKey: ["ai-sessions", activeOrgId],
    queryFn: () => api.listAiSessions(activeOrgId!),
    enabled: Boolean(activeOrgId) && canChat,
  });

  const { data: sessionDetail } = useQuery({
    queryKey: ["ai-session", activeOrgId, selectedSessionId],
    queryFn: () => api.getAiSession(activeOrgId!, selectedSessionId!),
    enabled: Boolean(activeOrgId && selectedSessionId && canChat),
  });

  const visibleMessages: AiChatMessage[] = useMemo(() => {
    const base = sessionDetail?.messages ?? [];
    if (!optimisticUserMsg) return base;
    return [
      ...base,
      {
        id: "optimistic-user",
        session_id: selectedSessionId ?? "pending",
        tenant_id: "",
        organization_id: activeOrgId ?? "",
        role: "user",
        content: optimisticUserMsg,
        actions_executed: [],
        token_usage: null,
        model: selectedModel,
        created_at: new Date().toISOString(),
      },
    ];
  }, [sessionDetail?.messages, optimisticUserMsg, selectedSessionId, activeOrgId, selectedModel]);

  useEffect(() => {
    if (typeof messagesEndRef.current?.scrollIntoView === "function") {
      messagesEndRef.current.scrollIntoView({ behavior: "smooth" });
    }
  }, [visibleMessages.length]);

  const sendMutation = useMutation({
    mutationFn: (payload: { message: string }) =>
      api.sendAiChat(activeOrgId!, {
        session_id: selectedSessionId ?? undefined,
        message: payload.message,
        model: selectedModel,
        execute_actions: executeActions,
      }),
    onMutate: ({ message }) => {
      setErrorMessage(null);
      setOptimisticUserMsg(message);
      setDraft("");
    },
    onSuccess: (res: SendAiChatResponse) => {
      setOptimisticUserMsg(null);
      setSelectedSessionId(res.session.id);
      void queryClient.invalidateQueries({ queryKey: ["ai-sessions", activeOrgId] });
      void queryClient.invalidateQueries({
        queryKey: ["ai-session", activeOrgId, res.session.id],
      });
      // If any mutating tool ran, refresh accounting queries across open views
      if (res.actions_executed.some((a) => a.success)) {
        void queryClient.invalidateQueries({
          predicate: (q) => {
            const k = String(q.queryKey[0] ?? "");
            return !k.startsWith("ai-");
          },
        });
      }
    },
    onError: (err, vars) => {
      setOptimisticUserMsg(null);
      setDraft(vars.message);
      setErrorMessage(
        err instanceof ApiError ? err.message : "Failed to reach OpenRouter AI service"
      );
    },
  });

  const deleteSessionMutation = useMutation({
    mutationFn: (sessionId: string) => api.deleteAiSession(activeOrgId!, sessionId),
    onSuccess: (_res, deletedId) => {
      if (selectedSessionId === deletedId) {
        setSelectedSessionId(null);
      }
      void queryClient.invalidateQueries({ queryKey: ["ai-sessions", activeOrgId] });
    },
  });

  const saveConfigMutation = useMutation({
    mutationFn: () =>
      api.updateAiConfig(activeOrgId!, {
        default_model: cfgModel,
        api_key: cfgApiKey.trim() === "" ? undefined : cfgApiKey.trim(),
        temperature: cfgTemp,
        max_tokens: Number(cfgMaxTokens) || 2048,
        allow_tool_execution: cfgAllowTools,
        custom_system_prompt: cfgPrompt,
      }),
    onSuccess: () => {
      setCfgApiKey("");
      setSettingsSavedMsg("OpenRouter AI settings saved.");
      void queryClient.invalidateQueries({ queryKey: ["ai-config", activeOrgId] });
      setTimeout(() => {
        setSettingsSavedMsg(null);
        setSettingsOpen(false);
      }, 900);
    },
    onError: (err) => {
      setErrorMessage(
        err instanceof ApiError ? err.message : "Unable to save AI settings"
      );
    },
  });

  const modelOptions = aiConfig?.available_models ?? DEFAULT_MODEL_OPTIONS;

  const handleSend = (text?: string) => {
    const content = (text ?? draft).trim();
    if (!content || !activeOrgId || sendMutation.isPending) return;
    sendMutation.mutate({ message: content });
  };

  if (!activeOrgId) {
    return (
      <div className="p-6">
        <Alert tone="warning">
          Select or create an active company first to chat with LedgerAI Assistant.
        </Alert>
      </div>
    );
  }

  if (!canChat) {
    return (
      <div className="p-6">
        <Alert tone="error">
          Your role does not currently have the <code>ai:chat</code> permission.
        </Alert>
      </div>
    );
  }

  return (
    <div
      className={`flex bg-[var(--bg-surface)] border border-[var(--border-subtle)] rounded-2xl overflow-hidden shadow-card ${
        mode === "page" ? "h-[calc(100vh-11.5rem)] min-h-[580px]" : "h-full border-0 rounded-none shadow-none"
      }`}
    >
      {/* Left Conversation History Rail (Full Page Mode) */}
      {mode === "page" && (
        <aside className="hidden md:flex flex-col w-68 lg:w-72 shrink-0 border-r border-[var(--border-subtle)] bg-[var(--bg-subtle)]/40">
          <div className="p-3 border-b border-[var(--border-subtle)]">
            <Button
              variant="primary"
              size="sm"
              className="w-full justify-start"
              icon={<MessageSquarePlus className="w-4 h-4" />}
              onClick={() => {
                setSelectedSessionId(null);
                setErrorMessage(null);
              }}
            >
              New Financial Chat
            </Button>
          </div>
          <div className="flex-1 overflow-y-auto p-2 space-y-1">
            <div className="px-2 py-1 text-[11px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
              Recent Chats ({sessions?.length ?? 0})
            </div>
            {(sessions ?? []).map((sess) => {
              const active = selectedSessionId === sess.id;
              return (
                <div
                  key={sess.id}
                  onClick={() => {
                    setSelectedSessionId(sess.id);
                    setErrorMessage(null);
                  }}
                  className={`group flex items-center justify-between gap-2 px-2.5 py-2 rounded-lg text-xs cursor-pointer transition-colors ${
                    active
                      ? "bg-brand-50 text-brand-700 dark:bg-brand-500/15 dark:text-brand-300 font-medium"
                      : "text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
                  }`}
                >
                  <span className="truncate">{sess.title}</span>
                  <button
                    type="button"
                    aria-label="Delete chat"
                    onClick={(e) => {
                      e.stopPropagation();
                      deleteSessionMutation.mutate(sess.id);
                    }}
                    className="opacity-0 group-hover:opacity-100 p-1 rounded hover:bg-rose-500/10 hover:text-rose-500 transition-opacity"
                  >
                    <Trash2 className="w-3.5 h-3.5" />
                  </button>
                </div>
              );
            })}
            {sessions && sessions.length === 0 && (
              <div className="px-2.5 py-6 text-xs text-[var(--text-muted)] text-center">
                No saved conversations yet for {activeOrg?.code ?? "this company"}.
              </div>
            )}
          </div>
          <div className="p-3 border-t border-[var(--border-subtle)] text-[11px] text-[var(--text-muted)] space-y-1">
            <div className="flex items-center justify-between">
              <span className="inline-flex items-center gap-1">
                <KeyRound className="w-3 h-3" /> OpenRouter
              </span>
              <Badge variant={aiConfig?.has_api_key ? "success" : "warning"}>
                {aiConfig?.has_api_key ? "Connected" : "No Key"}
              </Badge>
            </div>
            {aiConfig?.has_api_key && (
              <div className="text-[10px] truncate">
                Backend-managed ({aiConfig.key_source})
              </div>
            )}
          </div>
        </aside>
      )}

      {/* Main Gemini-Style Conversation Pane */}
      <div className="flex-1 flex flex-col min-w-0">
        {/* Top Controls Bar */}
        <div className="px-4 py-2.5 border-b border-[var(--border-subtle)] flex flex-wrap items-center justify-between gap-2 bg-[var(--bg-surface)]">
          <div className="flex items-center gap-2 min-w-0">
            <div className="w-7 h-7 rounded-lg bg-gradient-to-br from-brand-500 via-indigo-500 to-violet-600 text-white flex items-center justify-center shrink-0 shadow-xs">
              <Sparkles className="w-4 h-4" />
            </div>
            <div className="min-w-0">
              <div className="text-sm font-semibold text-[var(--text-primary)] truncate">
                LedgerAI Chat
              </div>
              <div className="text-[11px] text-[var(--text-muted)] truncate">
                {activeOrg ? `${activeOrg.code} — ${activeOrg.name} (${activeOrg.functional_currency})` : "Active Company"}
              </div>
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            {mode === "drawer" && (
              <Button
                variant="ghost"
                size="sm"
                icon={<MessageSquarePlus className="w-3.5 h-3.5" />}
                onClick={() => {
                  setSelectedSessionId(null);
                  setErrorMessage(null);
                }}
                title="New Chat"
              >
                New
              </Button>
            )}
            <select
              aria-label="OpenRouter Model"
              value={selectedModel}
              onChange={(e) => setSelectedModel(e.target.value)}
              className="h-8 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-subtle)] px-2.5 text-xs font-medium text-[var(--text-primary)] focus:outline-none focus:ring-2 focus:ring-brand-500/30 max-w-[205px]"
            >
              {modelOptions.map((m) => (
                <option key={m.id} value={m.id}>
                  {m.label}
                </option>
              ))}
            </select>

            <button
              type="button"
              onClick={() => setExecuteActions((prev) => !prev)}
              title="Toggle whether AI can run accounting tasks or only answer read-only questions"
              className={`h-8 px-2.5 rounded-lg border text-xs font-medium inline-flex items-center gap-1.5 transition-colors ${
                executeActions
                  ? "bg-emerald-50 text-emerald-700 border-emerald-200 dark:bg-emerald-500/15 dark:text-emerald-300 dark:border-emerald-500/30"
                  : "bg-[var(--bg-subtle)] text-[var(--text-secondary)] border-[var(--border-subtle)]"
              }`}
            >
              <Shield className="w-3.5 h-3.5" />
              {executeActions ? "Ask & Act" : "Read-Only"}
            </button>

            {canManageConfig && (
              <button
                type="button"
                aria-label="AI Provider Settings"
                onClick={() => setSettingsOpen(true)}
                className="h-8 w-8 rounded-lg border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] inline-flex items-center justify-center"
              >
                <Settings2 className="w-4 h-4" />
              </button>
            )}

            {mode === "drawer" && onClose && (
              <button
                type="button"
                aria-label="Close AI Chat"
                onClick={onClose}
                className="h-8 w-8 rounded-lg text-[var(--text-muted)] hover:bg-[var(--bg-hover)] inline-flex items-center justify-center"
              >
                <X className="w-4 h-4" />
              </button>
            )}
          </div>
        </div>

        {/* Messages Canvas */}
        <div className="flex-1 overflow-y-auto px-4 sm:px-6 py-5 space-y-4">
          {errorMessage && (
            <Alert
              tone="error"
              action={
                <button
                  type="button"
                  onClick={() => setErrorMessage(null)}
                  className="text-xs underline"
                >
                  Dismiss
                </button>
              }
            >
              {errorMessage}
            </Alert>
          )}

          {visibleMessages.length === 0 ? (
            <div className="max-w-2xl mx-auto py-6 sm:py-10 space-y-6">
              <div className="text-center space-y-2">
                <div className="w-12 h-12 mx-auto rounded-2xl bg-gradient-to-br from-brand-500 via-indigo-500 to-violet-600 text-white flex items-center justify-center shadow-lg">
                  <Sparkles className="w-6 h-6" />
                </div>
                <h2 className="text-xl font-semibold text-[var(--text-primary)] tracking-tight">
                  Ask anything about your finances or run accounting tasks
                </h2>
                <p className="text-sm text-[var(--text-secondary)] max-w-lg mx-auto">
                  Powered by OpenRouter ({selectedModel}) with live double-entry tool access,
                  RBAC enforcement, and full audit logging for{" "}
                  <strong className="text-[var(--text-primary)]">{activeOrg?.name}</strong>.
                </p>
              </div>

              <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
                {STARTER_PROMPTS.map((item) => (
                  <button
                    key={item.title}
                    type="button"
                    onClick={() => handleSend(item.prompt)}
                    disabled={sendMutation.isPending}
                    className="text-left p-3.5 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-subtle)]/40 hover:bg-[var(--bg-hover)] hover:border-brand-400/60 transition-all group"
                  >
                    <div className="flex items-center justify-between gap-2">
                      <span className="text-xs font-semibold text-[var(--text-primary)] group-hover:text-brand-600 dark:group-hover:text-brand-400">
                        {item.title}
                      </span>
                      <Badge variant="neutral">{item.tag}</Badge>
                    </div>
                    <p className="text-xs text-[var(--text-secondary)] mt-1 line-clamp-2">
                      {item.prompt}
                    </p>
                  </button>
                ))}
              </div>
            </div>
          ) : (
            <div className="max-w-3xl mx-auto space-y-4">
              {visibleMessages.map((msg) => {
                const isUser = msg.role === "user";
                return (
                  <div
                    key={msg.id}
                    className={`flex gap-3 ${isUser ? "justify-end" : "justify-start"}`}
                  >
                    {!isUser && (
                      <div className="w-7 h-7 rounded-lg bg-gradient-to-br from-brand-500 to-indigo-600 text-white flex items-center justify-center shrink-0 mt-0.5">
                        <Bot className="w-4 h-4" />
                      </div>
                    )}
                    <div
                      className={`max-w-[88%] rounded-2xl px-4 py-3 ${
                        isUser
                          ? "bg-brand-600 text-white rounded-br-sm"
                          : "bg-[var(--bg-subtle)]/70 border border-[var(--border-subtle)] rounded-bl-sm"
                      }`}
                    >
                      {isUser ? (
                        <p className="text-sm whitespace-pre-wrap leading-relaxed">{msg.content}</p>
                      ) : (
                        <>
                          <FormattedAssistantText content={msg.content} />
                          <ActionTraceList actions={msg.actions_executed} />
                          <div className="mt-2 flex flex-wrap items-center gap-2 text-[10px] text-[var(--text-muted)]">
                            {msg.model && <span className="font-mono">{msg.model}</span>}
                            {msg.token_usage &&
                              typeof msg.token_usage.total_tokens === "number" && (
                                <span className="inline-flex items-center gap-1 font-mono">
                                  <Coins className="w-3 h-3" />
                                  {msg.token_usage.total_tokens} tokens
                                </span>
                              )}
                          </div>
                        </>
                      )}
                    </div>
                  </div>
                );
              })}

              {sendMutation.isPending && (
                <div className="flex gap-3 justify-start">
                  <div className="w-7 h-7 rounded-lg bg-gradient-to-br from-brand-500 to-indigo-600 text-white flex items-center justify-center shrink-0">
                    <Sparkles className="w-4 h-4 animate-pulse" />
                  </div>
                  <div className="rounded-2xl rounded-bl-sm px-4 py-3 bg-[var(--bg-subtle)]/70 border border-[var(--border-subtle)] text-xs text-[var(--text-secondary)] flex items-center gap-2">
                    <FileSpreadsheet className="w-4 h-4 text-brand-500 animate-pulse" />
                    Querying books &amp; reasoning with {selectedModel}...
                  </div>
                </div>
              )}
              <div ref={messagesEndRef} />
            </div>
          )}
        </div>

        {/* Prompt Input Dock */}
        <div className="p-3 sm:p-4 border-t border-[var(--border-subtle)] bg-[var(--bg-surface)]">
          <form
            onSubmit={(e) => {
              e.preventDefault();
              handleSend();
            }}
            className="max-w-3xl mx-auto flex items-end gap-2"
          >
            <Textarea
              rows={mode === "drawer" ? 2 : 2}
              value={draft}
              onChange={(e) => setDraft(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && !e.shiftKey) {
                  e.preventDefault();
                  handleSend();
                }
              }}
              placeholder="Ask about revenue, Balance Sheet, overdue bills, tax, or tell me to create an invoice, customer, or journal..."
              className="flex-1 resize-none min-h-[44px] max-h-36"
            />
            <Button
              type="submit"
              loading={sendMutation.isPending}
              disabled={!draft.trim()}
              icon={<Send className="w-4 h-4" />}
              aria-label="Send message"
            >
              Send
            </Button>
          </form>
        </div>
      </div>

      {/* OpenRouter Configuration Modal */}
      <Modal
        open={settingsOpen}
        onClose={() => setSettingsOpen(false)}
        title="OpenRouter AI Configuration"
        subtitle={`Configure model, encrypted API key override, and safety controls for ${activeOrg?.name ?? "this organization"}.`}
        maxWidth="max-w-lg"
      >
        <div className="space-y-4">
          {settingsSavedMsg && <Alert tone="success">{settingsSavedMsg}</Alert>}
          <Field label="Default Model">
            <Select value={cfgModel} onChange={(e) => setCfgModel(e.target.value)}>
              {modelOptions.map((m) => (
                <option key={m.id} value={m.id}>
                  {m.label}
                </option>
              ))}
            </Select>
          </Field>
          <Field
            label="Organization OpenRouter API Key (Write-Only Override)"
            hint={
              aiConfig?.has_api_key
                ? `Managed securely on the backend (${aiConfig.key_source}). Leave blank to keep current.`
                : "Stored encrypted on the backend; never returned to the browser."
            }
          >
            <Input
              type="password"
              value={cfgApiKey}
              onChange={(e) => setCfgApiKey(e.target.value)}
              placeholder="Enter backend secret override (write-only)"
            />
          </Field>
          <div className="grid grid-cols-2 gap-3">
            <Field label="Temperature (0.0 – 2.0)">
              <Input
                type="number"
                step="0.05"
                min="0"
                max="2"
                value={cfgTemp}
                onChange={(e) => setCfgTemp(e.target.value)}
              />
            </Field>
            <Field label="Max Response Tokens">
              <Input
                type="number"
                min="128"
                max="32768"
                value={cfgMaxTokens}
                onChange={(e) => setCfgMaxTokens(e.target.value)}
              />
            </Field>
          </div>
          <label className="flex items-center gap-2 text-xs font-medium text-[var(--text-primary)] cursor-pointer">
            <input
              type="checkbox"
              checked={cfgAllowTools}
              onChange={(e) => setCfgAllowTools(e.target.checked)}
              className="rounded border-[var(--border-subtle)]"
            />
            Allow AI Assistant to execute permitted write tasks (invoices, customers, draft journals)
          </label>
          <Field label="Custom Organization Instructions (Optional)">
            <Textarea
              rows={3}
              value={cfgPrompt}
              onChange={(e) => setCfgPrompt(e.target.value)}
              placeholder="e.g. Always report figures using US GAAP terminology and highlight tax compliance notes."
            />
          </Field>
          <div className="flex justify-end gap-2 pt-2">
            <Button variant="outline" onClick={() => setSettingsOpen(false)}>
              Cancel
            </Button>
            <Button
              loading={saveConfigMutation.isPending}
              onClick={() => saveConfigMutation.mutate()}
            >
              Save Settings
            </Button>
          </div>
        </div>
      </Modal>
    </div>
  );
}
