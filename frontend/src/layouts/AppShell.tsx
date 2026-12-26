import { NavLink, Outlet, useNavigate } from "react-router-dom";
import {
  AlertTriangle,
  BarChart3,
  BookOpen,
  Bot,
  Building2,
  Calendar,
  Coins,
  FileSearch,
  FileSpreadsheet,
  Globe,
  Landmark,
  LayoutDashboard,
  LogOut,
  Plug,
  Plus,
  Receipt,
  Scale,
  ShieldCheck,
  Truck,
  Users,
} from "lucide-react";
import { useAuth } from "../hooks/useAuth";
import { useActiveOrg } from "../hooks/useActiveOrg";
import { useI18n } from "../hooks/useI18n";
import { api } from "../services/api";
import { SUPPORTED_LOCALES, type LocaleKey } from "../localization/translations";

export function AppShell() {
  const { me, logout, hasPermission } = useAuth();
  const { organizations, activeOrgId, setActiveOrgId } = useActiveOrg();
  const { locale, setLocale, t } = useI18n();
  const navigate = useNavigate();

  const handleLogout = async () => {
    await logout();
    navigate("/auth");
  };

  const navSections = [
    {
      heading: "Overview",
      items: [{ to: "/", label: t.nav.dashboard, icon: LayoutDashboard, show: true }],
    },
    {
      heading: "Receivables & Payables",
      items: [
        {
          to: "/receivables",
          label: t.nav.invoices,
          icon: Receipt,
          show: hasPermission("invoice:read"),
        },
        {
          to: "/payables",
          label: t.nav.bills,
          icon: Truck,
          show: hasPermission("bill:read"),
        },
        {
          to: "/banking",
          label: t.nav.banking,
          icon: Landmark,
          show: hasPermission("banking:read"),
        },
      ].filter((item) => item.show),
    },
    {
      heading: "General Accounting",
      items: [
        {
          to: "/accounting/accounts",
          label: t.nav.accounts,
          icon: BookOpen,
          show: hasPermission("account:read"),
        },
        {
          to: "/accounting/journals",
          label: t.nav.journals,
          icon: FileSpreadsheet,
          show: hasPermission("journal:read"),
        },
        {
          to: "/accounting/ledger",
          label: t.nav.ledger,
          icon: Scale,
          show: hasPermission("ledger:read"),
        },
        {
          to: "/reports",
          label: t.nav.reports,
          icon: BarChart3,
          show: hasPermission("report:read") || hasPermission("ledger:read"),
        },
        {
          to: "/accounting/periods",
          label: t.nav.periods,
          icon: Calendar,
          show: hasPermission("period:read"),
        },
        {
          to: "/accounting/currencies",
          label: t.nav.currencies,
          icon: Coins,
          show: hasPermission("currency:read"),
        },
      ].filter((item) => item.show),
    },
    {
      heading: "Workspace & AI",
      items: [
        {
          to: "/organizations",
          label: t.nav.organizations,
          icon: Building2,
          show: hasPermission("organization:list"),
        },
        {
          to: "/team",
          label: t.nav.team,
          icon: Users,
          show: hasPermission("tenant:read"),
        },
        {
          to: "/mcp",
          label: t.nav.mcp,
          icon: Bot,
          show: hasPermission("mcp_token:read"),
        },
        {
          to: "/integrations",
          label: t.nav.integrations,
          icon: Plug,
          show: hasPermission("integration:read"),
        },
        {
          to: "/audit",
          label: t.nav.audit,
          icon: FileSearch,
          show: hasPermission("audit:read"),
        },
        {
          to: "/errors",
          label: t.nav.errors,
          icon: AlertTriangle,
          show: hasPermission("error_log:read"),
        },
      ].filter((item) => item.show),
    },
  ].filter((sec) => sec.items.length > 0);

  return (
    <div className="min-h-screen flex bg-slate-50">
      <aside className="w-64 bg-slate-900 text-slate-100 flex flex-col shrink-0">
        <div className="px-6 py-5 border-b border-slate-800">
          <div className="flex items-center gap-2.5">
            <div className="w-8 h-8 rounded-lg bg-brand-500 flex items-center justify-center font-bold text-white">
              L
            </div>
            <div>
              <div className="font-semibold text-base tracking-tight">{t.appName}</div>
              <div className="text-[11px] text-slate-400">AI-First Accounting Core</div>
            </div>
          </div>
        </div>

        <nav className="flex-1 px-3 py-4 space-y-4 overflow-y-auto">
          {navSections.map((section) => (
            <div key={section.heading} className="space-y-1">
              <div className="px-3 text-[10px] font-semibold uppercase tracking-wider text-slate-400">
                {section.heading}
              </div>
              {section.items.map((item) => {
                const Icon = item.icon;
                return (
                  <NavLink
                    key={item.to}
                    to={item.to}
                    end={item.to === "/"}
                    className={({ isActive }) =>
                      `flex items-center gap-3 px-3 py-2 rounded-lg text-sm font-medium transition-colors ${
                        isActive
                          ? "bg-brand-600 text-white"
                          : "text-slate-300 hover:bg-slate-800 hover:text-white"
                      }`
                    }
                  >
                    <Icon className="w-4 h-4 shrink-0" />
                    <span>{item.label}</span>
                  </NavLink>
                );
              })}
            </div>
          ))}
        </nav>

        <div className="p-4 border-t border-slate-800 text-xs text-slate-400 space-y-3">
          <div className="flex items-center justify-between gap-2">
            <span className="flex items-center gap-1.5">
              <Globe className="w-3.5 h-3.5" />
              Language
            </span>
            <select
              aria-label="Language"
              value={locale}
              onChange={(e) => {
                const next = e.target.value as LocaleKey;
                setLocale(next);
                api.updateUserPreferences({ preferred_language: next }).catch(() => undefined);
              }}
              className="px-2 py-1 rounded bg-slate-800 text-slate-200 text-xs border border-slate-700"
            >
              {SUPPORTED_LOCALES.map((loc) => (
                <option key={loc.code} value={loc.code}>
                  {loc.label}
                </option>
              ))}
            </select>
          </div>

          <button
            type="button"
            onClick={handleLogout}
            className="w-full flex items-center gap-2 px-3 py-2 rounded-lg text-slate-300 hover:bg-slate-800 hover:text-white transition-colors"
          >
            <LogOut className="w-4 h-4" />
            <span>{t.nav.logout}</span>
          </button>
        </div>
      </aside>

      <div className="flex-1 flex flex-col min-w-0">
        <header className="h-16 bg-white border-b border-slate-200 px-8 flex items-center justify-between gap-4">
          <div className="flex items-center gap-3">
            <span className="px-2.5 py-1 rounded-md bg-slate-100 text-slate-800 text-xs font-medium">
              {me?.tenant.name}
            </span>

            {organizations.length > 0 ? (
              <select
                aria-label="Active Organization"
                value={activeOrgId ?? ""}
                onChange={(e) => setActiveOrgId(e.target.value)}
                className="px-3 py-1.5 border border-slate-300 rounded-lg text-sm font-medium text-slate-900 bg-white"
              >
                {organizations.map((org) => (
                  <option key={org.id} value={org.id}>
                    {org.code} — {org.name} ({org.functional_currency})
                  </option>
                ))}
              </select>
            ) : (
              <span className="text-xs text-slate-500">No active company selected</span>
            )}

            {hasPermission("organization:create") && (
              <NavLink
                to="/organizations?create=1"
                className="inline-flex items-center gap-1 px-2.5 py-1.5 rounded-lg border border-brand-200 bg-brand-50 hover:bg-brand-100 text-brand-700 text-xs font-medium transition-colors"
              >
                <Plus className="w-3.5 h-3.5" />
                Add Company
              </NavLink>
            )}

            <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-xs bg-emerald-50 text-emerald-700 border border-emerald-200">
              <ShieldCheck className="w-3 h-3" />
              MCP-Native
            </span>
          </div>

          <div className="flex items-center gap-3">
            <div className="text-right">
              <div className="text-sm font-medium text-slate-900">{me?.user.full_name}</div>
              <div className="text-xs text-slate-500">{me?.user.email}</div>
            </div>
          </div>
        </header>

        <main className="flex-1 p-8 max-w-7xl w-full mx-auto">
          <Outlet key={activeOrgId ?? "no-org"} />
        </main>
      </div>
    </div>
  );
}
