import { useQuery } from "@tanstack/react-query";
import { BookOpen, Bot, Building2, CheckCircle2, FileSearch, Plus, Scale } from "lucide-react";
import { Link } from "react-router-dom";
import { api } from "../services/api";
import { useAuth } from "../hooks/useAuth";
import { useActiveOrg } from "../hooks/useActiveOrg";
import { useI18n } from "../hooks/useI18n";

export function DashboardPage() {
  const { me, hasPermission } = useAuth();
  const { activeOrg, activeOrgId } = useActiveOrg();
  const { t } = useI18n();

  const { data: orgs } = useQuery({
    queryKey: ["organizations", { status: "active" }],
    queryFn: () => api.listOrganizations({ status: "active" }),
    enabled: hasPermission("organization:list"),
  });

  const { data: summary } = useQuery({
    queryKey: ["accounting-summary", activeOrgId],
    queryFn: () => api.getAccountingSummary(activeOrgId!),
    enabled: Boolean(activeOrgId) && hasPermission("ledger:read"),
  });

  const { data: mcpTokens } = useQuery({
    queryKey: ["mcp-tokens"],
    queryFn: api.listMcpTokens,
    enabled: hasPermission("mcp_token:read"),
  });

  const { data: auditLogs } = useQuery({
    queryKey: ["audit-logs", { page: 1 }],
    queryFn: () => api.listAuditLogs({ page: 1 }),
    enabled: hasPermission("audit:read"),
  });

  const activeTokens = mcpTokens?.filter((tok) => !tok.revoked_at).length ?? 0;

  return (
    <div className="space-y-8">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-2xl font-bold text-slate-900">{t.dashboard.title}</h1>
          <p className="text-sm text-slate-500 mt-1">{t.dashboard.subtitle}</p>
        </div>

        {orgs && orgs.total === 0 && hasPermission("organization:create") && (
        <div className="bg-white rounded-xl border border-brand-200 p-6 flex flex-wrap items-center justify-between gap-4">
          <div>
            <h2 className="text-base font-semibold text-slate-900">
              Create Your First Company to Begin
            </h2>
            <p className="text-sm text-slate-600 mt-1">
              Add one or more companies under your workspace with ready-to-use Chart of Accounts and
              fiscal periods, and switch between them anytime.
            </p>
          </div>
          <Link
            to="/organizations?create=1"
            className="inline-flex items-center gap-2 px-4 py-2.5 rounded-lg bg-brand-600 hover:bg-brand-700 text-white text-sm font-medium"
          >
            <Plus className="w-4 h-4" />
            Add Company
          </Link>
        </div>
      )}

      {summary && (
          <span
            className={`inline-flex items-center gap-1.5 px-3 py-1 rounded-full text-xs font-semibold ${
              summary.trial_balance_balanced
                ? "bg-emerald-50 text-emerald-700 border border-emerald-200"
                : "bg-red-50 text-red-700 border border-red-200"
            }`}
          >
            <Scale className="w-3.5 h-3.5" />
            {summary.trial_balance_balanced
              ? "Double-Entry Trial Balance Verified"
              : "Ledger Imbalance Detected"}
          </span>
        )}
      </div>

      {orgs && orgs.total === 0 && hasPermission("organization:create") && (
        <div className="bg-white rounded-xl border border-brand-200 p-6 flex flex-wrap items-center justify-between gap-4">
          <div>
            <h2 className="text-base font-semibold text-slate-900">
              Create Your First Company to Begin
            </h2>
            <p className="text-sm text-slate-600 mt-1">
              Add one or more companies under your workspace with ready-to-use Chart of Accounts and
              fiscal periods, and switch between them anytime.
            </p>
          </div>
          <Link
            to="/organizations?create=1"
            className="inline-flex items-center gap-2 px-4 py-2.5 rounded-lg bg-brand-600 hover:bg-brand-700 text-white text-sm font-medium"
          >
            <Plus className="w-4 h-4" />
            Add Company
          </Link>
        </div>
      )}

      {summary && (
        <div className="grid grid-cols-1 md:grid-cols-4 gap-4">
          <div className="bg-white rounded-xl border border-slate-200 p-5">
            <div className="text-xs font-medium text-slate-500">Total Assets ({activeOrg?.code})</div>
            <div className="mt-2 text-2xl font-bold font-mono text-slate-900">
              {summary.total_assets} {summary.currency_code}
            </div>
          </div>
          <div className="bg-white rounded-xl border border-slate-200 p-5">
            <div className="text-xs font-medium text-slate-500">Total Revenue</div>
            <div className="mt-2 text-2xl font-bold font-mono text-emerald-700">
              {summary.total_revenue} {summary.currency_code}
            </div>
          </div>
          <div className="bg-white rounded-xl border border-slate-200 p-5">
            <div className="text-xs font-medium text-slate-500">Total Expenses</div>
            <div className="mt-2 text-2xl font-bold font-mono text-amber-700">
              {summary.total_expenses} {summary.currency_code}
            </div>
          </div>
          <div className="bg-white rounded-xl border border-slate-200 p-5">
            <div className="text-xs font-medium text-slate-500">Net Profit</div>
            <div className="mt-2 text-2xl font-bold font-mono text-brand-700">
              {summary.net_profit} {summary.currency_code}
            </div>
          </div>
        </div>
      )}

      <div className="grid grid-cols-1 md:grid-cols-3 gap-6">
        <Link
          to="/organizations"
          className="bg-white rounded-xl border border-slate-200 p-6 hover:border-brand-500 transition-colors"
        >
          <div className="flex items-center justify-between">
            <span className="text-sm font-medium text-slate-500">{t.dashboard.activeOrgs}</span>
            <Building2 className="w-5 h-5 text-brand-600" />
          </div>
          <div className="mt-3 text-3xl font-bold text-slate-900">{orgs?.total ?? 0}</div>
          <div className="mt-1 text-xs text-slate-400">Tenant: {me?.tenant.slug}</div>
        </Link>

        <Link
          to="/accounting/journals"
          className="bg-white rounded-xl border border-slate-200 p-6 hover:border-brand-500 transition-colors"
        >
          <div className="flex items-center justify-between">
            <span className="text-sm font-medium text-slate-500">Posted / Draft Journals</span>
            <BookOpen className="w-5 h-5 text-emerald-600" />
          </div>
          <div className="mt-3 text-3xl font-bold text-slate-900">
            {summary ? `${summary.posted_journal_count} / ${summary.draft_journal_count}` : "—"}
          </div>
          <div className="mt-1 text-xs text-slate-400 flex items-center gap-1">
            <CheckCircle2 className="w-3 h-3 text-emerald-600" />
            Immutable posted ledger
          </div>
        </Link>

        <Link
          to="/mcp"
          className="bg-white rounded-xl border border-slate-200 p-6 hover:border-brand-500 transition-colors"
        >
          <div className="flex items-center justify-between">
            <span className="text-sm font-medium text-slate-500">{t.dashboard.mcpTokens}</span>
            <Bot className="w-5 h-5 text-violet-600" />
          </div>
          <div className="mt-3 text-3xl font-bold text-slate-900">{activeTokens}</div>
          <div className="mt-1 text-xs text-slate-400">Streamable HTTP (/mcp) & STDIO</div>
        </Link>
      </div>

      <div className="bg-white rounded-xl border border-slate-200 overflow-hidden">
        <div className="px-6 py-4 border-b border-slate-200 flex items-center justify-between">
          <div className="flex items-center gap-2">
            <FileSearch className="w-4 h-4 text-slate-500" />
            <h2 className="font-semibold text-slate-900">{t.dashboard.recentAudit}</h2>
          </div>
          <Link to="/audit" className="text-sm text-brand-600 hover:underline">
            View all
          </Link>
        </div>

        <div className="divide-y divide-slate-100">
          {auditLogs?.items.slice(0, 6).map((log) => (
            <div key={log.id} className="px-6 py-3.5 flex items-center justify-between text-sm">
              <div>
                <span className="font-medium text-slate-900">{log.action}</span>
                <span className="mx-2 text-slate-300">·</span>
                <span className="text-slate-600">{log.resource_type}</span>
                {log.mcp_client_name && (
                  <span className="ml-2 px-2 py-0.5 rounded bg-violet-50 text-violet-700 text-xs">
                    {log.mcp_client_name}
                  </span>
                )}
              </div>
              <div className="flex items-center gap-3">
                <span className="px-2 py-0.5 rounded bg-slate-100 text-slate-700 text-xs font-mono">
                  {log.source_interface}
                </span>
                <span className="text-xs text-slate-400">
                  {new Date(log.created_at).toLocaleString()}
                </span>
              </div>
            </div>
          ))}
          {(!auditLogs || auditLogs.items.length === 0) && (
            <div className="px-6 py-8 text-center text-sm text-slate-500">
              No audit events recorded yet.
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
