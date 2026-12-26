import { useState, useEffect } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useForm } from "react-hook-form";
import { zodResolver } from "@hookform/resolvers/zod";
import { z } from "zod";
import { Link, useNavigate, useSearchParams } from "react-router-dom";
import { ArrowRight, Building2, CheckCircle2, Plus, Search } from "lucide-react";
import { api, ApiError } from "../services/api";
import { useAuth } from "../hooks/useAuth";
import { useOptionalActiveOrg } from "../hooks/useActiveOrg";
import { useI18n } from "../hooks/useI18n";

const createOrgSchema = z.object({
  name: z.string().min(2),
  code: z.string().min(2).max(64),
  legal_name: z.string().min(2),
  tax_id: z.string().optional(),
  country_code: z.string().length(2),
  functional_currency: z.string().length(3),
  accounting_basis: z.enum(["accrual", "cash"]),
  accounting_framework: z.enum(["ifrs", "ifrs_sme", "us_gaap", "local"]),
  fiscal_year_start_month: z.coerce.number().min(1).max(12),
  coa_template: z.enum(["", "ifrs_standard", "us_gaap_standard"]),
  generate_fiscal_year: z.string().optional(),
});

type CreateOrgForm = z.infer<typeof createOrgSchema>;

export function OrganizationsPage() {
  const { t } = useI18n();
  const { hasPermission } = useAuth();
  const activeOrgCtx = useOptionalActiveOrg();
  const navigate = useNavigate();
  const [searchParams, setSearchParams] = useSearchParams();
  const queryClient = useQueryClient();

  const [statusFilter, setStatusFilter] = useState<string>("");
  const [search, setSearch] = useState<string>("");
  const [showCreate, setShowCreate] = useState(() => searchParams.get("create") === "1");
  const [formError, setFormError] = useState<string | null>(null);
  const [createdBanner, setCreatedBanner] = useState<{ id: string; name: string; code: string } | null>(
    null
  );

  useEffect(() => {
    if (searchParams.get("create") === "1") {
      setShowCreate(true);
    }
  }, [searchParams]);

  const { data: orgs, isLoading } = useQuery({
    queryKey: ["organizations", { status: statusFilter, search }],
    queryFn: () =>
      api.listOrganizations({
        status: statusFilter || undefined,
        search: search || undefined,
      }),
  });

  const { data: currencies } = useQuery({
    queryKey: ["currencies"],
    queryFn: api.listCurrencies,
  });

  const form = useForm<CreateOrgForm>({
    resolver: zodResolver(createOrgSchema),
    defaultValues: {
      country_code: "US",
      functional_currency: "USD",
      accounting_basis: "accrual",
      accounting_framework: "ifrs",
      fiscal_year_start_month: 1,
      coa_template: "ifrs_standard",
      generate_fiscal_year: "2026",
    },
  });

  const createMutation = useMutation({
    mutationFn: (vals: CreateOrgForm) => {
      const fiscalYearNum = vals.generate_fiscal_year?.trim()
        ? Number(vals.generate_fiscal_year.trim())
        : undefined;
      return api.createOrganization({
        name: vals.name,
        code: vals.code,
        legal_name: vals.legal_name,
        tax_id: vals.tax_id || undefined,
        country_code: vals.country_code,
        functional_currency: vals.functional_currency,
        accounting_basis: vals.accounting_basis,
        accounting_framework: vals.accounting_framework,
        fiscal_year_start_month: vals.fiscal_year_start_month,
        coa_template: vals.coa_template || undefined,
        generate_fiscal_year:
          fiscalYearNum && !Number.isNaN(fiscalYearNum) ? fiscalYearNum : undefined,
      });
    },
    onSuccess: (created) => {
      activeOrgCtx?.activateNewOrganization(created);
      queryClient.invalidateQueries({ queryKey: ["organizations"] });
      queryClient.invalidateQueries({ queryKey: ["accounts"] });
      queryClient.invalidateQueries({ queryKey: ["periods"] });
      queryClient.invalidateQueries({ queryKey: ["journals"] });
      queryClient.invalidateQueries({ queryKey: ["accounting-summary"] });
      setFormError(null);
      setShowCreate(false);
      if (searchParams.get("create")) {
        setSearchParams({});
      }
      setCreatedBanner({ id: created.id, name: created.name, code: created.code });
      form.reset({
        country_code: "US",
        functional_currency: "USD",
        accounting_basis: "accrual",
        accounting_framework: "ifrs",
        fiscal_year_start_month: 1,
        coa_template: "ifrs_standard",
        generate_fiscal_year: "2026",
      });
    },
    onError: (err) => {
      setFormError(err instanceof ApiError ? err.message : "Failed to create organization");
    },
  });

  const handleWorkOnCompany = (orgId: string) => {
    activeOrgCtx?.setActiveOrgId(orgId);
    navigate("/");
  };

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-2xl font-bold text-slate-900">{t.organizations.title}</h1>
          <p className="text-sm text-slate-500 mt-1">{t.organizations.subtitle}</p>
        </div>

        {hasPermission("organization:create") && (
          <button
            type="button"
            onClick={() => {
              setFormError(null);
              setShowCreate((v) => !v);
            }}
            className="inline-flex items-center gap-2 px-4 py-2.5 rounded-lg bg-brand-600 hover:bg-brand-700 text-white text-sm font-medium"
          >
            <Plus className="w-4 h-4" />
            {t.organizations.createBtn}
          </button>
        )}
      </div>

      {createdBanner && (
        <div className="p-4 rounded-xl bg-emerald-50 border border-emerald-200 flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2 text-sm text-emerald-900">
            <CheckCircle2 className="w-4 h-4 text-emerald-600 shrink-0" />
            <span>
              Company <strong>{createdBanner.name}</strong> ({createdBanner.code}) created and set as
              your active working company.
            </span>
          </div>
          <div className="flex flex-wrap gap-2">
            <Link
              to="/"
              className="px-3 py-1.5 rounded-lg bg-emerald-700 hover:bg-emerald-800 text-white text-xs font-medium"
            >
              Open Dashboard
            </Link>
            <Link
              to="/accounting/accounts"
              className="px-3 py-1.5 rounded-lg bg-white border border-emerald-300 text-emerald-800 text-xs font-medium"
            >
              Chart of Accounts
            </Link>
            <Link
              to="/accounting/journals"
              className="px-3 py-1.5 rounded-lg bg-white border border-emerald-300 text-emerald-800 text-xs font-medium"
            >
              Record Journal
            </Link>
          </div>
        </div>
      )}

      {showCreate && (
        <div className="bg-white rounded-xl border border-slate-200 p-6">
          <h2 className="text-lg font-semibold text-slate-900 mb-4">Create New Organization</h2>
          {formError && (
            <div className="mb-4 p-3 rounded-lg bg-red-50 border border-red-200 text-sm text-red-700">
              {formError}
            </div>
          )}
          <form
            onSubmit={form.handleSubmit((vals) => createMutation.mutate(vals))}
            className="grid grid-cols-1 md:grid-cols-3 gap-4"
          >
            <div>
              <label className="block text-xs font-medium text-slate-700 mb-1">Display Name</label>
              <input
                {...form.register("name")}
                placeholder="Acme US"
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700 mb-1">Code</label>
              <input
                {...form.register("code")}
                placeholder="ACME-US"
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm uppercase"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700 mb-1">Legal Name</label>
              <input
                {...form.register("legal_name")}
                placeholder="Acme United States Inc."
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700 mb-1">
                Country Code (ISO-2)
              </label>
              <input
                {...form.register("country_code")}
                maxLength={2}
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm uppercase"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700 mb-1">
                Functional Currency
              </label>
              <select
                {...form.register("functional_currency")}
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm bg-white"
              >
                {currencies?.map((c) => (
                  <option key={c.code} value={c.code}>
                    {c.code} — {c.name} ({c.symbol})
                  </option>
                ))}
              </select>
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700 mb-1">Tax ID</label>
              <input
                {...form.register("tax_id")}
                placeholder="Optional"
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700 mb-1">
                Accounting Basis
              </label>
              <select
                {...form.register("accounting_basis")}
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
                {...form.register("accounting_framework")}
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm bg-white"
              >
                <option value="ifrs">IFRS</option>
                <option value="ifrs_sme">IFRS for SMEs</option>
                <option value="us_gaap">US GAAP</option>
                <option value="local">Local GAAP</option>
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
                {...form.register("fiscal_year_start_month")}
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm"
              />
            </div>

            <div>
              <label className="block text-xs font-medium text-slate-700 mb-1">
                Starter Chart of Accounts
              </label>
              <select
                {...form.register("coa_template")}
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm bg-white"
              >
                <option value="ifrs_standard">IFRS Standard Accounts</option>
                <option value="us_gaap_standard">US GAAP Standard Accounts</option>
                <option value="">Empty (Configure Later)</option>
              </select>
            </div>

            <div>
              <label className="block text-xs font-medium text-slate-700 mb-1">
                Generate 12 Monthly Periods (Year)
              </label>
              <input
                type="number"
                min={2000}
                max={2100}
                placeholder="2026 (optional)"
                {...form.register("generate_fiscal_year")}
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm"
              />
            </div>

            <div className="md:col-span-3 flex justify-end gap-3 pt-2">
              <button
                type="button"
                onClick={() => setShowCreate(false)}
                className="px-4 py-2 rounded-lg border border-slate-300 text-sm text-slate-700"
              >
                Cancel
              </button>
              <button
                type="submit"
                disabled={createMutation.isPending}
                className="px-4 py-2 rounded-lg bg-brand-600 hover:bg-brand-700 text-white text-sm font-medium"
              >
                {createMutation.isPending ? "Creating..." : "Create Organization"}
              </button>
            </div>
          </form>
        </div>
      )}

      <div className="flex flex-wrap gap-3">
        <div className="relative flex-1 min-w-[240px]">
          <Search className="w-4 h-4 text-slate-400 absolute left-3 top-3" />
          <input
            type="text"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder={t.organizations.searchPlaceholder}
            className="w-full pl-9 pr-3 py-2 bg-white border border-slate-300 rounded-lg text-sm"
          />
        </div>
        <select
          value={statusFilter}
          onChange={(e) => setStatusFilter(e.target.value)}
          className="px-3 py-2 bg-white border border-slate-300 rounded-lg text-sm"
        >
          <option value="">{t.organizations.allStatuses}</option>
          <option value="active">{t.organizations.active}</option>
          <option value="archived">{t.organizations.archived}</option>
        </select>
      </div>

      <div className="bg-white rounded-xl border border-slate-200 overflow-hidden">
        <table className="w-full text-sm text-left">
          <thead className="bg-slate-50 border-b border-slate-200 text-slate-600">
            <tr>
              <th className="px-6 py-3 font-medium">Organization</th>
              <th className="px-6 py-3 font-medium">Code</th>
              <th className="px-6 py-3 font-medium">Country</th>
              <th className="px-6 py-3 font-medium">Currency</th>
              <th className="px-6 py-3 font-medium">Status</th>
              <th className="px-6 py-3 font-medium text-right">Actions</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-100">
            {orgs?.items.map((org) => {
              const isActiveOrg = activeOrgCtx?.activeOrgId === org.id;
              return (
                <tr key={org.id} className="hover:bg-slate-50">
                  <td className="px-6 py-4">
                    <div className="flex items-center gap-3">
                      <Building2 className="w-4 h-4 text-slate-400" />
                      <div>
                        <div className="flex items-center gap-2">
                          <span className="font-medium text-slate-900">{org.name}</span>
                          {isActiveOrg && (
                            <span className="px-2 py-0.5 rounded-full text-[11px] font-semibold bg-brand-50 text-brand-700 border border-brand-200">
                              Active
                            </span>
                          )}
                        </div>
                        <div className="text-xs text-slate-500">{org.legal_name}</div>
                      </div>
                    </div>
                  </td>
                  <td className="px-6 py-4 font-mono text-xs text-slate-700">{org.code}</td>
                  <td className="px-6 py-4">{org.country_code}</td>
                  <td className="px-6 py-4 font-medium">{org.functional_currency}</td>
                  <td className="px-6 py-4">
                    <span
                      className={`px-2 py-0.5 rounded-full text-xs font-medium ${
                        org.status === "active"
                          ? "bg-emerald-50 text-emerald-700"
                          : "bg-slate-100 text-slate-600"
                      }`}
                    >
                      {org.status}
                    </span>
                  </td>
                  <td className="px-6 py-4 text-right space-x-3">
                    {org.status === "active" && !isActiveOrg && activeOrgCtx && (
                      <button
                        type="button"
                        onClick={() => handleWorkOnCompany(org.id)}
                        className="inline-flex items-center gap-1 px-2.5 py-1 rounded-md bg-brand-50 hover:bg-brand-100 text-brand-700 text-xs font-medium"
                      >
                        Work on Company
                        <ArrowRight className="w-3 h-3" />
                      </button>
                    )}
                    <Link
                      to={`/organizations/${org.id}`}
                      className="text-brand-600 hover:underline font-medium"
                    >
                      Manage
                    </Link>
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
        {!isLoading && orgs?.items.length === 0 && (
          <div className="p-10 text-center text-sm text-slate-500">
            No organizations found. Create your first legal entity to begin.
          </div>
        )}
      </div>
    </div>
  );
}
