import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useParams, Link } from "react-router-dom";
import { ArrowLeft, Archive } from "lucide-react";
import { api, ApiError } from "../services/api";
import { useAuth } from "../hooks/useAuth";

export function OrganizationDetailPage() {
  const { id } = useParams<{ id: string }>();
  const { hasPermission } = useAuth();
  const queryClient = useQueryClient();
  const [notice, setNotice] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const { data: org, isLoading } = useQuery({
    queryKey: ["organization", id],
    queryFn: () => api.getOrganization(id!),
    enabled: Boolean(id),
  });

  const [basis, setBasis] = useState<string | null>(null);
  const [framework, setFramework] = useState<string | null>(null);
  const [timezone, setTimezone] = useState<string | null>(null);
  const [requireApproval, setRequireApproval] = useState<boolean | null>(null);

  const settingsMutation = useMutation({
    mutationFn: (body: {
      accounting_basis?: string;
      accounting_framework?: string;
      timezone?: string;
      require_journal_approval?: boolean;
    }) => api.updateOrganizationSettings(id!, body),
    onSuccess: () => {
      setErrorMsg(null);
      setNotice("Organization settings saved.");
      queryClient.invalidateQueries({ queryKey: ["organization", id] });
    },
    onError: (err) => {
      setErrorMsg(err instanceof ApiError ? err.message : "Failed to save settings");
    },
  });

  const archiveMutation = useMutation({
    mutationFn: () => api.archiveOrganization(id!),
    onSuccess: () => {
      setNotice("Organization archived.");
      queryClient.invalidateQueries({ queryKey: ["organization", id] });
      queryClient.invalidateQueries({ queryKey: ["organizations"] });
    },
    onError: (err) => {
      setErrorMsg(err instanceof ApiError ? err.message : "Failed to archive organization");
    },
  });

  if (isLoading || !org) {
    return <div className="text-sm text-slate-500">Loading organization...</div>;
  }

  const effectiveBasis = basis ?? org.settings.accounting_basis;
  const effectiveFramework = framework ?? org.settings.accounting_framework;
  const effectiveTimezone = timezone ?? org.settings.timezone;
  const effectiveApproval = requireApproval ?? org.settings.require_journal_approval;

  return (
    <div className="space-y-6">
      <div className="flex items-center justify-between">
        <div className="flex items-center gap-3">
          <Link
            to="/organizations"
            className="p-2 rounded-lg border border-slate-200 bg-white hover:bg-slate-50"
          >
            <ArrowLeft className="w-4 h-4 text-slate-600" />
          </Link>
          <div>
            <h1 className="text-2xl font-bold text-slate-900">{org.name}</h1>
            <p className="text-sm text-slate-500">
              {org.legal_name} · {org.code} · {org.functional_currency} ({org.country_code})
            </p>
          </div>
        </div>

        {org.status === "active" && hasPermission("organization:archive") && (
          <button
            type="button"
            onClick={() => archiveMutation.mutate()}
            className="inline-flex items-center gap-2 px-3 py-2 rounded-lg border border-red-200 text-red-700 hover:bg-red-50 text-sm font-medium"
          >
            <Archive className="w-4 h-4" />
            Archive Organization
          </button>
        )}
      </div>

      {notice && (
        <div className="p-3 rounded-lg bg-emerald-50 border border-emerald-200 text-sm text-emerald-800">
          {notice}
        </div>
      )}
      {errorMsg && (
        <div className="p-3 rounded-lg bg-red-50 border border-red-200 text-sm text-red-700">
          {errorMsg}
        </div>
      )}

      <div className="bg-white rounded-xl border border-slate-200 p-6 space-y-5">
        <h2 className="text-lg font-semibold text-slate-900">
          Accounting & Localization Settings
        </h2>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          <div>
            <label className="block text-xs font-medium text-slate-700 mb-1">
              Accounting Basis
            </label>
            <select
              value={effectiveBasis}
              onChange={(e) => setBasis(e.target.value)}
              disabled={!hasPermission("organization:update")}
              className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm bg-white"
            >
              <option value="accrual">Accrual</option>
              <option value="cash">Cash</option>
            </select>
          </div>

          <div>
            <label className="block text-xs font-medium text-slate-700 mb-1">
              Accounting Framework
            </label>
            <select
              value={effectiveFramework}
              onChange={(e) => setFramework(e.target.value)}
              disabled={!hasPermission("organization:update")}
              className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm bg-white"
            >
              <option value="ifrs">IFRS</option>
              <option value="ifrs_sme">IFRS for SMEs</option>
              <option value="us_gaap">US GAAP</option>
              <option value="local">Local GAAP</option>
            </select>
          </div>

          <div>
            <label className="block text-xs font-medium text-slate-700 mb-1">Timezone</label>
            <input
              type="text"
              value={effectiveTimezone}
              onChange={(e) => setTimezone(e.target.value)}
              disabled={!hasPermission("organization:update")}
              className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm"
            />
          </div>

          <div className="flex items-center gap-2 pt-5">
            <input
              id="requireApproval"
              type="checkbox"
              checked={effectiveApproval}
              onChange={(e) => setRequireApproval(e.target.checked)}
              disabled={!hasPermission("organization:update")}
              className="rounded border-slate-300"
            />
            <label htmlFor="requireApproval" className="text-sm text-slate-700">
              Require approval before posting journal entries
            </label>
          </div>
        </div>

        {hasPermission("organization:update") && (
          <div className="flex justify-end">
            <button
              type="button"
              disabled={settingsMutation.isPending}
              onClick={() =>
                settingsMutation.mutate({
                  accounting_basis: effectiveBasis,
                  accounting_framework: effectiveFramework,
                  timezone: effectiveTimezone,
                  require_journal_approval: effectiveApproval,
                })
              }
              className="px-4 py-2 rounded-lg bg-brand-600 hover:bg-brand-700 text-white text-sm font-medium"
            >
              {settingsMutation.isPending ? "Saving..." : "Save Settings"}
            </button>
          </div>
        )}
      </div>
    </div>
  );
}
