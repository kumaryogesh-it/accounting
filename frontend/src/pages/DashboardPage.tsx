import { useQuery } from "@tanstack/react-query";
import { Bot, Building2, Coins, FileSearch } from "lucide-react";
import { Link } from "react-router-dom";
import { api } from "../services/api";
import { useAuth } from "../hooks/useAuth";
import { useI18n } from "../hooks/useI18n";

export function DashboardPage() {
  const { me, hasPermission } = useAuth();
  const { t } = useI18n();

  const { data: orgs } = useQuery({
    queryKey: ["organizations", { status: "active" }],
    queryFn: () => api.listOrganizations({ status: "active" }),
    enabled: hasPermission("organization:list"),
  });

  const { data: currencies } = useQuery({
    queryKey: ["currencies"],
    queryFn: api.listCurrencies,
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
      <div>
        <h1 className="text-2xl font-bold text-slate-900">{t.dashboard.title}</h1>
        <p className="text-sm text-slate-500 mt-1">{t.dashboard.subtitle}</p>
      </div>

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

        <div className="bg-white rounded-xl border border-slate-200 p-6">
          <div className="flex items-center justify-between">
            <span className="text-sm font-medium text-slate-500">
              {t.dashboard.supportedCurrencies}
            </span>
            <Coins className="w-5 h-5 text-emerald-600" />
          </div>
          <div className="mt-3 text-3xl font-bold text-slate-900">{currencies?.length ?? 0}</div>
          <div className="mt-1 text-xs text-slate-400">USD, EUR, GBP, INR, AED, JPY...</div>
        </div>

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
