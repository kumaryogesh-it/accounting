import { NavLink, Outlet, useNavigate } from "react-router-dom";
import {
  AlertTriangle,
  Building2,
  Bot,
  FileSearch,
  Globe,
  LayoutDashboard,
  LogOut,
  ShieldCheck,
  Users,
} from "lucide-react";
import { useAuth } from "../hooks/useAuth";
import { useI18n } from "../hooks/useI18n";

export function AppShell() {
  const { me, logout, hasPermission } = useAuth();
  const { locale, setLocale, t } = useI18n();
  const navigate = useNavigate();

  const handleLogout = async () => {
    await logout();
    navigate("/auth");
  };

  const navItems = [
    { to: "/", label: t.nav.dashboard, icon: LayoutDashboard, show: true },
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
  ].filter((item) => item.show);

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
              <div className="text-[11px] text-slate-400">Phase 1 · Foundation</div>
            </div>
          </div>
        </div>

        <nav className="flex-1 px-3 py-4 space-y-1">
          {navItems.map((item) => {
            const Icon = item.icon;
            return (
              <NavLink
                key={item.to}
                to={item.to}
                end={item.to === "/"}
                className={({ isActive }) =>
                  `flex items-center gap-3 px-3 py-2.5 rounded-lg text-sm font-medium transition-colors ${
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
        </nav>

        <div className="p-4 border-t border-slate-800 text-xs text-slate-400 space-y-3">
          <div className="flex items-center justify-between">
            <span className="flex items-center gap-1.5">
              <Globe className="w-3.5 h-3.5" />
              Language
            </span>
            <div className="flex rounded bg-slate-800 p-0.5">
              <button
                type="button"
                onClick={() => setLocale("en")}
                className={`px-2 py-0.5 rounded text-[11px] ${
                  locale === "en" ? "bg-brand-500 text-white" : "text-slate-300"
                }`}
              >
                EN
              </button>
              <button
                type="button"
                onClick={() => setLocale("ar")}
                className={`px-2 py-0.5 rounded text-[11px] ${
                  locale === "ar" ? "bg-brand-500 text-white" : "text-slate-300"
                }`}
              >
                AR
              </button>
            </div>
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
        <header className="h-16 bg-white border-b border-slate-200 px-8 flex items-center justify-between">
          <div className="flex items-center gap-3">
            <span className="text-xs font-medium uppercase tracking-wider text-slate-400">
              Tenant
            </span>
            <span className="px-2.5 py-1 rounded-md bg-slate-100 text-slate-800 text-sm font-medium">
              {me?.tenant.name}
            </span>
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
          <Outlet />
        </main>
      </div>
    </div>
  );
}
