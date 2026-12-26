import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Calendar, Lock, LockOpen, ShieldCheck } from "lucide-react";
import { api, ApiError } from "../services/api";
import { useActiveOrg } from "../hooks/useActiveOrg";
import { useAuth } from "../hooks/useAuth";

export function PeriodsPage() {
  const { activeOrg, activeOrgId } = useActiveOrg();
  const { hasPermission } = useAuth();
  const queryClient = useQueryClient();

  const [fiscalYear, setFiscalYear] = useState(2026);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const { data: periods } = useQuery({
    queryKey: ["periods", activeOrgId],
    queryFn: () => api.listPeriods(activeOrgId!),
    enabled: Boolean(activeOrgId),
  });

  const genMutation = useMutation({
    mutationFn: () => api.generateFiscalYear(activeOrgId!, fiscalYear),
    onSuccess: () => {
      setErrorMsg(null);
      queryClient.invalidateQueries({ queryKey: ["periods", activeOrgId] });
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Failed to generate periods"),
  });

  const actionMutation = useMutation({
    mutationFn: ({ id, action }: { id: string; action: "lock" | "close" | "reopen" }) => {
      if (action === "lock") return api.lockPeriod(activeOrgId!, id);
      if (action === "close") return api.closePeriod(activeOrgId!, id);
      return api.reopenPeriod(activeOrgId!, id);
    },
    onSuccess: () => {
      setErrorMsg(null);
      queryClient.invalidateQueries({ queryKey: ["periods", activeOrgId] });
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Period action failed"),
  });

  if (!activeOrgId) {
    return (
      <div className="p-8 bg-white rounded-xl border border-slate-200 text-sm text-slate-500">
        Select an active organization to manage accounting periods.
      </div>
    );
  }

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-2xl font-bold text-slate-900">Accounting Periods</h1>
          <p className="text-sm text-slate-500 mt-1">
            {activeOrg?.name} — Closed & locked periods strictly reject unauthorized journal postings
          </p>
        </div>

        {hasPermission("period:manage") && (
          <div className="flex items-center gap-2">
            <input
              type="number"
              value={fiscalYear}
              onChange={(e) => setFiscalYear(Number(e.target.value))}
              className="w-24 px-3 py-2 border border-slate-300 rounded-lg text-sm bg-white"
            />
            <button
              type="button"
              disabled={genMutation.isPending}
              onClick={() => genMutation.mutate()}
              className="inline-flex items-center gap-2 px-4 py-2 rounded-lg bg-brand-600 hover:bg-brand-700 text-white text-sm font-medium"
            >
              <Calendar className="w-4 h-4" />
              Generate 12 Monthly Periods
            </button>
          </div>
        )}
      </div>

      {errorMsg && (
        <div className="p-3 rounded-lg bg-red-50 border border-red-200 text-sm text-red-700">
          {errorMsg}
        </div>
      )}

      <div className="bg-white rounded-xl border border-slate-200 overflow-hidden">
        <table className="w-full text-sm text-left">
          <thead className="bg-slate-50 border-b border-slate-200 text-slate-600">
            <tr>
              <th className="px-5 py-3 font-medium">Period</th>
              <th className="px-5 py-3 font-medium">Fiscal Year</th>
              <th className="px-5 py-3 font-medium">Date Range</th>
              <th className="px-5 py-3 font-medium">Status</th>
              <th className="px-5 py-3 font-medium text-right">Controls</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-100">
            {periods?.map((p) => (
              <tr key={p.id}>
                <td className="px-5 py-3 font-medium text-slate-900">{p.name}</td>
                <td className="px-5 py-3">{p.fiscal_year}</td>
                <td className="px-5 py-3 font-mono text-xs text-slate-600">
                  {p.start_date} → {p.end_date}
                </td>
                <td className="px-5 py-3">
                  <span
                    className={`px-2 py-0.5 rounded-full text-xs font-medium ${
                      p.status === "open"
                        ? "bg-emerald-50 text-emerald-700"
                        : p.status === "locked"
                        ? "bg-amber-50 text-amber-700"
                        : "bg-slate-100 text-slate-700"
                    }`}
                  >
                    {p.status}
                  </span>
                </td>
                <td className="px-5 py-3 text-right space-x-2">
                  {p.status === "open" && hasPermission("period:manage") && (
                    <button
                      type="button"
                      onClick={() => actionMutation.mutate({ id: p.id, action: "lock" })}
                      className="inline-flex items-center gap-1 px-2.5 py-1 rounded border border-amber-200 text-amber-700 text-xs hover:bg-amber-50"
                    >
                      <Lock className="w-3 h-3" />
                      Lock
                    </button>
                  )}
                  {p.status !== "closed" && hasPermission("period:close") && (
                    <button
                      type="button"
                      onClick={() => actionMutation.mutate({ id: p.id, action: "close" })}
                      className="inline-flex items-center gap-1 px-2.5 py-1 rounded border border-slate-300 text-slate-700 text-xs hover:bg-slate-50"
                    >
                      <ShieldCheck className="w-3 h-3" />
                      Close
                    </button>
                  )}
                  {p.status !== "open" && hasPermission("period:reopen") && (
                    <button
                      type="button"
                      onClick={() => actionMutation.mutate({ id: p.id, action: "reopen" })}
                      className="inline-flex items-center gap-1 px-2.5 py-1 rounded border border-emerald-200 text-emerald-700 text-xs hover:bg-emerald-50"
                    >
                      <LockOpen className="w-3 h-3" />
                      Reopen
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
