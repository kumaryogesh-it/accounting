import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Bot, Copy, KeyRound, ShieldOff } from "lucide-react";
import { api, ApiError } from "../services/api";
import { useAuth } from "../hooks/useAuth";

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
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const { data: tokens } = useQuery({
    queryKey: ["mcp-tokens"],
    queryFn: api.listMcpTokens,
  });

  const createMutation = useMutation({
    mutationFn: api.createMcpToken,
    onSuccess: (res) => {
      setErrorMsg(null);
      setName("");
      setCreatedPlaintext(res.plaintext_token);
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
    <div className="space-y-8">
      <div>
        <h1 className="text-2xl font-bold text-slate-900">MCP Server & AI Agent Credentials</h1>
        <p className="text-sm text-slate-500 mt-1">
          Connect external AI agents via Streamable HTTP (<code>POST /mcp</code>) or STDIO using
          scoped, revocable tokens.
        </p>
      </div>

      <div className="bg-slate-900 text-slate-100 rounded-xl p-6 space-y-2 text-sm">
        <div className="flex items-center gap-2 font-semibold text-white">
          <Bot className="w-4 h-4 text-brand-400" />
          MCP Transport Endpoints
        </div>
        <div className="text-slate-300">
          Streamable HTTP JSON-RPC 2.0: <code className="text-emerald-300">POST /mcp</code> with{" "}
          <code className="text-emerald-300">Authorization: Bearer mcp_...</code>
        </div>
        <div className="text-slate-300">
          Local STDIO: <code className="text-emerald-300">accounting-backend --stdio --token mcp_...</code>
        </div>
      </div>

      {createdPlaintext && (
        <div className="bg-emerald-50 border border-emerald-200 rounded-xl p-5 space-y-2">
          <div className="font-semibold text-emerald-900 text-sm">
            Copy your new MCP token now — it will not be shown again:
          </div>
          <div className="flex items-center gap-2">
            <code className="flex-1 px-3 py-2 bg-white border border-emerald-200 rounded font-mono text-xs text-slate-900">
              {createdPlaintext}
            </code>
            <button
              type="button"
              onClick={() => navigator.clipboard.writeText(createdPlaintext)}
              className="inline-flex items-center gap-1.5 px-3 py-2 rounded bg-emerald-700 text-white text-xs font-medium"
            >
              <Copy className="w-3.5 h-3.5" />
              Copy
            </button>
          </div>
        </div>
      )}

      {hasPermission("mcp_token:manage") && (
        <div className="bg-white rounded-xl border border-slate-200 p-6 space-y-4">
          <h2 className="text-base font-semibold text-slate-900 flex items-center gap-2">
            <KeyRound className="w-4 h-4 text-brand-600" />
            Issue Scoped MCP Token
          </h2>

          {errorMsg && (
            <div className="p-3 rounded-lg bg-red-50 border border-red-200 text-sm text-red-700">
              {errorMsg}
            </div>
          )}

          <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
            <div>
              <label className="block text-xs font-medium text-slate-700 mb-1">
                Client / Agent Name
              </label>
              <input
                type="text"
                value={name}
                onChange={(e) => setName(e.target.value)}
                placeholder="Claude Desktop CFO Assistant"
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm"
              />
            </div>

            <div className="flex items-center gap-2 pt-5">
              <input
                id="svcAccount"
                type="checkbox"
                checked={isServiceAccount}
                onChange={(e) => setIsServiceAccount(e.target.checked)}
              />
              <label htmlFor="svcAccount" className="text-sm text-slate-700">
                Service Account Token
              </label>
            </div>
          </div>

          <div>
            <div className="text-xs font-medium text-slate-700 mb-2">Allowed Scopes</div>
            <div className="flex flex-wrap gap-2">
              {AVAILABLE_SCOPES.map((scope) => {
                const active = selectedScopes.includes(scope);
                return (
                  <button
                    key={scope}
                    type="button"
                    onClick={() => toggleScope(scope)}
                    className={`px-2.5 py-1 rounded-md text-xs font-mono border ${
                      active
                        ? "bg-brand-600 text-white border-brand-600"
                        : "bg-slate-50 text-slate-700 border-slate-200"
                    }`}
                  >
                    {scope}
                  </button>
                );
              })}
            </div>
          </div>

          <div className="flex justify-end">
            <button
              type="button"
              disabled={createMutation.isPending || !name.trim()}
              onClick={() =>
                createMutation.mutate({
                  name,
                  scopes: selectedScopes,
                  is_service_account: isServiceAccount,
                })
              }
              className="px-4 py-2 rounded-lg bg-brand-600 hover:bg-brand-700 text-white text-sm font-medium disabled:opacity-50"
            >
              Generate MCP Token
            </button>
          </div>
        </div>
      )}

      <div className="bg-white rounded-xl border border-slate-200 overflow-hidden">
        <div className="px-6 py-4 border-b border-slate-200 font-semibold text-slate-900">
          Issued MCP Tokens
        </div>
        <table className="w-full text-sm text-left">
          <thead className="bg-slate-50 border-b border-slate-200 text-slate-600">
            <tr>
              <th className="px-6 py-3 font-medium">Name</th>
              <th className="px-6 py-3 font-medium">Prefix</th>
              <th className="px-6 py-3 font-medium">Scopes</th>
              <th className="px-6 py-3 font-medium">Status</th>
              <th className="px-6 py-3 font-medium text-right">Action</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-100">
            {tokens?.map((tok) => (
              <tr key={tok.id}>
                <td className="px-6 py-3.5 font-medium text-slate-900">{tok.name}</td>
                <td className="px-6 py-3.5 font-mono text-xs">{tok.token_prefix}...</td>
                <td className="px-6 py-3.5">
                  <div className="flex flex-wrap gap-1">
                    {tok.scopes.map((s) => (
                      <span
                        key={s}
                        className="px-1.5 py-0.5 rounded bg-slate-100 font-mono text-[11px]"
                      >
                        {s}
                      </span>
                    ))}
                  </div>
                </td>
                <td className="px-6 py-3.5">
                  {tok.revoked_at ? (
                    <span className="text-red-600 text-xs font-medium">Revoked</span>
                  ) : (
                    <span className="text-emerald-700 text-xs font-medium">Active</span>
                  )}
                </td>
                <td className="px-6 py-3.5 text-right">
                  {!tok.revoked_at && hasPermission("mcp_token:manage") && (
                    <button
                      type="button"
                      onClick={() => revokeMutation.mutate(tok.id)}
                      className="inline-flex items-center gap-1 text-xs text-red-600 hover:underline"
                    >
                      <ShieldOff className="w-3.5 h-3.5" />
                      Revoke
                    </button>
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}
