import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { api } from "../services/api";

export function AuditPage() {
  const [sourceFilter, setSourceFilter] = useState("");
  const [resourceFilter, setResourceFilter] = useState("");
  const [page, setPage] = useState(1);

  const { data } = useQuery({
    queryKey: ["audit-logs", { source_interface: sourceFilter, resource_type: resourceFilter, page }],
    queryFn: () =>
      api.listAuditLogs({
        source_interface: sourceFilter || undefined,
        resource_type: resourceFilter || undefined,
        page,
      }),
  });

  const totalPages = data ? Math.max(1, Math.ceil(data.total / data.per_page)) : 1;

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-2xl font-bold text-slate-900">Immutable Audit Trail</h1>
          <p className="text-sm text-slate-500 mt-1">
            Append-only log across Web UI, REST API, and MCP agent operations
          </p>
        </div>

        <div className="flex gap-2">
          <select
            value={resourceFilter}
            onChange={(e) => {
              setResourceFilter(e.target.value);
              setPage(1);
            }}
            className="px-3 py-2 bg-white border border-slate-300 rounded-lg text-sm"
          >
            <option value="">All Resources</option>
            <option value="organization">Organization</option>
            <option value="organization_settings">Org Settings</option>
            <option value="tenant">Tenant</option>
            <option value="tenant_user">Tenant User</option>
            <option value="mcp_token">MCP Token</option>
            <option value="user">User</option>
          </select>

          <select
            value={sourceFilter}
            onChange={(e) => {
              setSourceFilter(e.target.value);
              setPage(1);
            }}
            className="px-3 py-2 bg-white border border-slate-300 rounded-lg text-sm"
          >
            <option value="">All Interfaces</option>
            <option value="web">Web UI</option>
            <option value="rest_api">REST API</option>
            <option value="mcp_http">MCP HTTP</option>
            <option value="mcp_stdio">MCP STDIO</option>
          </select>
        </div>
      </div>

      <div className="bg-white rounded-xl border border-slate-200 overflow-hidden">
        <table className="w-full text-sm text-left">
          <thead className="bg-slate-50 border-b border-slate-200 text-slate-600">
            <tr>
              <th className="px-6 py-3 font-medium">Timestamp</th>
              <th className="px-6 py-3 font-medium">Action</th>
              <th className="px-6 py-3 font-medium">Resource</th>
              <th className="px-6 py-3 font-medium">Interface</th>
              <th className="px-6 py-3 font-medium">Details</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-100">
            {data?.items.map((log) => (
              <tr key={log.id} className="align-top">
                <td className="px-6 py-3.5 text-xs text-slate-500 whitespace-nowrap">
                  {new Date(log.created_at).toLocaleString()}
                </td>
                <td className="px-6 py-3.5 font-medium text-slate-900">
                  <div>{log.action}</div>
                  {log.mcp_client_name && (
                    <span className="inline-block mt-1 px-2 py-0.5 rounded bg-violet-50 text-violet-700 text-[11px]">
                      {log.mcp_client_name}
                    </span>
                  )}
                </td>
                <td className="px-6 py-3.5 font-mono text-xs text-slate-600">
                  {log.resource_type}
                </td>
                <td className="px-6 py-3.5">
                  <span className="px-2 py-0.5 rounded bg-slate-100 font-mono text-xs">
                    {log.source_interface}
                  </span>
                </td>
                <td className="px-6 py-3.5 font-mono text-[11px] text-slate-600 max-w-md truncate">
                  {log.new_values ? JSON.stringify(log.new_values) : "—"}
                </td>
              </tr>
            ))}
          </tbody>
        </table>

        {data && (
          <div className="px-6 py-3 bg-slate-50 border-t border-slate-200 flex items-center justify-between text-xs text-slate-600">
            <span>
              Page {data.page} of {totalPages} ({data.total} total events)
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
