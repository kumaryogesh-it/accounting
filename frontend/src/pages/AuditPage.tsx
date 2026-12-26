import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  AlertTriangle,
  Bot,
  CheckCircle2,
  ClipboardCheck,
  Download,
  Eye,
  FileSearch,
  GitBranch,
  History,
  RefreshCw,
  ShieldAlert,
  ShieldCheck,
} from "lucide-react";
import { api, ApiError } from "../services/api";
import { useOptionalActiveOrg } from "../hooks/useActiveOrg";
import { useOptionalAuth } from "../hooks/useAuth";
import type { AuditFinding, AuditLog, AuditWorkpaper } from "../types/api";
import {
  Alert,
  Badge,
  Button,
  Card,
  CardBody,
  CardHeader,
  Field,
  Input,
  Modal,
  PageHeader,
  Select,
  StatCard,
  Tabs,
  Textarea,
  statusBadgeVariant,
} from "../components/ui";

type AuditTab = "workbench" | "trail" | "workpapers";

function severityBadgeVariant(severity: string) {
  switch (severity) {
    case "critical":
    case "high":
      return "danger" as const;
    case "medium":
      return "warning" as const;
    case "low":
      return "info" as const;
    default:
      return "neutral" as const;
  }
}

export function AuditPage() {
  const activeOrgCtx = useOptionalActiveOrg();
  const activeOrg = activeOrgCtx?.activeOrg ?? null;
  const activeOrgId = activeOrgCtx?.activeOrgId ?? null;
  const authCtx = useOptionalAuth();
  const queryClient = useQueryClient();

  const canReview = authCtx ? authCtx.hasPermission("audit:review") : false;

  const [tab, setTab] = useState<AuditTab>("workbench");
  const [notice, setNotice] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [exportingFmt, setExportingFmt] = useState<string | null>(null);

  // Immutable Audit Trail filters
  const [sourceFilter, setSourceFilter] = useState("");
  const [resourceFilter, setResourceFilter] = useState("");
  const [trailSearch, setTrailSearch] = useState("");
  const [scopeToOrg, setScopeToOrg] = useState(Boolean(activeOrgId));
  const [page, setPage] = useState(1);

  // Diff viewer modal for raw audit log
  const [selectedLog, setSelectedLog] = useState<AuditLog | null>(null);

  // Workpaper review modal
  const [reviewTarget, setReviewTarget] = useState<{
    finding_key: string;
    category: string;
    severity: string;
    status: string;
    title: string;
    resource_type: string | null;
    resource_id: string | null;
    auditor_notes: string;
  } | null>(null);

  // Provenance modal
  const [provenanceTarget, setProvenanceTarget] = useState<{
    resourceType: string;
    resourceId: string;
  } | null>(null);

  const {
    data: workbench,
    isLoading: wbLoading,
    refetch: refetchWorkbench,
  } = useQuery({
    queryKey: ["audit-workbench", activeOrgId],
    queryFn: () => api.getAuditWorkbench(activeOrgId!),
    enabled: Boolean(activeOrgId),
  });

  const { data: logsData, isLoading: logsLoading } = useQuery({
    queryKey: [
      "audit-logs",
      {
        organization_id: scopeToOrg && activeOrgId ? activeOrgId : undefined,
        source_interface: sourceFilter,
        resource_type: resourceFilter,
        search: trailSearch,
        page,
      },
    ],
    queryFn: () =>
      api.listAuditLogs({
        organization_id: scopeToOrg && activeOrgId ? activeOrgId : undefined,
        source_interface: sourceFilter || undefined,
        resource_type: resourceFilter || undefined,
        search: trailSearch.trim() || undefined,
        page,
      }),
  });

  const { data: provenanceData, isLoading: provLoading } = useQuery({
    queryKey: [
      "audit-provenance",
      activeOrgId,
      provenanceTarget?.resourceType,
      provenanceTarget?.resourceId,
    ],
    queryFn: () =>
      api.traceAuditProvenance(
        activeOrgId!,
        provenanceTarget!.resourceType,
        provenanceTarget!.resourceId
      ),
    enabled: Boolean(activeOrgId && provenanceTarget),
  });

  const upsertWpMut = useMutation({
    mutationFn: () =>
      api.upsertAuditWorkpaper(activeOrgId!, {
        finding_key: reviewTarget!.finding_key,
        category: reviewTarget!.category,
        severity: reviewTarget!.severity,
        status: reviewTarget!.status,
        title: reviewTarget!.title,
        resource_type: reviewTarget!.resource_type,
        resource_id: reviewTarget!.resource_id,
        auditor_notes: reviewTarget!.auditor_notes,
      }),
    onSuccess: (saved) => {
      setReviewTarget(null);
      setErrorMsg(null);
      setNotice(`Saved auditor workpaper '${saved.finding_key}' (${saved.status}).`);
      queryClient.invalidateQueries({ queryKey: ["audit-workbench", activeOrgId] });
      queryClient.invalidateQueries({ queryKey: ["audit-logs"] });
    },
    onError: (e: unknown) => {
      setErrorMsg(e instanceof ApiError ? e.message : "Failed to save workpaper.");
    },
  });

  const handleExport = async (fmt: "pdf" | "xlsx" | "csv" | "json") => {
    if (!activeOrgId) return;
    setErrorMsg(null);
    setExportingFmt(fmt);
    try {
      await api.downloadAuditPack(activeOrgId, fmt);
    } catch (e: unknown) {
      setErrorMsg(e instanceof Error ? e.message : "Export failed");
    } finally {
      setExportingFmt(null);
    }
  };

  const openFindingReview = (f: AuditFinding) => {
    setReviewTarget({
      finding_key: f.finding_key,
      category: f.category,
      severity: f.severity,
      status: f.workpaper_status || "in_review",
      title: f.title,
      resource_type: f.resource_type,
      resource_id: f.resource_id,
      auditor_notes: f.auditor_notes,
    });
  };

  const openWorkpaperReview = (w: AuditWorkpaper) => {
    setReviewTarget({
      finding_key: w.finding_key,
      category: w.category,
      severity: w.severity,
      status: w.status,
      title: w.title,
      resource_type: w.resource_type,
      resource_id: w.resource_id,
      auditor_notes: w.auditor_notes,
    });
  };

  const totalPages = logsData ? Math.max(1, Math.ceil(logsData.total / logsData.per_page)) : 1;
  const effectiveTab: AuditTab = activeOrgId ? tab : "trail";

  return (
    <div className="space-y-6 animate-fade-up">
      <PageHeader
        title="Audit Workbench & Trail"
        subtitle={
          activeOrg
            ? `${activeOrg.name} — Automated financial controls, anomaly screening, provenance tracing, auditor workpapers, and immutable event logs.`
            : "Append-only audit trail across Web UI, REST API, and MCP agent operations."
        }
        badge={
          workbench && (
            <Badge variant={workbench.health_score >= 85 ? "success" : "warning"} dot>
              Audit Score {workbench.health_score}/100
            </Badge>
          )
        }
        actions={
          activeOrgId && (
            <div className="flex flex-wrap items-center gap-2">
              <Button
                variant="secondary"
                size="sm"
                icon={<RefreshCw className="w-3.5 h-3.5" />}
                onClick={() => refetchWorkbench()}
              >
                Re-Scan Controls
              </Button>
              {(["pdf", "xlsx", "csv"] as const).map((fmt) => (
                <Button
                  key={fmt}
                  variant="outline"
                  size="sm"
                  icon={<Download className="w-3.5 h-3.5" />}
                  loading={exportingFmt === fmt}
                  disabled={exportingFmt !== null}
                  onClick={() => handleExport(fmt)}
                >
                  {fmt.toUpperCase()}
                </Button>
              ))}
            </div>
          )
        }
      />

      {notice && (
        <Alert
          tone="success"
          action={
            <button type="button" onClick={() => setNotice(null)} className="text-xs underline">
              Dismiss
            </button>
          }
        >
          {notice}
        </Alert>
      )}
      {errorMsg && (
        <Alert
          tone="error"
          action={
            <button type="button" onClick={() => setErrorMsg(null)} className="text-xs underline">
              Dismiss
            </button>
          }
        >
          {errorMsg}
        </Alert>
      )}

      {workbench && (
        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
          <StatCard
            label="Audit Health Score"
            value={`${workbench.health_score} / 100`}
            icon={<ShieldCheck className="w-4 h-4" />}
            tone={
              workbench.health_score >= 85
                ? "success"
                : workbench.health_score >= 60
                ? "warning"
                : "danger"
            }
            hint={`${workbench.controls_passed} of ${workbench.total_controls} controls passing`}
          />
          <StatCard
            label="Open Findings & Anomalies"
            value={workbench.open_findings_count}
            icon={<AlertTriangle className="w-4 h-4" />}
            tone={workbench.open_findings_count > 0 ? "warning" : "success"}
            hint="SoD, duplicates, outliers, cutoff"
          />
          <StatCard
            label="Cleared Workpapers"
            value={workbench.cleared_findings_count}
            icon={<ClipboardCheck className="w-4 h-4" />}
            tone="brand"
            hint={`${workbench.workpapers.length} total saved reviews`}
          />
          <StatCard
            label="MCP / AI Agent Operations"
            value={workbench.mcp_assisted_events_count}
            icon={<Bot className="w-4 h-4" />}
            hint="Full provenance logged"
          />
        </div>
      )}

      {activeOrgId && (
        <Tabs
          active={effectiveTab}
          onChange={setTab}
          items={[
            {
              id: "workbench",
              label: "Audit Checks & Anomalies",
              icon: <ShieldAlert className="w-4 h-4" />,
              count: workbench?.findings.length,
            },
            {
              id: "trail",
              label: "Immutable Audit Trail",
              icon: <History className="w-4 h-4" />,
              count: logsData?.total,
            },
            {
              id: "workpapers",
              label: "Auditor Workpapers",
              icon: <ClipboardCheck className="w-4 h-4" />,
              count: workbench?.workpapers.length,
            },
          ]}
        />
      )}

      {/* TAB 1: Automated Audit Checks & Anomalies */}
      {effectiveTab === "workbench" && activeOrgId && (
        <div className="space-y-6">
          {wbLoading && (
            <div className="text-sm text-[var(--text-muted)]">
              Running double-entry, SoD, duplicate, and anomaly checks...
            </div>
          )}
          {workbench && (
            <>
              <Card>
                <CardHeader
                  title="Automated Financial Control Checklist"
                  subtitle="Deterministic continuous auditing across GL, AR, AP, Banking, Payroll, Tax, and MCP activity."
                  icon={<ShieldCheck className="w-4 h-4" />}
                />
                <CardBody>
                  <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
                    {workbench.control_checks.map((chk) => (
                      <div
                        key={chk.check_code}
                        className="p-3.5 rounded-xl border border-[var(--border-subtle)] bg-slate-50/50 dark:bg-white/[0.02] flex items-start justify-between gap-3"
                      >
                        <div className="space-y-1 min-w-0">
                          <div className="flex items-center gap-2">
                            <span className="font-mono text-[11px] font-semibold text-[var(--text-muted)]">
                              {chk.check_code}
                            </span>
                            <span className="text-sm font-medium text-[var(--text-primary)] truncate">
                              {chk.title}
                            </span>
                          </div>
                          <p className="text-xs text-[var(--text-secondary)]">{chk.summary}</p>
                        </div>
                        <Badge
                          variant={
                            chk.status === "passed"
                              ? "success"
                              : chk.status === "warning"
                              ? "warning"
                              : "danger"
                          }
                          dot
                        >
                          {chk.status}
                        </Badge>
                      </div>
                    ))}
                  </div>
                </CardBody>
              </Card>

              <Card className="overflow-hidden">
                <CardHeader
                  title="Detected Anomalies & Items for Accountant Review"
                  subtitle="Flag, trace provenance, or sign off exceptions with permanent auditor workpaper notes."
                  icon={<FileSearch className="w-4 h-4" />}
                />
                <div className="overflow-x-auto">
                  <table className="w-full text-sm text-left">
                    <thead className="bg-slate-50/80 dark:bg-white/[0.03] border-b border-[var(--border-subtle)] text-[11px] uppercase tracking-wider text-[var(--text-muted)]">
                      <tr>
                        <th className="px-4 py-2.5 font-semibold">Severity</th>
                        <th className="px-4 py-2.5 font-semibold">Finding & Recommendation</th>
                        <th className="px-4 py-2.5 font-semibold text-right">Amount</th>
                        <th className="px-4 py-2.5 font-semibold">Workpaper</th>
                        <th className="px-4 py-2.5 font-semibold text-right">Actions</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-[var(--border-subtle)]">
                      {workbench.findings.map((f) => (
                        <tr
                          key={f.finding_key}
                          className="hover:bg-slate-50/60 dark:hover:bg-white/[0.02]"
                        >
                          <td className="px-4 py-3 align-top whitespace-nowrap">
                            <Badge variant={severityBadgeVariant(f.severity)} dot>
                              {f.severity}
                            </Badge>
                            <div className="text-[11px] text-[var(--text-muted)] mt-1 font-mono">
                              {f.category}
                            </div>
                          </td>
                          <td className="px-4 py-3 align-top">
                            <div className="font-medium text-[var(--text-primary)]">{f.title}</div>
                            <div className="text-xs text-[var(--text-secondary)] mt-0.5">
                              {f.description}
                            </div>
                            <div className="text-xs text-brand-600 dark:text-brand-400 mt-1">
                              Recommendation: {f.recommendation}
                            </div>
                            {f.auditor_notes && (
                              <div className="text-xs text-emerald-700 dark:text-emerald-300 mt-1 italic">
                                Auditor Note: &ldquo;{f.auditor_notes}&rdquo;
                              </div>
                            )}
                          </td>
                          <td className="px-4 py-3 align-top text-right font-mono tabular-nums whitespace-nowrap">
                            {f.amount ? `${f.amount} ${f.currency_code ?? ""}` : "—"}
                            {f.event_date && (
                              <div className="text-[11px] text-[var(--text-muted)]">
                                {f.event_date}
                              </div>
                            )}
                          </td>
                          <td className="px-4 py-3 align-top whitespace-nowrap">
                            <Badge
                              variant={
                                f.workpaper_status === "cleared" ||
                                f.workpaper_status === "resolved"
                                  ? "success"
                                  : f.workpaper_status === "flagged"
                                  ? "danger"
                                  : "warning"
                              }
                            >
                              {f.workpaper_status}
                            </Badge>
                          </td>
                          <td className="px-4 py-3 align-top text-right whitespace-nowrap">
                            <div className="inline-flex items-center gap-1.5">
                              {f.resource_type &&
                                f.resource_id &&
                                f.resource_type !== "organization" && (
                                  <Button
                                    size="sm"
                                    variant="ghost"
                                    icon={<GitBranch className="w-3.5 h-3.5" />}
                                    onClick={() =>
                                      setProvenanceTarget({
                                        resourceType: f.resource_type!,
                                        resourceId: f.resource_id!,
                                      })
                                    }
                                  >
                                    Trace
                                  </Button>
                                )}
                              {canReview && (
                                <Button
                                  size="sm"
                                  variant="secondary"
                                  icon={<ClipboardCheck className="w-3.5 h-3.5" />}
                                  onClick={() => openFindingReview(f)}
                                >
                                  Review
                                </Button>
                              )}
                            </div>
                          </td>
                        </tr>
                      ))}
                      {workbench.findings.length === 0 && (
                        <tr>
                          <td
                            colSpan={5}
                            className="px-4 py-8 text-center text-sm text-emerald-600 dark:text-emerald-400"
                          >
                            All automated audit checks passed with zero open exceptions!
                          </td>
                        </tr>
                      )}
                    </tbody>
                  </table>
                </div>
              </Card>
            </>
          )}
        </div>
      )}

      {/* TAB 2: Immutable Audit Trail */}
      {effectiveTab === "trail" && (
        <div className="space-y-4">
          <Card>
            <CardBody className="flex flex-wrap items-end justify-between gap-3 py-3.5">
              <div className="flex flex-wrap items-end gap-3">
                <Field label="Search Action / MCP Client" className="w-56">
                  <Input
                    value={trailSearch}
                    onChange={(e) => {
                      setTrailSearch(e.target.value);
                      setPage(1);
                    }}
                    placeholder="e.g. journal, invoice, Claude..."
                  />
                </Field>
                <Field label="Resource Type" className="w-44">
                  <Select
                    value={resourceFilter}
                    onChange={(e) => {
                      setResourceFilter(e.target.value);
                      setPage(1);
                    }}
                  >
                    <option value="">All Resources</option>
                    <option value="organization">Organization</option>
                    <option value="journal_entry">Journal Entry</option>
                    <option value="invoice">Invoice</option>
                    <option value="bill">Bill</option>
                    <option value="inventory_movement">Inventory Movement</option>
                    <option value="payroll_run">Payroll Run</option>
                    <option value="tax_return">Tax Return</option>
                    <option value="audit_workpaper">Audit Workpaper</option>
                    <option value="mcp_token">MCP Token</option>
                  </Select>
                </Field>
                <Field label="Interface" className="w-40">
                  <Select
                    value={sourceFilter}
                    onChange={(e) => {
                      setSourceFilter(e.target.value);
                      setPage(1);
                    }}
                  >
                    <option value="">All Interfaces</option>
                    <option value="web">Web UI</option>
                    <option value="rest_api">REST API</option>
                    <option value="mcp_http">MCP HTTP</option>
                    <option value="mcp_stdio">MCP STDIO</option>
                  </Select>
                </Field>
              </div>
              {activeOrgId && (
                <label className="inline-flex items-center gap-2 text-xs text-[var(--text-secondary)] pb-2 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={scopeToOrg}
                    onChange={(e) => {
                      setScopeToOrg(e.target.checked);
                      setPage(1);
                    }}
                  />
                  <span>Active company only ({activeOrg?.code})</span>
                </label>
              )}
            </CardBody>
          </Card>

          <Card className="overflow-hidden">
            <div className="overflow-x-auto">
              <table className="w-full text-sm text-left">
                <thead className="bg-slate-50/80 dark:bg-white/[0.03] border-b border-[var(--border-subtle)] text-[11px] uppercase tracking-wider text-[var(--text-muted)]">
                  <tr>
                    <th className="px-5 py-2.5 font-semibold">Timestamp</th>
                    <th className="px-5 py-2.5 font-semibold">Action & Agent</th>
                    <th className="px-5 py-2.5 font-semibold">Resource</th>
                    <th className="px-5 py-2.5 font-semibold">Interface</th>
                    <th className="px-5 py-2.5 font-semibold">Payload</th>
                    <th className="px-5 py-2.5 font-semibold text-right">Inspect</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-[var(--border-subtle)]">
                  {logsLoading && (
                    <tr>
                      <td colSpan={6} className="px-5 py-6 text-center text-xs text-[var(--text-muted)]">
                        Loading audit events...
                      </td>
                    </tr>
                  )}
                  {logsData?.items.map((log) => (
                    <tr
                      key={log.id}
                      className="align-top hover:bg-slate-50/60 dark:hover:bg-white/[0.02]"
                    >
                      <td className="px-5 py-3 text-xs text-[var(--text-muted)] whitespace-nowrap font-mono">
                        {new Date(log.created_at).toLocaleString()}
                      </td>
                      <td className="px-5 py-3 font-medium text-[var(--text-primary)]">
                        <div>{log.action}</div>
                        {log.mcp_client_name && (
                          <span className="inline-block mt-1 px-2 py-0.5 rounded bg-violet-100 text-violet-700 dark:bg-violet-500/20 dark:text-violet-300 text-[11px]">
                            {log.mcp_client_name}
                          </span>
                        )}
                      </td>
                      <td className="px-5 py-3 font-mono text-xs text-[var(--text-secondary)]">
                        {log.resource_type}
                      </td>
                      <td className="px-5 py-3">
                        <Badge variant="neutral">{log.source_interface}</Badge>
                      </td>
                      <td className="px-5 py-3 font-mono text-[11px] text-[var(--text-muted)] max-w-sm truncate">
                        {log.new_values ? JSON.stringify(log.new_values) : "—"}
                      </td>
                      <td className="px-5 py-3 text-right whitespace-nowrap">
                        <div className="inline-flex items-center gap-1">
                          {activeOrgId && log.resource_id && (
                            <Button
                              size="sm"
                              variant="ghost"
                              icon={<GitBranch className="w-3.5 h-3.5" />}
                              onClick={() =>
                                setProvenanceTarget({
                                  resourceType: log.resource_type,
                                  resourceId: log.resource_id!,
                                })
                              }
                            >
                              Trace
                            </Button>
                          )}
                          <Button
                            size="sm"
                            variant="ghost"
                            icon={<Eye className="w-3.5 h-3.5" />}
                            onClick={() => setSelectedLog(log)}
                          >
                            Diff
                          </Button>
                        </div>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>

            {logsData && (
              <div className="px-5 py-3 bg-slate-50/90 dark:bg-white/[0.03] border-t border-[var(--border-subtle)] flex items-center justify-between text-xs text-[var(--text-secondary)]">
                <span>
                  Page {logsData.page} of {totalPages} ({logsData.total} total events)
                </span>
                <div className="flex gap-2">
                  <Button
                    size="sm"
                    variant="secondary"
                    disabled={page <= 1}
                    onClick={() => setPage((p) => Math.max(1, p - 1))}
                  >
                    Previous
                  </Button>
                  <Button
                    size="sm"
                    variant="secondary"
                    disabled={page >= totalPages}
                    onClick={() => setPage((p) => p + 1)}
                  >
                    Next
                  </Button>
                </div>
              </div>
            )}
          </Card>
        </div>
      )}

      {/* TAB 3: Auditor Workpapers */}
      {effectiveTab === "workpapers" && activeOrgId && (
        <Card className="overflow-hidden">
          <CardHeader
            title="Signed Auditor Workpapers"
            subtitle="Permanent sign-off register for reviewed exceptions, fraud/duplicate checks, and control verification."
            icon={<ClipboardCheck className="w-4 h-4" />}
          />
          <div className="overflow-x-auto">
            <table className="w-full text-sm text-left">
              <thead className="bg-slate-50/80 dark:bg-white/[0.03] border-b border-[var(--border-subtle)] text-[11px] uppercase tracking-wider text-[var(--text-muted)]">
                <tr>
                  <th className="px-4 py-2.5 font-semibold">Finding Key / Title</th>
                  <th className="px-4 py-2.5 font-semibold">Status</th>
                  <th className="px-4 py-2.5 font-semibold">Auditor Notes</th>
                  <th className="px-4 py-2.5 font-semibold">Reviewed</th>
                  <th className="px-4 py-2.5 font-semibold text-right">Edit</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-[var(--border-subtle)]">
                {workbench?.workpapers.map((w) => (
                  <tr key={w.id}>
                    <td className="px-4 py-3">
                      <div className="font-mono text-xs text-[var(--text-muted)]">
                        {w.finding_key}
                      </div>
                      <div className="font-medium text-[var(--text-primary)]">{w.title}</div>
                    </td>
                    <td className="px-4 py-3">
                      <Badge variant={statusBadgeVariant(w.status)} dot>
                        {w.status}
                      </Badge>
                    </td>
                    <td className="px-4 py-3 text-xs text-[var(--text-secondary)]">
                      {w.auditor_notes || "—"}
                    </td>
                    <td className="px-4 py-3 font-mono text-xs text-[var(--text-muted)]">
                      {w.reviewed_at ? new Date(w.reviewed_at).toLocaleString() : "—"}
                    </td>
                    <td className="px-4 py-3 text-right">
                      {canReview && (
                        <Button
                          size="sm"
                          variant="secondary"
                          onClick={() => openWorkpaperReview(w)}
                        >
                          Update
                        </Button>
                      )}
                    </td>
                  </tr>
                ))}
                {(workbench?.workpapers.length ?? 0) === 0 && (
                  <tr>
                    <td colSpan={5} className="px-4 py-6 text-center text-xs text-[var(--text-muted)]">
                      No auditor workpapers recorded yet. Click Review on any detected finding to log a sign-off.
                    </td>
                  </tr>
                )}
              </tbody>
            </table>
          </div>
        </Card>
      )}

      {/* Workpaper Review Modal */}
      <Modal
        open={Boolean(reviewTarget)}
        onClose={() => setReviewTarget(null)}
        title="Auditor Workpaper Review & Sign-Off"
        subtitle={reviewTarget?.finding_key}
        maxWidth="max-w-lg"
        footer={
          <div className="flex justify-end gap-2">
            <Button variant="secondary" onClick={() => setReviewTarget(null)}>
              Cancel
            </Button>
            <Button
              variant="primary"
              icon={<CheckCircle2 className="w-4 h-4" />}
              loading={upsertWpMut.isPending}
              onClick={() => upsertWpMut.mutate()}
            >
              Save Workpaper Sign-Off
            </Button>
          </div>
        }
      >
        {reviewTarget && (
          <div className="space-y-4">
            <div className="text-sm font-medium text-[var(--text-primary)]">
              {reviewTarget.title}
            </div>
            <Field label="Review Decision">
              <Select
                value={reviewTarget.status}
                onChange={(e) =>
                  setReviewTarget((prev) => (prev ? { ...prev, status: e.target.value } : null))
                }
              >
                <option value="in_review">In Review (Under Investigation)</option>
                <option value="cleared">Cleared (Valid & Documented)</option>
                <option value="flagged">Flagged (Requires Correction)</option>
                <option value="resolved">Resolved (Corrected via Reversal/Adjustment)</option>
              </Select>
            </Field>
            <Field label="Auditor Investigation Notes & Evidence Reference">
              <Textarea
                rows={4}
                value={reviewTarget.auditor_notes}
                onChange={(e) =>
                  setReviewTarget((prev) =>
                    prev ? { ...prev, auditor_notes: e.target.value } : null
                  )
                }
                placeholder="Verified supporting vendor contract, bank statement match, or supervisor sign-off..."
              />
            </Field>
          </div>
        )}
      </Modal>

      {/* Provenance Trace Modal */}
      <Modal
        open={Boolean(provenanceTarget)}
        onClose={() => setProvenanceTarget(null)}
        title="Document-to-Ledger Audit Provenance"
        subtitle={
          provenanceTarget
            ? `${provenanceTarget.resourceType} · ${provenanceTarget.resourceId}`
            : undefined
        }
        maxWidth="max-w-3xl"
        footer={
          <div className="flex justify-end">
            <Button variant="secondary" onClick={() => setProvenanceTarget(null)}>
              Close
            </Button>
          </div>
        }
      >
        {provLoading ? (
          <div className="p-4 text-sm text-[var(--text-muted)]">Tracing provenance chain...</div>
        ) : provenanceData ? (
          <div className="space-y-4">
            {provenanceData.document_number && (
              <div className="p-3.5 rounded-xl border border-[var(--border-subtle)] bg-slate-50/70 dark:bg-white/[0.03] flex items-center justify-between">
                <div>
                  <div className="text-xs text-[var(--text-muted)]">1. Source Document</div>
                  <div className="font-mono text-sm font-semibold">
                    {provenanceData.document_number} ({provenanceData.document_status})
                  </div>
                </div>
                <div className="font-mono font-semibold text-sm">
                  {provenanceData.document_amount}
                </div>
              </div>
            )}

            {provenanceData.journal && (
              <div className="p-3.5 rounded-xl border border-[var(--border-subtle)] bg-slate-50/70 dark:bg-white/[0.03] flex items-center justify-between">
                <div>
                  <div className="text-xs text-[var(--text-muted)]">
                    2. General Ledger Journal ({provenanceData.journal.line_count} lines)
                  </div>
                  <div className="font-mono text-sm font-semibold">
                    {provenanceData.journal.journal_number} · {provenanceData.journal.posting_date}
                  </div>
                  <div className="text-xs text-[var(--text-secondary)]">
                    {provenanceData.journal.description}
                  </div>
                </div>
                <div className="text-right">
                  <Badge variant={provenanceData.journal.is_balanced ? "success" : "danger"}>
                    {provenanceData.journal.is_balanced ? "Balanced" : "Unbalanced"}
                  </Badge>
                  <div className="font-mono text-xs mt-1">
                    Dr {provenanceData.journal.total_debit} / Cr{" "}
                    {provenanceData.journal.total_credit}
                  </div>
                </div>
              </div>
            )}

            <div className="space-y-2">
              <div className="text-xs font-semibold text-[var(--text-primary)]">
                3. Linked Immutable Audit Events ({provenanceData.audit_events.length})
              </div>
              <div className="border border-[var(--border-subtle)] rounded-xl divide-y divide-[var(--border-subtle)] max-h-56 overflow-y-auto">
                {provenanceData.audit_events.map((ev) => (
                  <div key={ev.id} className="px-3 py-2 text-xs flex justify-between gap-2">
                    <div>
                      <span className="font-semibold">{ev.action}</span> via{" "}
                      <span className="font-mono">{ev.source_interface}</span>
                      {ev.mcp_client_name && ` (${ev.mcp_client_name})`}
                    </div>
                    <span className="font-mono text-[var(--text-muted)] shrink-0">
                      {new Date(ev.created_at).toLocaleString()}
                    </span>
                  </div>
                ))}
              </div>
            </div>
          </div>
        ) : null}
      </Modal>

      {/* Before/After JSON Diff Modal */}
      <Modal
        open={Boolean(selectedLog)}
        onClose={() => setSelectedLog(null)}
        title={selectedLog ? `Audit Event Diff: ${selectedLog.action}` : "Audit Event Diff"}
        subtitle={
          selectedLog
            ? `${selectedLog.resource_type} · ${selectedLog.source_interface} · ${new Date(
                selectedLog.created_at
              ).toLocaleString()}`
            : undefined
        }
        maxWidth="max-w-3xl"
        footer={
          <div className="flex justify-end">
            <Button variant="secondary" onClick={() => setSelectedLog(null)}>
              Close
            </Button>
          </div>
        }
      >
        {selectedLog && (
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-4 text-xs">
            <div className="space-y-1">
              <div className="font-semibold text-[var(--text-muted)]">Previous Values</div>
              <pre className="p-3 rounded-lg bg-slate-100 dark:bg-white/5 overflow-x-auto font-mono">
                {selectedLog.previous_values
                  ? JSON.stringify(selectedLog.previous_values, null, 2)
                  : "null"}
              </pre>
            </div>
            <div className="space-y-1">
              <div className="font-semibold text-[var(--text-muted)]">New Values</div>
              <pre className="p-3 rounded-lg bg-slate-100 dark:bg-white/5 overflow-x-auto font-mono">
                {selectedLog.new_values ? JSON.stringify(selectedLog.new_values, null, 2) : "null"}
              </pre>
            </div>
          </div>
        )}
      </Modal>
    </div>
  );
}
