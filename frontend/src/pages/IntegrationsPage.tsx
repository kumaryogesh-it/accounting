import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Activity,
  Bot,
  Download,
  ExternalLink,
  KeyRound,
  Plug,
  RefreshCw,
  Send,
  ShieldCheck,
  Unplug,
} from "lucide-react";
import { api, ApiError } from "../services/api";
import { useOptionalActiveOrg } from "../hooks/useActiveOrg";
import { useAuth } from "../hooks/useAuth";
import type { IntegrationRecord } from "../types/api";
import {
  Alert,
  Badge,
  Button,
  Card,
  CardBody,
  CardHeader,
  Field,
  Input,
  PageHeader,
  SearchInput,
  Select,
  Table,
  Tabs,
  Tbody,
  Td,
  Th,
  Thead,
  Tr,
  statusBadgeVariant,
} from "../components/ui";
import { IntegrationLogo } from "../components/IntegrationLogo";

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

  const [explorerTab, setExplorerTab] = useState<"read" | "write" | "sync" | "mappings">("read");
  const [remoteEntity, setRemoteEntity] = useState<RemoteEntity>("accounts");
  const [remoteRows, setRemoteRows] = useState<Array<Record<string, unknown>> | null>(null);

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

  const [syncDirection, setSyncDirection] = useState<"import" | "export" | "bidirectional">(
    "import"
  );
  const [providerSearch, setProviderSearch] = useState("");
  const [syncEntities, setSyncEntities] = useState<string[]>([
    "accounts",
    "customers",
    "suppliers",
    "invoices",
    "bills",
    "journals",
  ]);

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
    mutationFn: (override?: {
      direction: "import" | "export" | "bidirectional";
      entity_types: string[];
    }) =>
      api.runIntegrationSync(activeOrgId!, activeSelectionId!, {
        direction: override?.direction ?? syncDirection,
        entity_types: override?.entity_types ?? syncEntities,
      }),
    onSuccess: (job) => {
      setErrorMessage(null);
      setStatusMessage(
        `Sync (${job.direction}) ${job.status}: processed ${job.records_processed}, created ${job.records_created}, updated ${job.records_updated}, failed ${job.records_failed}.`
      );
      invalidateAll();
    },
    onError: (err) => {
      setErrorMessage(err instanceof ApiError ? err.message : "Sync job failed");
    },
  });

  const filteredProviders = (providers ?? []).filter((p) => {
    const q = providerSearch.trim().toLowerCase();
    if (!q) return true;
    return `${p.display_name} ${p.provider} ${p.aliases.join(" ")} ${p.documentation_notes}`
      .toLowerCase()
      .includes(q);
  });

  const toggleSyncEntity = (entity: string) => {
    setSyncEntities((prev) =>
      prev.includes(entity) ? prev.filter((x) => x !== entity) : [...prev, entity]
    );
  };

  if (!activeOrgId) {
    return (
      <Card>
        <CardBody className="text-sm text-[var(--text-muted)]">
          Select or create an active company to manage external accounting integrations.
        </CardBody>
      </Card>
    );
  }

  const current = detail?.integration;

  return (
    <div className="space-y-6 animate-fade-up">
      <PageHeader
        title="External Accounting Integrations"
        subtitle="Connect 16 global accounting & ERP apps (QuickBooks Online, Xero, DATEV, Zoho Books, Sage, Exact Online, FreshBooks, Wave, Dynamics 365, Odoo, SAP B1, AFAS Profit, NetSuite, MYOB, FreeAgent, TallyPrime) with 1-click full books import and per-connector LLM MCP permission controls"
        badge={
          <Badge variant="brand" dot>
            {providers?.length ?? 16} supported apps
          </Badge>
        }
        actions={
          canManage && (
            <Button
              icon={<Plug className="w-4 h-4" />}
              onClick={() => setShowConnectForm((v) => !v)}
            >
              {showConnectForm ? "Close Connector Form" : "Connect Accounting App"}
            </Button>
          )
        }
      />

      {statusMessage && <Alert tone="success">{statusMessage}</Alert>}
      {errorMessage && <Alert tone="error">{errorMessage}</Alert>}

      {/* Supported Providers Directory */}
      <div className="space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="text-xs font-semibold uppercase tracking-wider text-[var(--text-muted)]">
            Supported Accounting &amp; ERP Platforms ({filteredProviders.length} / {providers?.length ?? 0})
          </div>
          <div className="w-full sm:w-72">
            <SearchInput
              value={providerSearch}
              onChange={(e) => setProviderSearch(e.target.value)}
              placeholder="Search Xero, Tally, Odoo, Wave, SAP..."
            />
          </div>
        </div>
        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
          {filteredProviders.map((p) => (
            <Card key={p.provider} className="p-4 flex flex-col justify-between gap-3 hover:shadow-card-hover transition-all min-w-0">
              <div className="min-w-0">
                <div className="flex items-center justify-between gap-2">
                  <IntegrationLogo
                    provider={p.provider}
                    displayName={p.display_name}
                    size="md"
                  />
                  <Badge variant="neutral" className="shrink-0">
                    <span className="font-mono">{p.auth_type}</span>
                  </Badge>
                </div>
                <h2 className="mt-3 font-semibold text-[var(--text-primary)] text-sm leading-snug">
                  {p.display_name}
                </h2>
                <p className="text-xs text-[var(--text-secondary)] mt-1.5 leading-relaxed line-clamp-3">
                  {p.documentation_notes}
                </p>
              </div>
              <div className="flex items-center justify-between pt-2.5 border-t border-[var(--border-subtle)]">
                <span className="text-[11px] font-mono text-[var(--text-muted)]">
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
                    className="text-xs font-medium text-brand-600 dark:text-brand-400 hover:underline"
                  >
                    Configure
                  </button>
                )}
              </div>
            </Card>
          ))}
        </div>
      </div>

      {/* Connect Form */}
      {showConnectForm && canManage && (
        <Card>
          <CardHeader
            icon={
              <IntegrationLogo
                provider={provider}
                displayName={providers?.find((p) => p.provider === provider)?.display_name}
                size="sm"
              />
            }
            title="Configure Accounting Connector"
          />
          <CardBody className="space-y-4">
            <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4">
              <Field label="Provider">
                <Select value={provider} onChange={(e) => setProvider(e.target.value)}>
                  {(providers ?? []).map((p) => (
                    <option key={p.provider} value={p.provider}>
                      {p.display_name}
                    </option>
                  ))}
                  {(!providers || providers.length === 0) && (
                    <option value="xero">Xero Accounting</option>
                  )}
                </Select>
              </Field>
              <Field label="Display Name">
                <Input
                  type="text"
                  value={displayName}
                  onChange={(e) => setDisplayName(e.target.value)}
                  placeholder="e.g. Xero US Production"
                />
              </Field>
              <Field label="Environment">
                <Select
                  value={environment}
                  onChange={(e) =>
                    setEnvironment(e.target.value as "production" | "sandbox" | "custom")
                  }
                >
                  <option value="sandbox">Sandbox</option>
                  <option value="production">Production</option>
                  <option value="custom">Custom Endpoint</option>
                </Select>
              </Field>
              <Field label="Tenant / Realm / CompanyDB / Client">
                <Input
                  type="text"
                  value={externalRealmId}
                  onChange={(e) => setExternalRealmId(e.target.value)}
                  placeholder="Xero Tenant / QBO Realm / SAP B1S-CompanyDB or sap-client"
                />
              </Field>
              <Field label="OAuth Client ID">
                <Input
                  type="text"
                  value={clientId}
                  onChange={(e) => setClientId(e.target.value)}
                  placeholder="OAuth 2.0 client_id"
                />
              </Field>
              <Field label="OAuth Client Secret">
                <Input
                  type="password"
                  value={clientSecret}
                  onChange={(e) => setClientSecret(e.target.value)}
                  placeholder="Stored encrypted at rest"
                />
              </Field>
              <Field label="Access Token (or obtain via OAuth)">
                <Input
                  type="password"
                  value={accessToken}
                  onChange={(e) => setAccessToken(e.target.value)}
                  placeholder="Bearer access token"
                />
              </Field>
              <Field label="Refresh Token">
                <Input
                  type="password"
                  value={refreshToken}
                  onChange={(e) => setRefreshToken(e.target.value)}
                  placeholder="Optional OAuth refresh token"
                />
              </Field>
              <Field label="Custom API Base URL (Optional)">
                <Input
                  type="text"
                  value={apiBaseUrl}
                  onChange={(e) => setApiBaseUrl(e.target.value)}
                  placeholder="https://api.example.com"
                />
              </Field>
            </div>

            <div className="bg-slate-50 dark:bg-white/[0.04] border border-[var(--border-subtle)] rounded-xl p-4 space-y-2">
              <div className="flex items-center gap-2 text-xs font-semibold text-[var(--text-primary)]">
                <Bot className="w-4 h-4 text-brand-500" />
                LLM &amp; MCP AI Agent Permissions (Deny by Default)
              </div>
              <div className="flex flex-wrap gap-6 pt-1">
                <label className="flex items-center gap-2 text-sm text-[var(--text-secondary)] cursor-pointer">
                  <input
                    type="checkbox"
                    checked={aiReadEnabled}
                    onChange={(e) => setAiReadEnabled(e.target.checked)}
                  />
                  Allow LLM / MCP Read (accounts, invoices, bills, journals)
                </label>
                <label className="flex items-center gap-2 text-sm text-[var(--text-secondary)] cursor-pointer">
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
              <Button
                loading={connectMutation.isPending}
                onClick={() => connectMutation.mutate()}
              >
                {connectMutation.isPending ? "Saving..." : "Save & Connect"}
              </Button>
            </div>
          </CardBody>
        </Card>
      )}

      {/* Configured Integrations List */}
      <Card className="overflow-hidden">
        <CardHeader
          title={`Configured Company Connections (${integrations?.length ?? 0})`}
          subtitle="Select a connection to inspect, read, write, sync, or toggle LLM permissions"
        />
        <div className="overflow-x-auto">
          <Table>
            <Thead>
              <Tr>
                <Th>Connection</Th>
                <Th>Provider</Th>
                <Th>Realm / Tenant ID</Th>
                <Th>Status</Th>
                <Th>LLM Read</Th>
                <Th>LLM Write</Th>
                <Th align="right">Actions</Th>
              </Tr>
            </Thead>
            <Tbody>
              {integrations?.map((rec) => {
                const selected = rec.id === activeSelectionId;
                return (
                  <Tr
                    key={rec.id}
                    onClick={() => setSelectedId(rec.id)}
                    className={`cursor-pointer transition-colors ${
                      selected
                        ? "bg-brand-50/60 dark:bg-brand-500/15"
                        : "hover:bg-[var(--bg-hover)]"
                    }`}
                  >
                    <Td className="font-medium text-[var(--text-primary)]">
                      <div className="flex items-center gap-2.5">
                        <IntegrationLogo
                          provider={rec.provider}
                          displayName={rec.display_name}
                          size="sm"
                        />
                        <span>{rec.display_name}</span>
                      </div>
                    </Td>
                    <Td className="font-mono text-xs text-[var(--text-secondary)]">
                      {rec.provider}
                    </Td>
                    <Td className="font-mono text-xs text-[var(--text-muted)]">
                      {rec.external_realm_id ?? "—"}
                    </Td>
                    <Td>
                      <Badge variant={statusBadgeVariant(rec.status)} dot>
                        {rec.status}
                      </Badge>
                    </Td>
                    <Td onClick={(e) => e.stopPropagation()}>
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
                        className={`inline-flex items-center gap-1 px-2.5 py-1 rounded-md text-xs font-medium border transition-colors ${
                          rec.ai_read_enabled
                            ? "bg-emerald-50 text-emerald-700 border-emerald-200 dark:bg-emerald-500/15 dark:text-emerald-300 dark:border-emerald-500/30"
                            : "bg-[var(--bg-subtle)] text-[var(--text-muted)] border-[var(--border-subtle)]"
                        }`}
                      >
                        <ShieldCheck className="w-3.5 h-3.5" />
                        {rec.ai_read_enabled ? "Allowed" : "Blocked"}
                      </button>
                    </Td>
                    <Td onClick={(e) => e.stopPropagation()}>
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
                        className={`inline-flex items-center gap-1 px-2.5 py-1 rounded-md text-xs font-medium border transition-colors ${
                          rec.ai_write_enabled
                            ? "bg-amber-50 text-amber-800 border-amber-200 dark:bg-amber-500/15 dark:text-amber-300 dark:border-amber-500/30"
                            : "bg-[var(--bg-subtle)] text-[var(--text-muted)] border-[var(--border-subtle)]"
                        }`}
                      >
                        <Bot className="w-3.5 h-3.5" />
                        {rec.ai_write_enabled ? "Allowed" : "Blocked"}
                      </button>
                    </Td>
                    <Td
                      align="right"
                      className="space-x-2"
                      onClick={(e) => e.stopPropagation()}
                    >
                      <button
                        type="button"
                        onClick={() => testMutation.mutate(rec.id)}
                        className="text-xs font-medium text-brand-600 dark:text-brand-400 hover:underline"
                      >
                        Test
                      </button>
                      {canManage && rec.status === "connected" && (
                        <button
                          type="button"
                          onClick={() => disconnectMutation.mutate(rec.id)}
                          className="text-xs font-medium text-rose-600 hover:underline"
                        >
                          Disconnect
                        </button>
                      )}
                    </Td>
                  </Tr>
                );
              })}
              {integrations?.length === 0 && (
                <Tr>
                  <Td
                    colSpan={7}
                    align="center"
                    className="py-8 text-xs text-[var(--text-muted)]"
                  >
                    No external accounting systems connected yet. Click &ldquo;Connect Accounting
                    App&rdquo; above to add Xero, QuickBooks Online, DATEV, Zoho Books, Sage, or
                    Exact Online.
                  </Td>
                </Tr>
              )}
            </Tbody>
          </Table>
        </div>
      </Card>

      {/* Active Connector Operations Panel */}
      {current && (
        <Card>
          <CardHeader
            icon={
              <IntegrationLogo
                provider={current.provider}
                displayName={current.display_name}
                size="lg"
              />
            }
            title={current.display_name}
            subtitle={
              <>
                Provider: <code>{current.provider}</code> · Mappings:{" "}
                <strong>{detail?.mappings_count ?? 0}</strong> · MCP scopes:{" "}
                <code>integration:read</code> / <code>integration:write</code>
              </>
            }
            action={
              <div className="flex flex-wrap items-center gap-2">
                {canSync && (
                  <Button
                    size="sm"
                    icon={<Download className="w-3.5 h-3.5" />}
                    loading={syncMutation.isPending}
                    onClick={() =>
                      syncMutation.mutate({
                        direction: "import",
                        entity_types: [
                          "accounts",
                          "customers",
                          "suppliers",
                          "invoices",
                          "bills",
                          "journals",
                        ],
                      })
                    }
                  >
                    Import All Books Data
                  </Button>
                )}
                {canManage && detail?.credentials?.client_id && (
                  <Button
                    variant="outline"
                    size="sm"
                    icon={<ExternalLink className="w-3.5 h-3.5" />}
                    onClick={async () => {
                      try {
                        const r = await api.buildIntegrationAuthorizeUrl(
                          activeOrgId,
                          current.id,
                          {
                            redirect_uri: `${window.location.origin}/integrations`,
                          }
                        );
                        setStatusMessage(
                          `OAuth2 Authorize URL ready (state=${r.state}): ${r.authorize_url}`
                        );
                      } catch (err) {
                        setErrorMessage(
                          err instanceof Error ? err.message : "Failed to build URL"
                        );
                      }
                    }}
                  >
                    Build OAuth URL
                  </Button>
                )}
                {canManage && (
                  <Button
                    variant="outline"
                    size="sm"
                    icon={<Unplug className="w-3.5 h-3.5" />}
                    onClick={() => disconnectMutation.mutate(current.id)}
                  >
                    Revoke Tokens
                  </Button>
                )}
              </div>
            }
          />
          <CardBody className="space-y-5">
            <Tabs
              active={explorerTab}
              onChange={setExplorerTab}
              items={[
                { id: "read", label: "Read External Data", icon: <Activity className="w-3.5 h-3.5" /> },
                { id: "write", label: "Write to External App", icon: <Send className="w-3.5 h-3.5" /> },
                { id: "sync", label: "Sync & Logs", icon: <RefreshCw className="w-3.5 h-3.5" /> },
                { id: "mappings", label: "ID Mappings", icon: <KeyRound className="w-3.5 h-3.5" /> },
              ]}
            />

            {explorerTab === "read" && (
              <div className="space-y-4">
                <div className="flex flex-wrap items-center gap-3">
                  <div className="w-56">
                    <Select
                      value={remoteEntity}
                      onChange={(e) => setRemoteEntity(e.target.value as RemoteEntity)}
                    >
                      <option value="accounts">Chart of Accounts</option>
                      <option value="customers">Customers</option>
                      <option value="suppliers">Suppliers / Vendors</option>
                      <option value="invoices">Sales Invoices</option>
                      <option value="bills">Supplier Bills</option>
                      <option value="journals">Journal Entries</option>
                    </Select>
                  </div>
                  <Button
                    loading={readMutation.isPending}
                    onClick={() => readMutation.mutate()}
                  >
                    {readMutation.isPending ? "Fetching..." : "Fetch Live Records"}
                  </Button>
                </div>
                {remoteRows && (
                  <pre className="p-4 rounded-xl bg-[#0b0f19] text-slate-100 text-xs overflow-auto max-h-80 border border-white/10">
                    {JSON.stringify(remoteRows, null, 2)}
                  </pre>
                )}
              </div>
            )}

            {explorerTab === "write" && canWrite && (
              <div className="space-y-4">
                <Field label={`Entity to Create on ${current.display_name}`} className="w-64">
                  <Select
                    value={writeEntity}
                    onChange={(e) => setWriteEntity(e.target.value as WriteEntity)}
                  >
                    <option value="account">Account</option>
                    <option value="journal">Balanced Journal Entry</option>
                    <option value="invoice">Sales Invoice</option>
                    <option value="bill">Supplier Bill</option>
                  </Select>
                </Field>

                {writeEntity === "account" && (
                  <div className="grid grid-cols-1 sm:grid-cols-3 gap-3">
                    <Input
                      value={accCode}
                      onChange={(e) => setAccCode(e.target.value)}
                      placeholder="Account Code"
                    />
                    <Input
                      value={accName}
                      onChange={(e) => setAccName(e.target.value)}
                      placeholder="Account Name"
                    />
                    <Select value={accType} onChange={(e) => setAccType(e.target.value)}>
                      <option value="asset">Asset</option>
                      <option value="liability">Liability</option>
                      <option value="equity">Equity</option>
                      <option value="revenue">Revenue</option>
                      <option value="expense">Expense</option>
                    </Select>
                  </div>
                )}

                {writeEntity === "journal" && (
                  <div className="grid grid-cols-1 sm:grid-cols-5 gap-3">
                    <Input
                      type="date"
                      value={journalDate}
                      onChange={(e) => setJournalDate(e.target.value)}
                    />
                    <Input
                      value={journalDebitAcc}
                      onChange={(e) => setJournalDebitAcc(e.target.value)}
                      placeholder="Debit Account Code/ID"
                    />
                    <Input
                      value={journalCreditAcc}
                      onChange={(e) => setJournalCreditAcc(e.target.value)}
                      placeholder="Credit Account Code/ID"
                    />
                    <Input
                      value={journalAmount}
                      onChange={(e) => setJournalAmount(e.target.value)}
                      placeholder="Amount"
                      className="font-mono"
                    />
                    <Input
                      value={journalNarration}
                      onChange={(e) => setJournalNarration(e.target.value)}
                      placeholder="Narration"
                    />
                  </div>
                )}

                {(writeEntity === "invoice" || writeEntity === "bill") && (
                  <div className="grid grid-cols-1 sm:grid-cols-4 gap-3">
                    <Input
                      value={invCustomerId}
                      onChange={(e) => setInvCustomerId(e.target.value)}
                      placeholder={
                        writeEntity === "invoice"
                          ? "External Customer ID"
                          : "External Supplier ID"
                      }
                    />
                    <Input
                      type="date"
                      value={journalDate}
                      onChange={(e) => setJournalDate(e.target.value)}
                    />
                    <Input
                      value={invDesc}
                      onChange={(e) => setInvDesc(e.target.value)}
                      placeholder="Line description"
                    />
                    <Input
                      value={invAmount}
                      onChange={(e) => setInvAmount(e.target.value)}
                      placeholder="Amount"
                      className="font-mono"
                    />
                  </div>
                )}

                <Button
                  loading={writeMutation.isPending}
                  onClick={() => writeMutation.mutate()}
                >
                  {writeMutation.isPending ? "Writing..." : "Write to External Platform"}
                </Button>
              </div>
            )}

            {explorerTab === "sync" && (
              <div className="space-y-4">
                {canSync && (
                  <div className="space-y-3 p-4 rounded-xl bg-[var(--bg-subtle)] border border-[var(--border-subtle)]">
                    <div className="text-xs font-medium text-[var(--text-secondary)]">
                      Entities to Import / Synchronize (automatically ordered: Accounts → Customers &amp; Suppliers → Invoices, Bills &amp; Journals)
                    </div>
                    <div className="flex flex-wrap gap-1.5">
                      {(["accounts", "customers", "suppliers", "invoices", "bills", "journals"] as const).map(
                        (ent) => {
                          const active = syncEntities.includes(ent);
                          return (
                            <button
                              key={ent}
                              type="button"
                              onClick={() => toggleSyncEntity(ent)}
                              className={`px-2.5 py-1 rounded-lg text-xs font-mono border transition-colors ${
                                active
                                  ? "bg-brand-600 text-white border-brand-600 shadow-xs"
                                  : "bg-[var(--bg-surface)] text-[var(--text-secondary)] border-[var(--border-subtle)]"
                              }`}
                            >
                              {ent}
                            </button>
                          );
                        }
                      )}
                    </div>
                    <div className="flex flex-wrap items-center gap-3 pt-1">
                      <div className="w-64">
                        <Select
                          value={syncDirection}
                          onChange={(e) =>
                            setSyncDirection(
                              e.target.value as "import" | "export" | "bidirectional"
                            )
                          }
                        >
                          <option value="import">Import into LedgerAI</option>
                          <option value="export">Export to External Platform</option>
                          <option value="bidirectional">Two-Way Bidirectional Sync</option>
                        </Select>
                      </div>
                      <Button
                        loading={syncMutation.isPending}
                        disabled={syncEntities.length === 0}
                        onClick={() => syncMutation.mutate(undefined)}
                      >
                        {syncMutation.isPending ? "Syncing..." : "Run Synchronization"}
                      </Button>
                    </div>
                  </div>
                )}

                <div className="space-y-2">
                  <h3 className="text-xs font-semibold uppercase text-[var(--text-muted)]">
                    Recent Sync Jobs
                  </h3>
                  {detail?.recent_jobs.map((job) => (
                    <div
                      key={job.id}
                      className="p-3 rounded-xl bg-slate-50 dark:bg-white/[0.03] border border-[var(--border-subtle)] text-xs flex flex-wrap items-center justify-between gap-2"
                    >
                      <div>
                        <span className="font-semibold uppercase">{job.direction}</span> ·{" "}
                        <Badge variant={statusBadgeVariant(job.status)}>{job.status}</Badge> ·
                        source: <code>{job.source_interface}</code>
                      </div>
                      <div className="font-mono text-[var(--text-muted)] tabular-nums">
                        processed {job.records_processed} · created {job.records_created} · failed{" "}
                        {job.records_failed}
                      </div>
                    </div>
                  ))}
                </div>
              </div>
            )}

            {explorerTab === "mappings" && (
              <div className="overflow-x-auto">
                <Table className="text-xs">
                  <Thead>
                    <Tr>
                      <Th>Type</Th>
                      <Th>Local UUID</Th>
                      <Th>External ID</Th>
                      <Th>External Code / Name</Th>
                    </Tr>
                  </Thead>
                  <Tbody>
                    {mappings?.map((m) => (
                      <Tr key={m.id}>
                        <Td className="uppercase font-semibold">{m.entity_type}</Td>
                        <Td className="font-mono">{m.local_entity_id}</Td>
                        <Td className="font-mono">{m.external_entity_id}</Td>
                        <Td>
                          {m.external_code} — {m.external_name}
                        </Td>
                      </Tr>
                    ))}
                    {mappings?.length === 0 && (
                      <Tr>
                        <Td
                          colSpan={4}
                          align="center"
                          className="py-6 text-[var(--text-muted)]"
                        >
                          No entity mappings recorded yet. Run an import, export, or remote write.
                        </Td>
                      </Tr>
                    )}
                  </Tbody>
                </Table>
              </div>
            )}
          </CardBody>
        </Card>
      )}
    </div>
  );
}
