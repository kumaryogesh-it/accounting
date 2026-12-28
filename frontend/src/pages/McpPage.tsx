import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Bot, Check, Copy, KeyRound, ShieldOff } from "lucide-react";
import { api, ApiError } from "../services/api";
import { useAuth } from "../hooks/useAuth";
import {
  Alert,
  Badge,
  Button,
  Card,
  CardBody,
  CardHeader,
  Checkbox,
  DataTable,
  Field,
  Input,
  PageHeader,
} from "../components/ui";
import type { McpTokenRecord } from "../types/api";

const AVAILABLE_SCOPES = [
  "*",
  "tenant:read",
  "tenant:update",
  "organization:list",
  "organization:read",
  "organization:create",
  "organization:update",
  "organization:archive",
  "account:read",
  "account:create",
  "journal:read",
  "journal:create",
  "journal:post",
  "ledger:read",
  "report:read",
  "report:export",
  "invoice:read",
  "invoice:create",
  "bill:read",
  "bill:create",
  "banking:read",
  "inventory:read",
  "inventory:manage",
  "inventory:adjust",
  "payroll:read",
  "payroll:manage",
  "payroll:approve",
  "payroll:pay",
  "tax:read",
  "tax:manage",
  "tax:file",
  "integration:read",
  "integration:write",
  "integration:sync",
  "integration:manage",
  "audit:read",
  "audit:review",
];

