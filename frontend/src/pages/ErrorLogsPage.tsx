import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { AlertTriangle, CheckCircle2, Search } from "lucide-react";
import { api } from "../services/api";
import { useAuth } from "../hooks/useAuth";

export function ErrorLogsPage() {
  const { hasPermission } = useAuth();
  const queryClient = useQueryClient();

  const [severity, setSeverity] = useState("");
  const [source, setSource] = useState("");
  const [resolvedFilter, setResolvedFilter] = useState<string>("false");
  const [search, setSearch] = useState("");
  const [page, setPage] = useState(1);

  const resolvedParam =
    resolvedFilter === "true" ? true : resolvedFilter === "false" ? false : undefined;

  const { data } = useQuery({
    queryKey: ["error-logs", { severity, source, resolvedFilter, search, page }],
    queryFn: () =>
      api.listErrorLogs({
        severity: severity || undefined,
        source: source || undefined,
        resolved: resolvedParam,
        search: search || undefined,
        page,
      }),
  });

  const resolveMutation = useMutation({
    mutationFn: (id: string) => api.resolveErrorLog(id),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ["error-logs"] });
    },
  });

  const totalPages = data ? Math.max(1, Math.ceil(data.total / data.per_page)) : 1;

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-bold text-slate-900">System & Application Error Logs</h1>
        <p className="text-sm text-slate-500 mt-1">
          Persistent diagnostics captured from HTTP API, MCP server, database, proxy, and frontend
        </p>
      </div>

      <div className="flex flex-wrap gap-3">
        <div className="relative flex-1 min-w-[220px]">
          <Search className="w-4 h-4 text-slate-400 absolute left-3 top-3" />
          <input
            type="text"
            value={search}
            onChange={(e) => {
              setSearch(e.target.value);
              setPage(1);
            }}
            placeholder="Search by message, error code, or path..."
            className="w-full pl-9 pr-3 py-2 bg-white border border-slate-300 rounded-lg text-sm"
          />
        </div>

        <select
          value={severity}
          onChange={(e) => {
            setSeverity(e.target.value);
            setPage(1);
          }}
          className="px-3 py-2 bg-white border border-slate-300 rounded-lg text-sm"
        >
          <option value="">All Severities</option>
          <option value="critical">Critical</option>
          <option value="error">Error</option>
          <option value="warn">Warning</option>
        </select>

        <select
          value={source}
          onChange={(e) => {
            setSource(e.target.value);
            setPage(1);
          }}
          className="px-3 py-2 bg-white border border-slate-300 rounded-lg text-sm"
        >
          <option value="">All Sources</option>
          <option value="backend_http">Backend HTTP</option>
          <option value="backend_mcp">Backend MCP</option>
          <option value="backend_db">Database</option>
          <option value="backend_internal">Internal</option>
          <option value="frontend">Frontend</option>
          <option value="proxy">Proxy</option>
        </select>

        <select
          value={resolvedFilter}
          onChange={(e) => {
            setResolvedFilter(e.target.value);
            setPage(1);
          }}
          className="px-3 py-2 bg-white border border-slate-300 rounded-lg text-sm"
        >
          <option value="">All Statuses</option>
          <option value="false">Unresolved</option>
          <option value="true">Resolved</option>
        </select>
      </div>

      <div className="bg-white rounded-xl border border-slate-200 overflow-hidden">
        <table className="w-full text-sm text-left">
          <thead className="bg-slate-50 border-b border-slate-200 text-slate-600">
            <tr>
              <th className="px-5 py-3 font-medium">Timestamp</th>
              <th className="px-5 py-3 font-medium">Severity</th>
              <th className="px-5 py-3 font-medium">Source / Code</th>
              <th className="px-5 py-3 font-medium">Endpoint & Message</th>
              <th className="px-5 py-3 font-medium text-right">Status</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-100">
            {data?.items.map((err) => (
              <tr key={err.id} className="align-top">
                <td className="px-5 py-3.5 text-xs text-slate-500 whitespace-nowrap">
                  {new Date(err.created_at).toLocaleString()}
                </td>
                <td className="px-5 py-3.5">
                  <span
                    className={`inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-xs font-medium ${
                      err.severity === "critical"
                        ? "bg-red-100 text-red-800"
                        : err.severity === "error"
                        ? "bg-red-50 text-red-700"
                        : "bg-amber-50 text-amber-700"
                    }`}
                  >
                    <AlertTriangle className="w-3 h-3" />
                    {err.severity}
                  </span>
                </td>
                <td className="px-5 py-3.5">
                  <div className="font-mono text-xs font-semibold text-slate-800">
                    {err.error_code}
                  </div>
                  <div className="text-xs text-slate-500">{err.source}</div>
                </td>
                <td className="px-5 py-3.5 space-y-1">
                  <div className="font-mono text-xs text-slate-600">
                    {err.method} {err.path}{" "}
                    {err.http_status ? `(${err.http_status})` : ""}
                  </div>
                  <div className="text-slate-900">{err.message}</div>
                  {err.request_id && (
                    <div className="font-mono text-[11px] text-slate-400">
                      req: {err.request_id}
                    </div>
                  )}
                </td>
                <td className="px-5 py-3.5 text-right whitespace-nowrap">
                  {err.resolved ? (
                    <span className="inline-flex items-center gap-1 text-xs text-emerald-700 font-medium">
                      <CheckCircle2 className="w-3.5 h-3.5" />
                      Resolved
                    </span>
                  ) : hasPermission("error_log:manage") ? (
                    <button
                      type="button"
                      onClick={() => resolveMutation.mutate(err.id)}
                      className="px-2.5 py-1 rounded border border-slate-300 text-xs font-medium text-slate-700 hover:bg-slate-50"
                    >
                      Mark Resolved
                    </button>
                  ) : (
                    <span className="text-xs text-amber-700">Open</span>
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>

        {data?.items.length === 0 && (
          <div className="p-8 text-center text-sm text-slate-500">
            No error logs matching the current filters.
          </div>
        )}

        {data && (
          <div className="px-6 py-3 bg-slate-50 border-t border-slate-200 flex items-center justify-between text-xs text-slate-600">
            <span>
              Page {data.page} of {totalPages} ({data.total} total errors)
            </span>
            <div className="flex gap-2">
              <button
                type="button"
                disabled={page <= 1}
                onClick={() => setPage((p) => Math.max(1, p - 1))}
                className="px-3 py-1 rounded border border-slate-300 bg-white disabled:opacity-40"
              >
                Previous
              </button>
              <button
                type="button"
                disabled={page >= totalPages}
                onClick={() => setPage((p) => p + 1)}
                className="px-3 py-1 rounded border border-slate-300 bg-white disabled:opacity-40"
              >
                Next
              </button>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
