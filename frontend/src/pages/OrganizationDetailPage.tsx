import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useParams, Link, useNavigate } from "react-router-dom";
import { ArrowLeft, Archive, ArrowRight } from "lucide-react";
import { api, ApiError } from "../services/api";
import { useAuth } from "../hooks/useAuth";
import { useOptionalActiveOrg } from "../hooks/useActiveOrg";

export function OrganizationDetailPage() {
  const { id } = useParams<{ id: string }>();
  const { hasPermission } = useAuth();
  const activeOrgCtx = useOptionalActiveOrg();
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const [notice, setNotice] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const { data: org, isLoading } = useQuery({
    queryKey: ["organization", id],
    queryFn: () => api.getOrganization(id!),
    enabled: Boolean(id),
  });

  const [name, setName] = useState<string | null>(null);
  const [legalName, setLegalName] = useState<string | null>(null);
  const [taxId, setTaxId] = useState<string | null>(null);
  const [countryCode, setCountryCode] = useState<string | null>(null);

  const [basis, setBasis] = useState<string | null>(null);
  const [framework, setFramework] = useState<string | null>(null);
  const [timezone, setTimezone] = useState<string | null>(null);
  const [defaultLanguage, setDefaultLanguage] = useState<string | null>(null);
  const [fiscalMonth, setFiscalMonth] = useState<number | null>(null);
  const [requireApproval, setRequireApproval] = useState<boolean | null>(null);

  const profileMutation = useMutation({
    mutationFn: (body: {
      name?: string;
      legal_name?: string;
      tax_id?: string;
      country_code?: string;
    }) => api.updateOrganization(id!, body),
    onSuccess: () => {
      setErrorMsg(null);
      setNotice("Organization profile updated.");
      queryClient.invalidateQueries({ queryKey: ["organization", id] });
      queryClient.invalidateQueries({ queryKey: ["organizations"] });
    },
    onError: (err) => {
      setErrorMsg(err instanceof ApiError ? err.message : "Failed to update organization");
    },
  });

  const settingsMutation = useMutation({
    mutationFn: (body: {
      default_language?: string;
      accounting_basis?: string;
      accounting_framework?: string;
      timezone?: string;
      fiscal_year_start_month?: number;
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

  const effectiveName = name ?? org.name;
  const effectiveLegalName = legalName ?? org.legal_name;
  const effectiveTaxId = taxId ?? org.tax_id ?? "";
  const effectiveCountry = countryCode ?? org.country_code;

  const effectiveBasis = basis ?? org.settings.accounting_basis;
  const effectiveFramework = framework ?? org.settings.accounting_framework;
  const effectiveTimezone = timezone ?? org.settings.timezone;
  const effectiveLanguage = defaultLanguage ?? org.settings.default_language;
  const effectiveFiscalMonth = fiscalMonth ?? org.settings.fiscal_year_start_month;
  const effectiveApproval = requireApproval ?? org.settings.require_journal_approval;

  const canEdit = hasPermission("organization:update") && org.status === "active";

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

        <div className="flex items-center gap-2">
          {org.status === "active" && activeOrgCtx && activeOrgCtx.activeOrgId !== org.id && (
            <button
              type="button"
              onClick={() => {
                activeOrgCtx.setActiveOrgId(org.id);
                navigate("/");
              }}
              className="inline-flex items-center gap-1.5 px-3 py-2 rounded-lg bg-brand-600 hover:bg-brand-700 text-white text-sm font-medium"
            >
              Work on This Company
              <ArrowRight className="w-4 h-4" />
            </button>
          )}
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
        <h2 className="text-lg font-semibold text-slate-900">Entity Profile</h2>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          <div>
            <label className="block text-xs font-medium text-slate-700 mb-1">Display Name</label>
            <input
              type="text"
              value={effectiveName}
              onChange={(e) => setName(e.target.value)}
              disabled={!canEdit}
              className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm"
            />
          </div>

          <div>
            <label className="block text-xs font-medium text-slate-700 mb-1">Legal Name</label>
            <input
              type="text"
              value={effectiveLegalName}
              onChange={(e) => setLegalName(e.target.value)}
              disabled={!canEdit}
              className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm"
            />
          </div>

          <div>
            <label className="block text-xs font-medium text-slate-700 mb-1">Tax ID / VAT / GST</label>
            <input
              type="text"
              value={effectiveTaxId}
              onChange={(e) => setTaxId(e.target.value)}
              disabled={!canEdit}
              className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm"
            />
          </div>

          <div>
            <label className="block text-xs font-medium text-slate-700 mb-1">Country Code (ISO-2)</label>
            <input
              type="text"
              maxLength={2}
              value={effectiveCountry}
              onChange={(e) => setCountryCode(e.target.value.toUpperCase())}
              disabled={!canEdit}
              className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm uppercase"
            />
          </div>
        </div>

        {canEdit && (
          <div className="flex justify-end">
            <button
              type="button"
              disabled={profileMutation.isPending}
              onClick={() =>
                profileMutation.mutate({
                  name: effectiveName,
                  legal_name: effectiveLegalName,
                  tax_id: effectiveTaxId || undefined,
                  country_code: effectiveCountry,
                })
              }
              className="px-4 py-2 rounded-lg bg-slate-900 hover:bg-slate-800 text-white text-sm font-medium"
            >
              {profileMutation.isPending ? "Saving..." : "Update Profile"}
            </button>
          </div>
        )}
      </div>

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

          <div>
            <label className="block text-xs font-medium text-slate-700 mb-1">
              Default Language
            </label>
            <select
              value={effectiveLanguage}
              onChange={(e) => setDefaultLanguage(e.target.value)}
              disabled={!hasPermission("organization:update")}
              className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm bg-white"
            >
              <option value="en">English (en)</option>
              <option value="ar">Arabic (ar)</option>
              <option value="es">Spanish (es)</option>
              <option value="fr">French (fr)</option>
              <option value="hi">Hindi (hi)</option>
            </select>
          </div>

          <div>
            <label className="block text-xs font-medium text-slate-700 mb-1">
              Fiscal Year Start Month
            </label>
            <input
              type="number"
              min={1}
              max={12}
              value={effectiveFiscalMonth}
              onChange={(e) => setFiscalMonth(Number(e.target.value))}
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
                  default_language: effectiveLanguage,
                  accounting_basis: effectiveBasis,
                  accounting_framework: effectiveFramework,
                  timezone: effectiveTimezone,
                  fiscal_year_start_month: effectiveFiscalMonth,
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
