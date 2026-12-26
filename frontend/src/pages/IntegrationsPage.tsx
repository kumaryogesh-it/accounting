import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Activity,
  Bot,
  CheckCircle2,
  ExternalLink,
  KeyRound,
  Plug,
  RefreshCw,
  Send,
  ShieldAlert,
  ShieldCheck,
  Unplug,
} from "lucide-react";
import { api, ApiError } from "../services/api";
import { useOptionalActiveOrg } from "../hooks/useActiveOrg";
import { useAuth } from "../hooks/useAuth";
import type { IntegrationRecord } from "../types/api";

type RemoteEntity = "accounts" | "customers" | "suppliers" | "invoices" | "bills" | "journals";
type WriteEntity = "account" | "invoice" | "bill" | "journal";

export function IntegrationsPage() {
  const activeOrgCtx = useOptionalActiveOrg();
  const activeOrg = activeOrgCtx?.activeOrg ?? null;
  const activeOrgId = activeOrgCtx?.activeOrgId ?? null;
  const { hasPermission } = useAuth();
  const queryClient = useQueryClient();

  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [statusMessage, setStatusMessage] = useState<string | null>(null);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);

  // Connect form state
  const [showConnectForm, setShowConnectForm] = useState(false);
  const [provider, setProvider] = useState("xero");
  const [displayName, setDisplayName] = useState("");
  const [environment, setEnvironment] = useState<"production" | "sandbox" | "custom">("sandbox");
  const [apiBaseUrl, setApiBaseUrl] = useState("");
  const [externalRealmId, setExternalRealmId] = useState("");
  const [clientId, setClientId] = useState("");
  const [clientSecret, setClientSecret] = useState("");
  const [accessToken, setAccessToken] = useState("");
  const [refreshToken, setRefreshToken] = useState("");
  const [aiReadEnabled, setAiReadEnabled] = useState(false);
  const [aiWriteEnabled, setAiWriteEnabled] = useState(false);

  // Remote Explorer state
  const [explorerTab, setExplorerTab] = useState<"read" | "write" | "sync" | "mappings">("read");
  const [remoteEntity, setRemoteEntity] = useState<RemoteEntity>("accounts");
  const [remoteRows, setRemoteRows] = useState<Array<Record<string, unknown>> | null>(null);

  // Remote Write form state
  const [writeEntity, setWriteEntity] = useState<WriteEntity>("account");
  const [accCode, setAccCode] = useState("6450");
  const [accName, setAccName] = useState("AI Operations Expense");
  const [accType, setAccType] = useState("expense");
  const [journalDate, setJournalDate] = useState("2026-12-26");
  const [journalNarration, setJournalNarration] = useState("External sync adjustment");
  const [journalDebitAcc, setJournalDebitAcc] = useState("6030");
  const [journalCreditAcc, setJournalCreditAcc] = useState("1010");
  const [journalAmount, setJournalAmount] = useState("250.00");
  const [invCustomerId, setInvCustomerId] = useState("EXT-CUST-1");
  const [invDesc, setInvDesc] = useState("Advisory Services");
  const [invAmount, setInvAmount] = useState("1000.00");

  // Sync state
  const [syncDirection, setSyncDirection] = useState<"import" | "export" | "bidirectional">(
    "import"
  );

  const canManage = hasPermission("integration:manage");
  const canRead = hasPermission("integration:read");
  const canWrite = hasPermission("integration:write");
  const canSync = hasPermission("integration:sync");

  const { data: providers } = useQuery({
    queryKey: ["integration-providers"],
    queryFn: api.listIntegrationProviders,
  });

  const { data: integrations } = useQuery({
    queryKey: ["integrations", activeOrgId],
    queryFn: () => api.listIntegrations(activeOrgId!),
    enabled: Boolean(activeOrgId) && canRead,
  });

  const activeSelectionId = selectedId ?? integrations?.[0]?.id ?? null;

  const { data: detail } = useQuery({
    queryKey: ["integration-detail", activeOrgId, activeSelectionId],
    queryFn: () => api.getIntegration(activeOrgId!, activeSelectionId!),
    enabled: Boolean(activeOrgId && activeSelectionId) && canRead,
  });

  const { data: mappings } = useQuery({
    queryKey: ["integration-mappings", activeOrgId, activeSelectionId],
    queryFn: () => api.listIntegrationMappings(activeOrgId!, activeSelectionId!),
    enabled: Boolean(activeOrgId && activeSelectionId) && explorerTab === "mappings" && canRead,
  });

  const invalidateAll = () => {
    queryClient.invalidateQueries({ queryKey: ["integrations", activeOrgId] });
    if (activeSelectionId) {
      queryClient.invalidateQueries({
        queryKey: ["integration-detail", activeOrgId, activeSelectionId],
      });
      queryClient.invalidateQueries({
        queryKey: ["integration-mappings", activeOrgId, activeSelectionId],
      });
    }
  };

  const connectMutation = useMutation({
    mutationFn: () =>
      api.connectIntegration(activeOrgId!, {
        provider,
        display_name: displayName || undefined,
        environment,
        api_base_url: apiBaseUrl || undefined,
        external_realm_id: externalRealmId || undefined,
        client_id: clientId || undefined,
        client_secret: clientSecret || undefined,
        access_token: accessToken || undefined,
        refresh_token: refreshToken || undefined,
        ai_read_enabled: aiReadEnabled,
        ai_write_enabled: aiWriteEnabled,
      }),
    onSuccess: (res) => {
      setErrorMessage(null);
      setStatusMessage(`Connected ${res.integration.display_name} (${res.integration.status}).`);
      setSelectedId(res.integration.id);
      setShowConnectForm(false);
      invalidateAll();
    },
    onError: (err) => {
      setErrorMessage(err instanceof ApiError ? err.message : "Failed to connect integration");
    },
  });

  const aiPermissionMutation = useMutation({
    mutationFn: (vars: { id: string; ai_read_enabled: boolean; ai_write_enabled: boolean }) =>
      api.updateIntegrationAiPermissions(activeOrgId!, vars.id, {
        ai_read_enabled: vars.ai_read_enabled,
        ai_write_enabled: vars.ai_write_enabled,
      }),
    onSuccess: (rec: IntegrationRecord) => {
      setErrorMessage(null);
      setStatusMessage(
        `Updated LLM permissions for ${rec.display_name}: Read=${
          rec.ai_read_enabled ? "Enabled" : "Blocked"
        }, Write=${rec.ai_write_enabled ? "Enabled" : "Blocked"}.`
      );
      invalidateAll();
    },
    onError: (err) => {
      setErrorMessage(
        err instanceof ApiError ? err.message : "Failed to update AI permissions"
      );
    },
  });

  const testMutation = useMutation({
    mutationFn: (id: string) => api.testIntegrationConnection(activeOrgId!, id),
    onSuccess: (res) => {
      setErrorMessage(null);
      setStatusMessage(res.message);
      invalidateAll();
    },
    onError: (err) => {
      setErrorMessage(err instanceof ApiError ? err.message : "Connection test failed");
      invalidateAll();
    },
  });

  const disconnectMutation = useMutation({
    mutationFn: (id: string) => api.disconnectIntegration(activeOrgId!, id),
    onSuccess: (res) => {
      setErrorMessage(null);
      setStatusMessage(`Disconnected ${res.display_name} and revoked AI read/write permissions.`);
      invalidateAll();
    },
    onError: (err) => {
      setErrorMessage(err instanceof ApiError ? err.message : "Disconnect failed");
    },
  });

  const readMutation = useMutation({
    mutationFn: () =>
      api.readRemoteIntegrationData(activeOrgId!, activeSelectionId!, remoteEntity, 50),
    onSuccess: (res) => {
      setErrorMessage(null);
      setRemoteRows(res.records);
      setStatusMessage(
        `Fetched ${res.count} ${res.entity_type} record(s) from ${res.provider}.`
      );
      invalidateAll();
    },
    onError: (err) => {
      setErrorMessage(err instanceof ApiError ? err.message : "Remote read failed");
    },
  });

  const writeMutation = useMutation({
    mutationFn: () => {
      if (writeEntity === "account") {
        return api.writeRemoteIntegrationData(activeOrgId!, activeSelectionId!, {
          entity_type: "account",
          account: { code: accCode, name: accName, account_type: accType },
        });
      }
      if (writeEntity === "journal") {
        return api.writeRemoteIntegrationData(activeOrgId!, activeSelectionId!, {
          entity_type: "journal",
          journal: {
            entry_date: journalDate,
            narration: journalNarration,
            currency_code: activeOrg?.functional_currency ?? "USD",
            lines: [
              {
                account_code_or_id: journalDebitAcc,
                description: journalNarration,
                debit_amount: journalAmount,
                credit_amount: "0",
              },
              {
                account_code_or_id: journalCreditAcc,
                description: journalNarration,
                debit_amount: "0",
                credit_amount: journalAmount,
              },
            ],
          },
        });
      }
      if (writeEntity === "invoice") {
        return api.writeRemoteIntegrationData(activeOrgId!, activeSelectionId!, {
          entity_type: "invoice",
          invoice: {
            customer_external_id: invCustomerId,
            issue_date: journalDate,
            currency_code: activeOrg?.functional_currency ?? "USD",
            lines: [
              {
                description: invDesc,
                quantity: "1",
                unit_price: invAmount,
              },
            ],
          },
        });
      }
      return api.writeRemoteIntegrationData(activeOrgId!, activeSelectionId!, {
        entity_type: "bill",
        bill: {
          supplier_external_id: invCustomerId,
          issue_date: journalDate,
          currency_code: activeOrg?.functional_currency ?? "USD",
          lines: [
            {
              description: invDesc,
              quantity: "1",
              unit_price: invAmount,
              account_code_or_id: journalDebitAcc,
            },
          ],
        },
      });
    },
    onSuccess: (res) => {
      setErrorMessage(null);
      setStatusMessage(
        `Wrote ${res.entity_type} to ${res.provider} (External ID: ${res.external_entity_id}).`
      );
      invalidateAll();
    },
    onError: (err) => {
      setErrorMessage(err instanceof ApiError ? err.message : "Remote write failed");
    },
  });

  const syncMutation = useMutation({
    mutationFn: () =>
      api.runIntegrationSync(activeOrgId!, activeSelectionId!, {
        direction: syncDirection,
        entity_types: ["accounts", "customers", "suppliers", "journals"],
      }),
    onSuccess: (job) => {
      setErrorMessage(null);
      setStatusMessage(
        `Sync (${job.direction}) ${job.status}: processed ${job.records_processed}, created ${job.records_created}, failed ${job.records_failed}.`
      );
      invalidateAll();
    },
    onError: (err) => {
      setErrorMessage(err instanceof ApiError ? err.message : "Sync job failed");
    },
  });

  if (!activeOrgId) {
    return (
      <div className="p-8 bg-white rounded-xl border border-slate-200 text-sm text-slate-500">
        Select or create an active company to manage external accounting integrations.
      </div>
    );
  }

  const current = detail?.integration;

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-2xl font-bold text-slate-900">
            External Accounting Integrations
          </h1>
          <p className="text-sm text-slate-500 mt-1">
            Connect Xero, QuickBooks Online, DATEV (Datav), Zoho Books, Sage, and Exact Online for
            real-time read/write sync with per-connector LLM MCP permission controls
          </p>
        </div>

        {canManage && (
          <button
            type="button"
            onClick={() => setShowConnectForm((v) => !v)}
            className="flex items-center gap-2 px-4 py-2 rounded-lg bg-brand-600 hover:bg-brand-700 text-white text-sm font-medium"
          >
            <Plug className="w-4 h-4" />
            {showConnectForm ? "Close Connector Form" : "Connect Accounting App"}
          </button>
        )}
      </div>

      {statusMessage && (
        <div className="p-3 rounded-lg bg-emerald-50 border border-emerald-200 text-xs text-emerald-800 flex items-center gap-2">
          <CheckCircle2 className="w-4 h-4 shrink-0" />
          <span>{statusMessage}</span>
        </div>
      )}

      {errorMessage && (
        <div className="p-3 rounded-lg bg-red-50 border border-red-200 text-xs text-red-700 flex items-center gap-2">
          <ShieldAlert className="w-4 h-4 shrink-0" />
          <span>{errorMessage}</span>
        </div>
      )}

      {/* Supported Providers Catalog */}
      <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4">
        {providers?.map((p) => (
          <div
            key={p.provider}
            className="bg-white rounded-xl border border-slate-200 p-4 flex flex-col justify-between gap-3"
          >
            <div>
              <div className="flex items-center justify-between gap-2">
                <h2 className="font-semibold text-slate-900 text-sm">{p.display_name}</h2>
                <span className="px-2 py-0.5 rounded-full bg-slate-100 text-slate-600 text-[11px] font-mono">
                  {p.auth_type}
                </span>
              </div>
              <p className="text-xs text-slate-500 mt-1.5">{p.documentation_notes}</p>
            </div>
            <div className="flex items-center justify-between pt-2 border-t border-slate-100">
              <span className="text-[11px] font-mono text-slate-400">
                Read + Write ({p.supported_entities.length} entities)
              </span>
              {canManage && (
                <button
                  type="button"
                  onClick={() => {
                    setProvider(p.provider);
                    setDisplayName(p.display_name);
                    setShowConnectForm(true);
                  }}
                  className="text-xs font-medium text-brand-600 hover:underline"
                >
                  Configure
                </button>
              )}
            </div>
          </div>
        ))}
      </div>

      {/* Connect Form */}
      {showConnectForm && canManage && (
        <div className="bg-white rounded-xl border border-slate-200 p-6 space-y-4">
          <h2 className="text-base font-semibold text-slate-900">
            Configure Accounting Connector
          </h2>

          <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4">
            <div>
              <label className="block text-xs font-medium text-slate-600 mb-1">Provider</label>
              <select
                value={provider}
                onChange={(e) => setProvider(e.target.value)}
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm bg-white"
              >
                <option value="xero">Xero Accounting</option>
                <option value="quickbooks_online">QuickBooks Online</option>
                <option value="datev">DATEV (Datav)</option>
                <option value="zoho_books">Zoho Books</option>
                <option value="sage">Sage Business Cloud</option>
                <option value="exact_online">Exact Online / AFAS</option>
              </select>
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-600 mb-1">Display Name</label>
              <input
                type="text"
                value={displayName}
                onChange={(e) => setDisplayName(e.target.value)}
                placeholder="e.g. Xero US Production"
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-600 mb-1">Environment</label>
              <select
                value={environment}
                onChange={(e) =>
                  setEnvironment(e.target.value as "production" | "sandbox" | "custom")
                }
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm bg-white"
              >
                <option value="sandbox">Sandbox</option>
                <option value="production">Production</option>
                <option value="custom">Custom Endpoint</option>
              </select>
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-600 mb-1">
                Tenant / Realm / Client ID
              </label>
              <input
                type="text"
                value={externalRealmId}
                onChange={(e) => setExternalRealmId(e.target.value)}
                placeholder="Xero Tenant ID / QBO realmId / DATEV client"
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-600 mb-1">
                OAuth Client ID
              </label>
              <input
                type="text"
                value={clientId}
                onChange={(e) => setClientId(e.target.value)}
                placeholder="OAuth 2.0 client_id"
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-600 mb-1">
                OAuth Client Secret
              </label>
              <input
                type="password"
                value={clientSecret}
                onChange={(e) => setClientSecret(e.target.value)}
                placeholder="Stored encrypted at rest"
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-600 mb-1">
                Access Token (or obtain via OAuth)
              </label>
              <input
                type="password"
                value={accessToken}
                onChange={(e) => setAccessToken(e.target.value)}
                placeholder="Bearer access token"
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-600 mb-1">
                Refresh Token
              </label>
              <input
                type="password"
                value={refreshToken}
                onChange={(e) => setRefreshToken(e.target.value)}
                placeholder="Optional OAuth refresh token"
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-600 mb-1">
                Custom API Base URL (Optional)
              </label>
              <input
                type="text"
                value={apiBaseUrl}
                onChange={(e) => setApiBaseUrl(e.target.value)}
                placeholder="https://api.example.com"
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm"
              />
            </div>
          </div>

          {/* Explicit AI / LLM Permission Checkboxes */}
          <div className="bg-slate-50 border border-slate-200 rounded-lg p-4 space-y-2">
            <div className="flex items-center gap-2 text-xs font-semibold text-slate-800">
              <Bot className="w-4 h-4 text-brand-600" />
              LLM &amp; MCP AI Agent Permissions (Deny by Default)
            </div>
            <div className="flex flex-wrap gap-6 pt-1">
              <label className="flex items-center gap-2 text-sm text-slate-700 cursor-pointer">
                <input
                  type="checkbox"
                  checked={aiReadEnabled}
                  onChange={(e) => setAiReadEnabled(e.target.checked)}
                />
                Allow LLM / MCP Read (accounts, invoices, bills, journals)
              </label>
              <label className="flex items-center gap-2 text-sm text-slate-700 cursor-pointer">
                <input
                  type="checkbox"
                  checked={aiWriteEnabled}
                  onChange={(e) => setAiWriteEnabled(e.target.checked)}
                />
                Allow LLM / MCP Write (create accounts, invoices, bills, journals)
              </label>
            </div>
          </div>

          <div className="flex justify-end">
            <button
              type="button"
              disabled={connectMutation.isPending}
              onClick={() => connectMutation.mutate()}
              className="px-4 py-2 rounded-lg bg-brand-600 hover:bg-brand-700 text-white text-sm font-medium disabled:opacity-50"
            >
              {connectMutation.isPending ? "Saving..." : "Save & Connect"}
            </button>
          </div>
        </div>
      )}

      {/* Configured Integrations List */}
      <div className="bg-white rounded-xl border border-slate-200 overflow-hidden">
        <div className="px-5 py-3 bg-slate-50 border-b border-slate-200 flex items-center justify-between">
          <h2 className="text-sm font-semibold text-slate-800">
            Configured Company Connections ({integrations?.length ?? 0})
          </h2>
          <span className="text-xs text-slate-500">
            Select a connection to inspect, read, write, sync, or toggle LLM permissions
          </span>
        </div>
        <table className="w-full text-sm text-left">
          <thead className="bg-slate-50/70 border-b border-slate-200 text-xs text-slate-500">
            <tr>
              <th className="px-4 py-2.5 font-medium">Connection</th>
              <th className="px-4 py-2.5 font-medium">Provider</th>
              <th className="px-4 py-2.5 font-medium">Realm / Tenant ID</th>
              <th className="px-4 py-2.5 font-medium">Status</th>
              <th className="px-4 py-2.5 font-medium">LLM Read</th>
              <th className="px-4 py-2.5 font-medium">LLM Write</th>
              <th className="px-4 py-2.5 font-medium text-right">Actions</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-100">
            {integrations?.map((rec) => {
              const selected = rec.id === activeSelectionId;
              return (
                <tr
                  key={rec.id}
                  onClick={() => setSelectedId(rec.id)}
                  className={`cursor-pointer ${
                    selected ? "bg-blue-50/60" : "hover:bg-slate-50"
                  }`}
                >
                  <td className="px-4 py-3 font-medium text-slate-900">{rec.display_name}</td>
                  <td className="px-4 py-3 font-mono text-xs text-slate-600">{rec.provider}</td>
                  <td className="px-4 py-3 font-mono text-xs text-slate-500">
                    {rec.external_realm_id ?? "—"}
                  </td>
                  <td className="px-4 py-3">
                    <span
                      className={`px-2 py-0.5 rounded-full text-xs font-medium ${
                        rec.status === "connected"
                          ? "bg-emerald-100 text-emerald-800"
                          : rec.status === "error"
                          ? "bg-red-100 text-red-700"
                          : "bg-slate-100 text-slate-600"
                      }`}
                    >
                      {rec.status}
                    </span>
                  </td>
                  <td className="px-4 py-3" onClick={(e) => e.stopPropagation()}>
                    <button
                      type="button"
                      disabled={!canManage}
                      onClick={() =>
                        aiPermissionMutation.mutate({
                          id: rec.id,
                          ai_read_enabled: !rec.ai_read_enabled,
                          ai_write_enabled: rec.ai_write_enabled,
                        })
                      }
                      className={`inline-flex items-center gap-1 px-2.5 py-1 rounded text-xs font-medium border ${
                        rec.ai_read_enabled
                          ? "bg-emerald-50 text-emerald-700 border-emerald-200"
                          : "bg-slate-50 text-slate-500 border-slate-200"
                      }`}
                    >
                      <ShieldCheck className="w-3.5 h-3.5" />
                      {rec.ai_read_enabled ? "Allowed" : "Blocked"}
                    </button>
                  </td>
                  <td className="px-4 py-3" onClick={(e) => e.stopPropagation()}>
                    <button
                      type="button"
                      disabled={!canManage}
                      onClick={() =>
                        aiPermissionMutation.mutate({
                          id: rec.id,
                          ai_read_enabled: rec.ai_read_enabled,
                          ai_write_enabled: !rec.ai_write_enabled,
                        })
                      }
                      className={`inline-flex items-center gap-1 px-2.5 py-1 rounded text-xs font-medium border ${
                        rec.ai_write_enabled
                          ? "bg-amber-50 text-amber-800 border-amber-200"
                          : "bg-slate-50 text-slate-500 border-slate-200"
                      }`}
                    >
                      <Bot className="w-3.5 h-3.5" />
                      {rec.ai_write_enabled ? "Allowed" : "Blocked"}
                    </button>
                  </td>
                  <td
                    className="px-4 py-3 text-right space-x-2"
                    onClick={(e) => e.stopPropagation()}
                  >
                    <button
                      type="button"
                      onClick={() => testMutation.mutate(rec.id)}
                      className="text-xs font-medium text-blue-600 hover:underline"
                    >
                      Test
                    </button>
                    {canManage && rec.status === "connected" && (
                      <button
                        type="button"
                        onClick={() => disconnectMutation.mutate(rec.id)}
                        className="text-xs font-medium text-red-600 hover:underline"
                      >
                        Disconnect
                      </button>
                    )}
                  </td>
                </tr>
              );
            })}
            {integrations?.length === 0 && (
              <tr>
                <td colSpan={7} className="px-4 py-8 text-center text-xs text-slate-400">
                  No external accounting systems connected yet. Click &ldquo;Connect Accounting App&rdquo;
                  above to add Xero, QuickBooks Online, DATEV, Zoho Books, Sage, or Exact Online.
                </td>
              </tr>
            )}
          </tbody>
        </table>
      </div>

      {/* Active Connector Operations Panel */}
      {current && (
        <div className="bg-white rounded-xl border border-slate-200 p-6 space-y-5">
          <div className="flex flex-wrap items-center justify-between gap-4 pb-4 border-b border-slate-200">
            <div>
              <h2 className="text-lg font-bold text-slate-900">{current.display_name}</h2>
              <p className="text-xs text-slate-500">
                Provider: <code>{current.provider}</code> · Mappings:{" "}
                <strong>{detail?.mappings_count ?? 0}</strong> · Token Scope Reminder: issue{" "}
                <code>integration:read</code> / <code>integration:write</code> tokens on MCP page
              </p>
            </div>
            <div className="flex items-center gap-2">
              {canManage && detail?.credentials?.client_id && (
                <button
                  type="button"
                  onClick={async () => {
                    try {
                      const r = await api.buildIntegrationAuthorizeUrl(activeOrgId, current.id, {
                        redirect_uri: `${window.location.origin}/integrations`,
                      });
                      setStatusMessage(`OAuth2 Authorize URL ready (state=${r.state}): ${r.authorize_url}`);
                    } catch (err) {
                      setErrorMessage(err instanceof Error ? err.message : "Failed to build URL");
                    }
                  }}
                  className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg border border-slate-300 text-xs font-medium text-slate-700 hover:bg-slate-50"
                >
                  <ExternalLink className="w-3.5 h-3.5" />
                  Build OAuth URL
                </button>
              )}
              {canManage && (
                <button
                  type="button"
                  onClick={() => disconnectMutation.mutate(current.id)}
                  className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg border border-red-200 text-xs font-medium text-red-700 hover:bg-red-50"
                >
                  <Unplug className="w-3.5 h-3.5" />
                  Revoke Tokens
                </button>
              )}
            </div>
          </div>

          <div className="flex flex-wrap gap-2 border-b border-slate-200">
            {(
              [
                { id: "read", label: "Read External Data", icon: Activity },
                { id: "write", label: "Write to External App", icon: Send },
                { id: "sync", label: "Sync & Logs", icon: RefreshCw },
                { id: "mappings", label: "ID Mappings", icon: KeyRound },
              ] as const
            ).map((t) => {
              const Icon = t.icon;
              return (
                <button
                  key={t.id}
                  type="button"
                  onClick={() => setExplorerTab(t.id)}
                  className={`flex items-center gap-2 px-4 py-2 text-xs font-semibold border-b-2 ${
                    explorerTab === t.id
                      ? "border-brand-600 text-brand-600"
                      : "border-transparent text-slate-500 hover:text-slate-900"
                  }`}
                >
                  <Icon className="w-3.5 h-3.5" />
                  {t.label}
                </button>
              );
            })}
          </div>

          {/* Read Remote Tab */}
          {explorerTab === "read" && (
            <div className="space-y-4">
              <div className="flex flex-wrap items-center gap-3">
                <select
                  value={remoteEntity}
                  onChange={(e) => setRemoteEntity(e.target.value as RemoteEntity)}
                  className="px-3 py-1.5 border border-slate-300 rounded-lg text-sm bg-white"
                >
                  <option value="accounts">Chart of Accounts</option>
                  <option value="customers">Customers</option>
                  <option value="suppliers">Suppliers / Vendors</option>
                  <option value="invoices">Sales Invoices</option>
                  <option value="bills">Supplier Bills</option>
                  <option value="journals">Journal Entries</option>
                </select>
                <button
                  type="button"
                  disabled={readMutation.isPending}
                  onClick={() => readMutation.mutate()}
                  className="px-4 py-1.5 rounded-lg bg-brand-600 text-white text-sm font-medium hover:bg-brand-700 disabled:opacity-50"
                >
                  {readMutation.isPending ? "Fetching..." : "Fetch Live Records"}
                </button>
              </div>
              {remoteRows && (
                <pre className="p-4 rounded-lg bg-slate-900 text-slate-100 text-xs overflow-auto max-h-80">
                  {JSON.stringify(remoteRows, null, 2)}
                </pre>
              )}
            </div>
          )}

          {/* Write Remote Tab */}
          {explorerTab === "write" && canWrite && (
            <div className="space-y-4">
              <div>
                <label className="block text-xs font-medium text-slate-600 mb-1">
                  Entity to Create on {current.display_name}
                </label>
                <select
                  value={writeEntity}
                  onChange={(e) => setWriteEntity(e.target.value as WriteEntity)}
                  className="px-3 py-1.5 border border-slate-300 rounded-lg text-sm bg-white"
                >
                  <option value="account">Account</option>
                  <option value="journal">Balanced Journal Entry</option>
                  <option value="invoice">Sales Invoice</option>
                  <option value="bill">Supplier Bill</option>
                </select>
              </div>

              {writeEntity === "account" && (
                <div className="grid grid-cols-1 sm:grid-cols-3 gap-3">
                  <input
                    value={accCode}
                    onChange={(e) => setAccCode(e.target.value)}
                    placeholder="Account Code"
                    className="px-3 py-2 border border-slate-300 rounded-lg text-sm"
                  />
                  <input
                    value={accName}
                    onChange={(e) => setAccName(e.target.value)}
                    placeholder="Account Name"
                    className="px-3 py-2 border border-slate-300 rounded-lg text-sm"
                  />
                  <select
                    value={accType}
                    onChange={(e) => setAccType(e.target.value)}
                    className="px-3 py-2 border border-slate-300 rounded-lg text-sm bg-white"
                  >
                    <option value="asset">Asset</option>
                    <option value="liability">Liability</option>
                    <option value="equity">Equity</option>
                    <option value="revenue">Revenue</option>
                    <option value="expense">Expense</option>
                  </select>
                </div>
              )}

              {writeEntity === "journal" && (
                <div className="grid grid-cols-1 sm:grid-cols-5 gap-3">
                  <input
                    type="date"
                    value={journalDate}
                    onChange={(e) => setJournalDate(e.target.value)}
                    className="px-3 py-2 border border-slate-300 rounded-lg text-sm"
                  />
                  <input
                    value={journalDebitAcc}
                    onChange={(e) => setJournalDebitAcc(e.target.value)}
                    placeholder="Debit Account Code/ID"
                    className="px-3 py-2 border border-slate-300 rounded-lg text-sm"
                  />
                  <input
                    value={journalCreditAcc}
                    onChange={(e) => setJournalCreditAcc(e.target.value)}
                    placeholder="Credit Account Code/ID"
                    className="px-3 py-2 border border-slate-300 rounded-lg text-sm"
                  />
                  <input
                    value={journalAmount}
                    onChange={(e) => setJournalAmount(e.target.value)}
                    placeholder="Amount"
                    className="px-3 py-2 border border-slate-300 rounded-lg text-sm font-mono"
                  />
                  <input
                    value={journalNarration}
                    onChange={(e) => setJournalNarration(e.target.value)}
                    placeholder="Narration"
                    className="px-3 py-2 border border-slate-300 rounded-lg text-sm"
                  />
                </div>
              )}

              {(writeEntity === "invoice" || writeEntity === "bill") && (
                <div className="grid grid-cols-1 sm:grid-cols-4 gap-3">
                  <input
                    value={invCustomerId}
                    onChange={(e) => setInvCustomerId(e.target.value)}
                    placeholder={
                      writeEntity === "invoice" ? "External Customer ID" : "External Supplier ID"
                    }
                    className="px-3 py-2 border border-slate-300 rounded-lg text-sm"
                  />
                  <input
                    type="date"
                    value={journalDate}
                    onChange={(e) => setJournalDate(e.target.value)}
                    className="px-3 py-2 border border-slate-300 rounded-lg text-sm"
                  />
                  <input
                    value={invDesc}
                    onChange={(e) => setInvDesc(e.target.value)}
                    placeholder="Line description"
                    className="px-3 py-2 border border-slate-300 rounded-lg text-sm"
                  />
                  <input
                    value={invAmount}
                    onChange={(e) => setInvAmount(e.target.value)}
                    placeholder="Amount"
                    className="px-3 py-2 border border-slate-300 rounded-lg text-sm font-mono"
                  />
                </div>
              )}

              <button
                type="button"
                disabled={writeMutation.isPending}
                onClick={() => writeMutation.mutate()}
                className="px-4 py-2 rounded-lg bg-brand-600 text-white text-sm font-medium hover:bg-brand-700 disabled:opacity-50"
              >
                {writeMutation.isPending ? "Writing..." : "Write to External Platform"}
              </button>
            </div>
          )}

          {/* Sync & Logs Tab */}
          {explorerTab === "sync" && (
            <div className="space-y-4">
              {canSync && (
                <div className="flex flex-wrap items-center gap-3">
                  <select
                    value={syncDirection}
                    onChange={(e) =>
                      setSyncDirection(
                        e.target.value as "import" | "export" | "bidirectional"
                      )
                    }
                    className="px-3 py-1.5 border border-slate-300 rounded-lg text-sm bg-white"
                  >
                    <option value="import">Import from External Platform</option>
                    <option value="export">Export to External Platform</option>
                    <option value="bidirectional">Two-Way Bidirectional Sync</option>
                  </select>
                  <button
                    type="button"
                    disabled={syncMutation.isPending}
                    onClick={() => syncMutation.mutate()}
                    className="px-4 py-1.5 rounded-lg bg-brand-600 text-white text-sm font-medium hover:bg-brand-700 disabled:opacity-50"
                  >
                    {syncMutation.isPending ? "Syncing..." : "Run Synchronization"}
                  </button>
                </div>
              )}

              <div className="space-y-2">
                <h3 className="text-xs font-semibold uppercase text-slate-500">
                  Recent Sync Jobs
                </h3>
                {detail?.recent_jobs.map((job) => (
                  <div
                    key={job.id}
                    className="p-3 rounded-lg bg-slate-50 border border-slate-200 text-xs flex flex-wrap items-center justify-between gap-2"
                  >
                    <div>
                      <span className="font-semibold uppercase">{job.direction}</span> ·{" "}
                      <span className="font-mono">{job.status}</span> · source:{" "}
                      <code>{job.source_interface}</code>
                    </div>
                    <div className="font-mono text-slate-600">
                      processed {job.records_processed} · created {job.records_created} · failed{" "}
                      {job.records_failed}
                    </div>
                  </div>
                ))}
              </div>
            </div>
          )}

          {/* Mappings Tab */}
          {explorerTab === "mappings" && (
            <div className="overflow-x-auto">
              <table className="w-full text-xs text-left">
                <thead className="bg-slate-50 border-b border-slate-200 text-slate-500">
                  <tr>
                    <th className="px-3 py-2 font-medium">Type</th>
                    <th className="px-3 py-2 font-medium">Local UUID</th>
                    <th className="px-3 py-2 font-medium">External ID</th>
                    <th className="px-3 py-2 font-medium">External Code / Name</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-100">
                  {mappings?.map((m) => (
                    <tr key={m.id}>
                      <td className="px-3 py-2 uppercase font-semibold">{m.entity_type}</td>
                      <td className="px-3 py-2 font-mono">{m.local_entity_id}</td>
                      <td className="px-3 py-2 font-mono">{m.external_entity_id}</td>
                      <td className="px-3 py-2">
                        {m.external_code} — {m.external_name}
                      </td>
                    </tr>
                  ))}
                  {mappings?.length === 0 && (
                    <tr>
                      <td colSpan={4} className="px-3 py-6 text-center text-slate-400">
                        No entity mappings recorded yet. Run an import, export, or remote write.
                      </td>
                    </tr>
                  )}
                </tbody>
              </table>
            </div>
          )}
        </div>
      )}
    </div>
  );
}
