import { useEffect, useMemo, useRef, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  AudioLines,
  Bot,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  FileSpreadsheet,
  FileText,
  Image as ImageIcon,
  MessageSquarePlus,
  Mic,
  MicOff,
  Paperclip,
  Send,
  Settings2,
  Shield,
  Sparkles,
  Square,
  Trash2,
  Upload,
  Volume2,
  Wrench,
  X,
  XCircle,
} from "lucide-react";
import { api, ApiError } from "../services/api";
import { useActiveOrg } from "../hooks/useActiveOrg";
import { useAuth } from "../hooks/useAuth";
import { useI18n } from "../hooks/useI18n";
import { useVoiceChat } from "../hooks/useVoiceChat";
import { fileToBase64, formatFileSize } from "../utils/file";
import type {
  AiActionSummary,
  AiChatAttachment,
  AiChatMessage,
  ChatAttachmentUpload,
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

function ActionSummaryList({ actions }: { actions: AiActionSummary[] }) {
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
          {actions.length} accounting {actions.length === 1 ? "action" : "actions"} completed
        </span>
      </button>

      {expanded && (
        <div className="mt-2 space-y-1.5">
          {actions.map((act, idx) => (
            <div
              key={`${act.action}-${idx}`}
              className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-subtle)]/70 px-2.5 py-1.5 text-xs flex items-center justify-between gap-2"
            >
              <span className="font-medium text-[var(--text-primary)] inline-flex items-center gap-1.5">
                {act.success ? (
                  <CheckCircle2 className="w-3.5 h-3.5 text-emerald-500 shrink-0" />
                ) : (
                  <XCircle className="w-3.5 h-3.5 text-rose-500 shrink-0" />
                )}
                {act.action}
              </span>
              <Badge variant={act.success ? "success" : "danger"}>
                {act.success ? "done" : "failed"}
              </Badge>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

interface PendingAttachment extends ChatAttachmentUpload {
  file_size: number;
}

const MAX_CHAT_ATTACHMENT_BYTES = 15 * 1024 * 1024;
const ALLOWED_CHAT_ATTACHMENT_EXTS = new Set([
  "pdf",
  "png",
  "jpg",
  "jpeg",
  "webp",
  "tif",
  "tiff",
  "heic",
  "txt",
  "csv",
  "json",
]);

function AttachmentChip({
  att,
  inUserBubble = false,
}: {
  att: AiChatAttachment;
  inUserBubble?: boolean;
}) {
  const isImage = att.mime_type.startsWith("image/");
  return (
    <div
      className={`rounded-xl border px-3 py-2 text-xs flex items-center justify-between gap-3 ${
        inUserBubble
          ? "bg-white/15 border-white/25 text-white"
          : "bg-[var(--bg-surface)] border-[var(--border-subtle)] text-[var(--text-primary)]"
      }`}
    >
      <div className="flex items-center gap-2.5 min-w-0">
        <div
          className={`w-7 h-7 rounded-lg flex items-center justify-center shrink-0 ${
            inUserBubble ? "bg-white/20 text-white" : "bg-brand-50 text-brand-600 dark:bg-brand-500/15 dark:text-brand-300"
          }`}
        >
          {isImage ? <ImageIcon className="w-4 h-4" /> : <FileText className="w-4 h-4" />}
        </div>
        <div className="min-w-0">
          <div className="font-medium truncate">{att.file_name}</div>
          <div className={`text-[11px] truncate ${inUserBubble ? "text-white/80" : "text-[var(--text-muted)]"}`}>
            {formatFileSize(att.file_size)}
            {att.supplier_name ? ` • ${att.supplier_name}` : ""}
            {att.total_amount ? ` • ${att.total_amount} ${att.currency_code ?? ""}` : ""}
          </div>
        </div>
      </div>
      <Badge
        variant={
          att.linked_bill_id
            ? "success"
            : att.duplicate_bill_id
            ? "warning"
            : "neutral"
        }
      >
        {att.linked_bill_id
          ? "Pushed to Bill"
          : att.duplicate_bill_id
          ? "Duplicate?"
          : att.ocr_status === "extracted" || att.ocr_status === "processed"
          ? "OCR Ready"
          : att.ocr_status}
      </Badge>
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
  const { locale } = useI18n();
  const queryClient = useQueryClient();

  const canChat = hasPermission("ai:chat");
  const canManageConfig = hasPermission("ai:manage");

  const [selectedSessionId, setSelectedSessionId] = useState<string | null>(null);
  const [draft, setDraft] = useState("");
  const [selectedModel, setSelectedModel] = useState("");
  const [executeActions, setExecuteActions] = useState(true);
  const [voiceMode, setVoiceMode] = useState(false);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);
  const [optimisticUserMsg, setOptimisticUserMsg] = useState<string | null>(null);
  const [pendingAttachment, setPendingAttachment] = useState<PendingAttachment | null>(null);
  const [optimisticAttachment, setOptimisticAttachment] = useState<AiChatAttachment | null>(null);
  const [isDraggingFile, setIsDraggingFile] = useState(false);
  const fileInputRef = useRef<HTMLInputElement | null>(null);

  const {
    speechSupported,
    ttsSupported,
    isListening,
    interimTranscript,
    isSpeaking,
    speakingMessageId,
    voiceError,
    dismissVoiceError,
    startListening,
    stopListening,
    speak,
    stopSpeaking,
  } = useVoiceChat(locale);

  const [settingsOpen, setSettingsOpen] = useState(false);
  const [cfgModel, setCfgModel] = useState("");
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
        role: "user",
        content: optimisticUserMsg,
        actions_summary: [],
        attachments: optimisticAttachment ? [optimisticAttachment] : [],
        model: selectedModel || null,
        created_at: new Date().toISOString(),
      },
    ];
  }, [
    sessionDetail?.messages,
    optimisticUserMsg,
    optimisticAttachment,
    selectedSessionId,
    selectedModel,
  ]);

  useEffect(() => {
    if (typeof messagesEndRef.current?.scrollIntoView === "function") {
      messagesEndRef.current.scrollIntoView({ behavior: "smooth" });
    }
  }, [visibleMessages.length]);

  const sendMutation = useMutation({
    mutationFn: (payload: { message: string; attachment?: PendingAttachment | null }) =>
      api.sendAiChat(activeOrgId!, {
        session_id: selectedSessionId ?? undefined,
        message: payload.message,
        model: selectedModel || undefined,
        execute_actions: executeActions,
        voice_mode: voiceMode,
        ...(payload.attachment
          ? {
              attachment: {
                file_name: payload.attachment.file_name,
                mime_type: payload.attachment.mime_type,
                content_base64: payload.attachment.content_base64,
                category: payload.attachment.category,
              },
            }
          : {}),
      }),
    onMutate: ({ message, attachment }) => {
      setErrorMessage(null);
      setOptimisticUserMsg(
        message.trim() ||
          `Attached ${attachment?.file_name ?? "document"} for review.`
      );
      if (attachment) {
        setOptimisticAttachment({
          document_id: "pending",
          file_name: attachment.file_name,
          mime_type: attachment.mime_type ?? "application/octet-stream",
          file_size: attachment.file_size,
          ocr_status: "processing",
        });
      }
      setDraft("");
      setPendingAttachment(null);
    },
    onSuccess: (res: SendAiChatResponse) => {
      setOptimisticUserMsg(null);
      setOptimisticAttachment(null);
      setSelectedSessionId(res.session.id);
      void queryClient.invalidateQueries({ queryKey: ["ai-sessions", activeOrgId] });
      void queryClient.invalidateQueries({
        queryKey: ["ai-session", activeOrgId, res.session.id],
      });
      if (voiceMode) {
        const narration =
          res.assistant_message.spoken_summary?.trim() || res.assistant_message.content;
        speak(narration, res.assistant_message.id);
      }
      if (res.mutations_performed || (res.user_message.attachments?.length ?? 0) > 0) {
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
      setOptimisticAttachment(null);
      setDraft(vars.message);
      if (vars.attachment) {
        setPendingAttachment(vars.attachment);
      }
      setErrorMessage(
        err instanceof ApiError ? err.message : "Unable to reach AI Financial Assistant"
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
        temperature: cfgTemp,
        max_tokens: Number(cfgMaxTokens) || 2048,
        allow_tool_execution: cfgAllowTools,
        custom_system_prompt: cfgPrompt,
      }),
    onSuccess: () => {
      setSettingsSavedMsg("AI Assistant preferences saved.");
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

  const modelOptions = aiConfig?.available_models ?? [];
  const starterPrompts = aiConfig?.starter_prompts ?? [];

  const handleAttachFile = async (file: File | null | undefined) => {
    if (!file) return;
    setErrorMessage(null);
    const ext = file.name.split(".").pop()?.toLowerCase() ?? "";
    if (!ALLOWED_CHAT_ATTACHMENT_EXTS.has(ext)) {
      setErrorMessage(
        `Unsupported attachment format '.${ext || "unknown"}'. Supported: PDF, PNG, JPG, WEBP, TIFF, TXT, CSV, JSON.`
      );
      return;
    }
    if (file.size > MAX_CHAT_ATTACHMENT_BYTES) {
      setErrorMessage("Attachment exceeds the 15 MB limit.");
      return;
    }
    try {
      const content_base64 = await fileToBase64(file);
      setPendingAttachment({
        file_name: file.name,
        mime_type: file.type || undefined,
        content_base64,
        category: "supplier_invoice",
        file_size: file.size,
      });
    } catch {
      setErrorMessage("Unable to read the selected attachment file.");
    }
  };

  const handleSend = (text?: string) => {
    const content = (text ?? draft).trim();
    const att = text === undefined ? pendingAttachment : null;
    if ((!content && !att) || !activeOrgId || sendMutation.isPending) return;
    stopSpeaking();
    sendMutation.mutate({ message: content, attachment: att });
  };

  const handleToggleVoiceMode = () => {
    if (voiceMode) {
      stopListening();
      stopSpeaking();
      setVoiceMode(false);
    } else {
      dismissVoiceError();
      setVoiceMode(true);
    }
  };

  const handleToggleMic = () => {
    if (isListening) {
      stopListening();
      return;
    }
    if (!voiceMode) {
      setVoiceMode(true);
    }
    startListening({
      onInterim: (live) => {
        setDraft(live);
      },
      onFinal: (finalText) => {
        setDraft(finalText);
        if (activeOrgId && !sendMutation.isPending) {
          sendMutation.mutate({ message: finalText });
        }
      },
    });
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
          Your role does not currently have permission to access AI Assistant.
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
          <div className="p-3 border-t border-[var(--border-subtle)] text-[11px] text-[var(--text-muted)] flex items-center justify-between">
            <span className="inline-flex items-center gap-1.5">
              <Sparkles className="w-3 h-3 text-brand-500" /> AI Engine
            </span>
            <Badge variant={aiConfig?.assistant_ready ? "success" : "warning"}>
              {aiConfig?.assistant_ready ? "Ready" : "Unavailable"}
            </Badge>
          </div>
        </aside>
      )}

      {/* Main Gemini-Style Conversation Pane */}
      <div
        className="flex-1 flex flex-col min-w-0 relative"
        onDragOver={(e) => {
          e.preventDefault();
          if (!isDraggingFile) setIsDraggingFile(true);
        }}
        onDragLeave={(e) => {
          if (e.currentTarget.contains(e.relatedTarget as Node | null)) return;
          setIsDraggingFile(false);
        }}
        onDrop={(e) => {
          e.preventDefault();
          setIsDraggingFile(false);
          const dropped = e.dataTransfer?.files?.[0];
          void handleAttachFile(dropped);
        }}
      >
        {isDraggingFile && (
          <div className="absolute inset-2 z-20 rounded-2xl border-2 border-dashed border-brand-500 bg-brand-50/90 dark:bg-brand-950/85 backdrop-blur-xs flex flex-col items-center justify-center gap-2 pointer-events-none">
            <Upload className="w-8 h-8 text-brand-600 dark:text-brand-300" />
            <div className="text-sm font-semibold text-brand-800 dark:text-brand-200">
              Drop bill, invoice, or receipt to attach
            </div>
            <div className="text-xs text-[var(--text-secondary)]">
              Supports PDF, PNG, JPG, WEBP, TXT, CSV, JSON (OCR runs automatically on backend)
            </div>
          </div>
        )}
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
              aria-label="AI Assistant Model"
              value={selectedModel}
              onChange={(e) => setSelectedModel(e.target.value)}
              className="h-8 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-subtle)] px-2.5 text-xs font-medium text-[var(--text-primary)] focus:outline-none focus:ring-2 focus:ring-brand-500/30 max-w-[215px]"
            >
              {modelOptions.map((m) => (
                <option key={m.id} value={m.id}>
                  {m.label}
                </option>
              ))}
            </select>

            <button
              type="button"
              onClick={handleToggleVoiceMode}
              aria-pressed={voiceMode}
              title="Toggle hands-free voice input & spoken AI replies"
              className={`h-8 px-2.5 rounded-lg border text-xs font-medium inline-flex items-center gap-1.5 transition-colors ${
                voiceMode
                  ? "bg-indigo-50 text-indigo-700 border-indigo-200 dark:bg-indigo-500/15 dark:text-indigo-300 dark:border-indigo-500/30"
                  : "bg-[var(--bg-subtle)] text-[var(--text-secondary)] border-[var(--border-subtle)] hover:text-[var(--text-primary)]"
              }`}
            >
              <AudioLines className={`w-3.5 h-3.5 ${isListening || isSpeaking ? "animate-pulse" : ""}`} />
              {voiceMode ? "Voice On" : "Voice"}
            </button>

            <button
              type="button"
              onClick={() => setExecuteActions((prev) => !prev)}
              title="Toggle whether assistant can run accounting tasks or only answer read-only questions"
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
                aria-label="AI Assistant Settings"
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
                  Live double-entry financial analysis, reporting, and authorized task execution
                  for <strong className="text-[var(--text-primary)]">{activeOrg?.name}</strong>.
                </p>
              </div>

              {starterPrompts.length > 0 && (
                <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
                  {starterPrompts.map((item) => (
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
              )}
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
                        <div className="space-y-2">
                          {msg.attachments && msg.attachments.length > 0 && (
                            <div className="space-y-1.5">
                              {msg.attachments.map((att) => (
                                <AttachmentChip key={att.document_id} att={att} inUserBubble />
                              ))}
                            </div>
                          )}
                          <p className="text-sm whitespace-pre-wrap leading-relaxed">{msg.content}</p>
                        </div>
                      ) : (
                        <>
                          <FormattedAssistantText content={msg.content} />
                          <div className="mt-2 pt-2 border-t border-[var(--border-subtle)] flex items-center justify-between gap-2 flex-wrap">
                            <div className="flex-1 min-w-0">
                              <ActionSummaryList actions={msg.actions_summary} />
                            </div>
                            {ttsSupported && (
                              <button
                                type="button"
                                aria-label={
                                  isSpeaking && speakingMessageId === msg.id
                                    ? "Stop reading aloud"
                                    : "Listen to response"
                                }
                                onClick={() => {
                                  if (isSpeaking && speakingMessageId === msg.id) {
                                    stopSpeaking();
                                  } else {
                                    const narration =
                                      msg.spoken_summary?.trim() || msg.content;
                                    speak(narration, msg.id);
                                  }
                                }}
                                className="inline-flex items-center gap-1 px-2 py-1 rounded-md text-[11px] font-medium text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-hover)] transition-colors shrink-0"
                              >
                                {isSpeaking && speakingMessageId === msg.id ? (
                                  <>
                                    <Square className="w-3 h-3 text-rose-500" />
                                    Stop
                                  </>
                                ) : (
                                  <>
                                    <Volume2 className="w-3.5 h-3.5 text-brand-500" />
                                    Listen
                                  </>
                                )}
                              </button>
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
                    Analyzing financial books...
                  </div>
                </div>
              )}
              <div ref={messagesEndRef} />
            </div>
          )}
        </div>

        {/* Prompt Input Dock */}
        <div className="p-3 sm:p-4 border-t border-[var(--border-subtle)] bg-[var(--bg-surface)] space-y-2.5">
          {voiceError && (
            <div className="max-w-3xl mx-auto">
              <Alert
                tone="warning"
                action={
                  <button
                    type="button"
                    onClick={dismissVoiceError}
                    className="text-xs underline"
                  >
                    Dismiss
                  </button>
                }
              >
                {voiceError}
              </Alert>
            </div>
          )}

          {(isListening || isSpeaking) && (
            <div className="max-w-3xl mx-auto flex items-center justify-between gap-3 px-3 py-2 rounded-xl border border-indigo-200 dark:border-indigo-500/30 bg-indigo-50/70 dark:bg-indigo-500/10 text-xs">
              <div className="flex items-center gap-2 min-w-0">
                {isListening ? (
                  <>
                    <span className="w-2 h-2 rounded-full bg-rose-500 animate-ping shrink-0" />
                    <span className="font-medium text-indigo-800 dark:text-indigo-200 shrink-0">
                      Listening...
                    </span>
                    <span className="truncate text-[var(--text-secondary)]">
                      {interimTranscript || "Speak your accounting question or command"}
                    </span>
                  </>
                ) : (
                  <>
                    <AudioLines className="w-4 h-4 text-indigo-600 dark:text-indigo-300 animate-pulse shrink-0" />
                    <span className="font-medium text-indigo-800 dark:text-indigo-200">
                      Speaking financial response...
                    </span>
                  </>
                )}
              </div>
              <button
                type="button"
                onClick={isListening ? stopListening : stopSpeaking}
                className="inline-flex items-center gap-1 px-2.5 py-1 rounded-md bg-white dark:bg-slate-900 border border-[var(--border-subtle)] text-[var(--text-primary)] font-medium hover:bg-[var(--bg-hover)] shrink-0"
              >
                <Square className="w-3 h-3 text-rose-500" />
                {isListening ? "Stop Mic" : "Stop Audio"}
              </button>
            </div>
          )}

          {pendingAttachment && (
            <div className="max-w-3xl mx-auto rounded-xl border border-brand-200 dark:border-brand-500/30 bg-brand-50/60 dark:bg-brand-500/10 px-3 py-2 flex flex-wrap items-center justify-between gap-2 text-xs">
              <div className="flex items-center gap-2 min-w-0">
                <Paperclip className="w-4 h-4 text-brand-600 dark:text-brand-300 shrink-0" />
                <span className="font-medium text-[var(--text-primary)] truncate">
                  {pendingAttachment.file_name}
                </span>
                <span className="text-[var(--text-muted)] shrink-0">
                  ({formatFileSize(pendingAttachment.file_size)})
                </span>
              </div>
              <div className="flex items-center gap-1.5 flex-wrap">
                <button
                  type="button"
                  onClick={() =>
                    setDraft("What are the vendor, line items, tax, and total on this attachment?")
                  }
                  className="px-2 py-1 rounded-md border border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[11px] font-medium text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                >
                  Summarize
                </button>
                <button
                  type="button"
                  onClick={() =>
                    setDraft("Push this attached bill into our system as a draft supplier bill.")
                  }
                  className="px-2 py-1 rounded-md border border-emerald-200 dark:border-emerald-500/30 bg-emerald-50 dark:bg-emerald-500/15 text-[11px] font-medium text-emerald-700 dark:text-emerald-300 hover:brightness-95"
                >
                  Push to Bill
                </button>
                <button
                  type="button"
                  aria-label="Remove attachment"
                  onClick={() => setPendingAttachment(null)}
                  className="p-1 rounded hover:bg-[var(--bg-hover)] text-[var(--text-muted)] hover:text-rose-500"
                >
                  <X className="w-3.5 h-3.5" />
                </button>
              </div>
            </div>
          )}

          <input
            ref={fileInputRef}
            type="file"
            aria-label="Upload attachment file"
            accept=".pdf,.png,.jpg,.jpeg,.webp,.tif,.tiff,.heic,.txt,.csv,.json"
            className="hidden"
            onChange={(e) => {
              const file = e.target.files?.[0];
              void handleAttachFile(file);
              e.target.value = "";
            }}
          />

          <form
            onSubmit={(e) => {
              e.preventDefault();
              handleSend();
            }}
            className="max-w-3xl mx-auto flex items-end gap-2"
          >
            <button
              type="button"
              onClick={() => fileInputRef.current?.click()}
              disabled={sendMutation.isPending}
              aria-label="Attach bill or receipt"
              title="Attach invoice, bill, or receipt (PDF, PNG, JPG, TXT, CSV, JSON)"
              className="h-[44px] w-[44px] rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-hover)] inline-flex items-center justify-center transition-colors shrink-0 disabled:opacity-50"
            >
              <Paperclip className="w-4 h-4" />
            </button>
            <Textarea
              rows={2}
              value={draft}
              onChange={(e) => setDraft(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && !e.shiftKey) {
                  e.preventDefault();
                  handleSend();
                }
              }}
              placeholder={
                pendingAttachment
                  ? `Ask about ${pendingAttachment.file_name} or tell me to push it into the system...`
                  : voiceMode
                  ? "Voice Mode active — tap the mic to speak, or type your question..."
                  : "Ask about revenue, Balance Sheet, overdue bills, tax, or attach a bill..."
              }
              className="flex-1 resize-none min-h-[44px] max-h-36"
            />
            <button
              type="button"
              onClick={handleToggleMic}
              disabled={sendMutation.isPending}
              aria-label={isListening ? "Stop voice input" : "Start voice input"}
              aria-pressed={isListening}
              title={
                speechSupported
                  ? isListening
                    ? "Stop listening"
                    : "Speak with microphone"
                  : "Voice dictation requires Chrome, Edge, or Safari"
              }
              className={`h-[44px] w-[44px] rounded-xl border inline-flex items-center justify-center transition-all shrink-0 ${
                isListening
                  ? "bg-rose-600 text-white border-rose-600 shadow-sm animate-pulse"
                  : "border-[var(--border-subtle)] bg-[var(--bg-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
              } disabled:opacity-50`}
            >
              {isListening ? <MicOff className="w-4 h-4" /> : <Mic className="w-4 h-4" />}
            </button>
            <Button
              type="submit"
              loading={sendMutation.isPending}
              disabled={!draft.trim() && !pendingAttachment}
              icon={<Send className="w-4 h-4" />}
              aria-label="Send message"
            >
              Send
            </Button>
          </form>
        </div>
      </div>

      {/* Assistant Preferences Modal (No API Keys or Provider Internals) */}
      <Modal
        open={settingsOpen}
        onClose={() => setSettingsOpen(false)}
        title="AI Assistant Preferences"
        subtitle={`Configure default assistant behavior for ${activeOrg?.name ?? "this organization"}.`}
        maxWidth="max-w-lg"
      >
        <div className="space-y-4">
          {settingsSavedMsg && <Alert tone="success">{settingsSavedMsg}</Alert>}
          <Field label="Default Assistant Model">
            <Select value={cfgModel} onChange={(e) => setCfgModel(e.target.value)}>
              {modelOptions.map((m) => (
                <option key={m.id} value={m.id}>
                  {m.label}
                </option>
              ))}
            </Select>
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