export function McpPage() {
  const { hasPermission } = useAuth();
  const queryClient = useQueryClient();

  const [name, setName] = useState("");
  const [selectedScopes, setSelectedScopes] = useState<string[]>([
    "organization:list",
    "organization:read",
  ]);
  const [isServiceAccount, setIsServiceAccount] = useState(true);
  const [createdPlaintext, setCreatedPlaintext] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const { data: tokens, isLoading } = useQuery({
    queryKey: ["mcp-tokens"],
    queryFn: api.listMcpTokens,
  });

  const createMutation = useMutation({
    mutationFn: api.createMcpToken,
    onSuccess: (res) => {
      setErrorMsg(null);
      setName("");
      setCreatedPlaintext(res.plaintext_token);
      setCopied(false);
      queryClient.invalidateQueries({ queryKey: ["mcp-tokens"] });
    },
    onError: (err) => {
      setErrorMsg(err instanceof ApiError ? err.message : "Failed to create MCP token");
    },
  });

  const revokeMutation = useMutation({
    mutationFn: api.revokeMcpToken,
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ["mcp-tokens"] });
    },
  });

  const toggleScope = (scope: string) => {
    setSelectedScopes((prev) =>
      prev.includes(scope) ? prev.filter((s) => s !== scope) : [...prev, scope]
    );
  };

  return (
    <div className="space-y-6 animate-fade-up">
      <PageHeader
        title="MCP Server & AI Agent Credentials"
        subtitle="Connect external AI agents via Streamable HTTP (POST /mcp) or STDIO using scoped, revocable tokens."
        badge={
          <Badge variant="brand" dot>
            {tokens?.filter((t) => !t.revoked_at).length ?? 0} active tokens
          </Badge>
        }
      />

      <Card className="bg-slate-950 dark:bg-[#070a12] border-slate-800 text-slate-100">
        <CardBody className="space-y-2.5 text-sm">
          <div className="flex items-center gap-2 font-semibold text-white">
            <Bot className="w-4 h-4 text-brand-400" />
            MCP Transport Endpoints
          </div>
          <div className="text-slate-300 text-xs sm:text-sm">
            Streamable HTTP JSON-RPC 2.0:{" "}
            <code className="px-1.5 py-0.5 rounded bg-white/10 text-emerald-300 font-mono text-xs">
              POST /mcp
            </code>{" "}
            with{" "}
            <code className="px-1.5 py-0.5 rounded bg-white/10 text-emerald-300 font-mono text-xs">
              Authorization: Bearer mcp_...
            </code>
          </div>
          <div className="text-slate-300 text-xs sm:text-sm">
            Local STDIO:{" "}
            <code className="px-1.5 py-0.5 rounded bg-white/10 text-emerald-300 font-mono text-xs">
              accounting-backend --stdio --token mcp_...
            </code>
          </div>
        </CardBody>
      </Card>

      {createdPlaintext && (
        <Alert
          tone="success"
          title="Copy your new MCP token now — it will not be shown again:"
          action={
            <Button
              size="sm"
              variant="secondary"
              icon={copied ? <Check className="w-3.5 h-3.5" /> : <Copy className="w-3.5 h-3.5" />}
              onClick={() => {
                navigator.clipboard.writeText(createdPlaintext);
                setCopied(true);
              }}
            >
              {copied ? "Copied" : "Copy"}
            </Button>
          }
        >
          <code className="block mt-1.5 px-3 py-2 bg-[var(--bg-surface)] border border-emerald-300 dark:border-emerald-500/30 rounded-lg font-mono text-xs text-[var(--text-primary)] break-all">
            {createdPlaintext}
          </code>
        </Alert>
      )}

      {hasPermission("mcp_token:manage") && (
        <Card>
          <CardHeader
            title="Issue Scoped MCP Token"
            subtitle="Grant least-privilege scopes per AI assistant or service automation"
            icon={<KeyRound className="w-4 h-4" />}
          />
          <CardBody className="space-y-4">
            {errorMsg && <Alert tone="error">{errorMsg}</Alert>}

            <div className="grid grid-cols-1 md:grid-cols-2 gap-4 items-center">
              <Field label="Client / Agent Name">
                <Input
                  type="text"
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                  placeholder="Claude Desktop CFO Assistant"
                />
              </Field>

              <div className="pt-4">
                <Checkbox
                  id="svcAccount"
                  checked={isServiceAccount}
                  onChange={(e) => setIsServiceAccount(e.target.checked)}
                  label="Service Account Token"
                  hint="Recommended for headless CI agents and automated workflows"
                />
              </div>
            </div>

            <div className="space-y-2">
              <div className="text-xs font-medium text-[var(--text-secondary)]">Allowed Scopes</div>
              <div className="flex flex-wrap gap-1.5">
                {AVAILABLE_SCOPES.map((scope) => {
                  const active = selectedScopes.includes(scope);
                  return (
                    <button
                      key={scope}
                      type="button"
                      onClick={() => toggleScope(scope)}
                      className={`px-2.5 py-1 rounded-lg text-xs font-mono border transition-colors ${
                        active
                          ? "bg-brand-600 text-white border-brand-600 shadow-xs"
                          : "bg-[var(--bg-subtle)] text-[var(--text-secondary)] border-[var(--border-subtle)] hover:text-[var(--text-primary)]"
                      }`}
                    >
                      {scope}
                    </button>
                  );
                })}
              </div>
            </div>

            <div className="flex justify-end">
              <Button
                loading={createMutation.isPending}
                disabled={!name.trim()}
                onClick={() =>
                  createMutation.mutate({
                    name,
                    scopes: selectedScopes,
                    is_service_account: isServiceAccount,
                  })
                }
              >
                Generate MCP Token
              </Button>
            </div>
          </CardBody>
        </Card>
      )}

      <DataTable<McpTokenRecord>
        data={tokens ?? []}
        rowKey={(t) => t.id}
        loading={isLoading}
        searchPlaceholder="Search issued MCP tokens..."
        searchFilter={(t, q) =>
          `${t.name} ${t.token_prefix} ${t.scopes.join(" ")}`.toLowerCase().includes(q)
        }
        emptyIcon={<KeyRound className="w-5 h-5" />}
        emptyTitle="No MCP tokens issued yet"
        emptyDescription="Generate a scoped bearer token above to authorize AI agents."
        columns={[
          {
            key: "name",
            header: "Name",
            sortValue: (t) => t.name,
            render: (t) => <span className="font-medium text-[var(--text-primary)]">{t.name}</span>,
          },
          {
            key: "prefix",
            header: "Prefix",
            render: (t) => (
              <span className="font-mono text-xs text-[var(--text-secondary)]">
                {t.token_prefix}...
              </span>
            ),
          },
          {
            key: "scopes",
            header: "Scopes",
            render: (t) => (
              <div className="flex flex-wrap gap-1 max-w-md">
                {t.scopes.map((s) => (
                  <span
                    key={s}
                    className="px-1.5 py-0.5 rounded bg-[var(--bg-subtle)] border border-[var(--border-subtle)] font-mono text-[11px] text-[var(--text-secondary)]"
                  >
                    {s}
                  </span>
                ))}
              </div>
            ),
          },
          {
            key: "status",
            header: "Status",
            render: (t) =>
              t.revoked_at ? (
                <Badge variant="danger" dot>
                  Revoked
                </Badge>
              ) : (
                <Badge variant="success" dot>
                  Active
                </Badge>
              ),
          },
          {
            key: "action",
            header: "Action",
            align: "right",
            render: (t) =>
              !t.revoked_at &&
              hasPermission("mcp_token:manage") && (
                <Button
                  size="sm"
                  variant="ghost"
                  className="text-rose-600 dark:text-rose-400"
                  icon={<ShieldOff className="w-3.5 h-3.5" />}
                  onClick={() => revokeMutation.mutate(t.id)}
                >
                  Revoke
                </Button>
              ),
          },
        ]}
      />
    </div>
  );
}
