import { useEffect, useState } from "react";
import { NavLink, Outlet, useNavigate } from "react-router-dom";
import {
  AlertTriangle,
  BarChart3,
  BookOpen,
  Bot,
  Boxes,
  Briefcase,
  Building,
  Building2,
  Calendar,
  ClipboardList,
  Coins,
  Command,
  FilePlus2,
  FileScan,
  FileSearch,
  FileSpreadsheet,
  Globe,
  Landmark,
  LayoutDashboard,
  Lock,
  LogOut,
  Menu,
  Moon,
  Percent,
  Plug,
  Plus,
  Receipt,
  Scale,
  Search,
  Sparkles,
  Sun,
  Truck,
  Users,
  X,
} from "lucide-react";
import { useAuth } from "../hooks/useAuth";
import { useActiveOrg } from "../hooks/useActiveOrg";
import { useI18n } from "../hooks/useI18n";
import { useTheme } from "../hooks/useTheme";
import { api } from "../services/api";
import { SUPPORTED_LOCALES, type LocaleKey } from "../localization/translations";
import { Badge, buttonClasses } from "../components/ui";
import { AiChatPanel } from "../components/AiChatPanel";

export function AppShell() {
  const { me, logout, hasPermission, switchTenant } = useAuth();
  const { organizations, activeOrgId, setActiveOrgId } = useActiveOrg();
  const { locale, setLocale, t } = useI18n();
  const { theme, toggleTheme } = useTheme();
  const navigate = useNavigate();

  const [mobileMenuOpen, setMobileMenuOpen] = useState(false);
  const [commandOpen, setCommandOpen] = useState(false);
  const [commandQuery, setCommandQuery] = useState("");
  const [aiDrawerOpen, setAiDrawerOpen] = useState(false);

  useEffect(() => {
    const handler = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setCommandOpen((prev) => !prev);
      } else if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "j") {
        e.preventDefault();
        setAiDrawerOpen((prev) => !prev);
      } else if (e.key === "Escape") {
        setCommandOpen(false);
        setMobileMenuOpen(false);
        setAiDrawerOpen(false);
      }
    };
    window.addEventListener("keydown", handler);
    return () => window.removeEventListener("keydown", handler);
  }, []);

  const handleLogout = async () => {
    await logout();
    navigate("/auth");
  };

  const navSections = [
    {
      heading: "Overview",
      items: [
        { to: "/", label: t.nav.dashboard, icon: LayoutDashboard, show: true },
        {
          to: "/assistant",
          label: t.nav.assistant,
          icon: Sparkles,
          show: hasPermission("ai:chat"),
        },
        {
          to: "/vouchers",
          label: t.nav.vouchers,
          icon: FilePlus2,
          show:
            hasPermission("invoice:read") ||
            hasPermission("bill:read") ||
            hasPermission("journal:read") ||
            hasPermission("payment:read"),
        },
        {
          to: "/operations",
          label: t.nav.operations,
          icon: ClipboardList,
          show:
            hasPermission("expense:read") ||
            hasPermission("project:read") ||
            hasPermission("sales_order:read"),
        },
        {
          to: "/compliance",
          label: t.nav.compliance,
          icon: Lock,
          show:
            hasPermission("tag:read") ||
            hasPermission("workflow:read") ||
            hasPermission("period:read"),
        },
      ].filter((item) => item.show),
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
          to: "/documents",
          label: t.nav.documents,
          icon: FileScan,
          show: hasPermission("document:read"),
        },
        {
          to: "/banking",
          label: t.nav.banking,
          icon: Landmark,
          show: hasPermission("banking:read"),
        },
        {
          to: "/inventory",
          label: t.nav.inventory,
          icon: Boxes,
          show: hasPermission("inventory:read"),
        },
        {
          to: "/assets",
          label: t.nav.assets,
          icon: Building,
          show: hasPermission("asset:read"),
        },
        {
          to: "/payroll",
          label: t.nav.payroll,
          icon: Briefcase,
          show: hasPermission("payroll:read"),
        },
        {
          to: "/taxation",
          label: t.nav.taxation,
          icon: Percent,
          show: hasPermission("tax:read"),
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

  const commandItems = navSections.flatMap((sec) =>
    sec.items.map((item) => ({ ...item, section: sec.heading }))
  );
  const trimmedCommandQuery = commandQuery.trim().toLowerCase();
  const filteredCommands = commandItems.filter((c) =>
    `${c.label} ${c.section} ${c.to}`.toLowerCase().includes(trimmedCommandQuery)
  );
  const matchingCompanies = organizations
    .filter((org) =>
      trimmedCommandQuery
        ? `${org.code} ${org.name} ${org.legal_name} ${org.functional_currency} ${org.country_code}`
            .toLowerCase()
            .includes(trimmedCommandQuery)
        : true
    )
    .slice(0, 8);

  const sidebarContent = (
    <div className="flex flex-col h-full">
      <div className="px-5 h-16 border-b border-[var(--sidebar-border)] flex items-center justify-between">
        <div className="flex items-center gap-2.5">
          <div className="w-8 h-8 rounded-xl bg-gradient-to-br from-brand-500 to-brand-700 shadow-sm flex items-center justify-center font-bold text-white text-sm">
            L
          </div>
          <div>
            <div className="font-semibold text-sm tracking-tight text-white">{t.appName}</div>
            <div className="text-[11px] text-slate-400">AI-First Accounting Core</div>
          </div>
        </div>
        <button
          type="button"
          onClick={() => setMobileMenuOpen(false)}
          className="lg:hidden p-1.5 rounded-lg text-slate-400 hover:text-white hover:bg-white/10"
          aria-label="Close navigation"
        >
          <X className="w-4 h-4" />
        </button>
      </div>

      <nav className="flex-1 px-3 py-4 pb-8 space-y-5 overflow-y-auto">
        {navSections.map((section) => (
          <div key={section.heading} className="space-y-1">
            <div className="px-3 text-[10px] font-semibold uppercase tracking-wider text-slate-500">
              {section.heading}
            </div>
            {section.items.map((item) => {
              const Icon = item.icon;
              return (
                <NavLink
                  key={item.to}
                  to={item.to}
                  end={item.to === "/"}
                  onClick={() => setMobileMenuOpen(false)}
                  className={({ isActive }) =>
                    `relative flex items-center gap-2.5 px-3 py-2 rounded-lg text-[13px] font-medium transition-all duration-150 ${
                      isActive
                        ? "bg-brand-600/95 text-white shadow-sm"
                        : "text-slate-300/90 hover:bg-white/[0.06] hover:text-white"
                    }`
                  }
                >
                  <Icon className="w-4 h-4 shrink-0 opacity-90" />
                  <span className="truncate">{item.label}</span>
                </NavLink>
              );
            })}
          </div>
        ))}
      </nav>

      <div className="p-4 border-t border-[var(--sidebar-border)] text-xs text-slate-400 space-y-2.5">
        <div className="flex items-center justify-between gap-2">
          <span className="flex items-center gap-1.5 text-slate-400">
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
            className="px-2 py-1 rounded-md bg-white/[0.06] text-slate-200 text-xs border border-white/10 focus:outline-none focus:border-brand-400"
          >
            {SUPPORTED_LOCALES.map((loc) => (
              <option key={loc.code} value={loc.code} className="bg-slate-900 text-slate-100">
                {loc.label}
              </option>
            ))}
          </select>
        </div>

        <button
          type="button"
          onClick={handleLogout}
          className="w-full flex items-center gap-2 px-3 py-2 rounded-lg text-slate-300 hover:bg-white/[0.06] hover:text-white transition-colors"
        >
          <LogOut className="w-4 h-4" />
          <span>{t.nav.logout}</span>
        </button>
      </div>
    </div>
  );

  return (
    <div className="min-h-screen flex bg-[var(--bg-canvas)] text-[var(--text-primary)]">
      {/* Desktop Sidebar */}
      <aside className="hidden lg:flex w-64 bg-[var(--sidebar-bg)] border-r border-[var(--sidebar-border)] flex-col shrink-0 sticky top-0 h-screen">
        {sidebarContent}
      </aside>

      {/* Mobile / Tablet Drawer */}
      {mobileMenuOpen && (
        <div
          className="fixed inset-0 z-50 lg:hidden flex bg-slate-950/60 backdrop-blur-xs"
          onClick={() => setMobileMenuOpen(false)}
        >
          <aside
            className="w-68 max-w-[80vw] bg-[var(--sidebar-bg)] h-full shadow-2xl"
            onClick={(e) => e.stopPropagation()}
          >
            {sidebarContent}
          </aside>
        </div>
      )}

      <div className="flex-1 flex flex-col min-w-0">
        <header className="h-16 sticky top-0 z-30 bg-white/95 dark:bg-[#0d111b]/95 backdrop-blur-md border-b border-[var(--border-subtle)] px-4 sm:px-6 lg:px-8 flex items-center justify-between gap-2 sm:gap-3">
          <div className="flex items-center gap-2 sm:gap-2.5 flex-1 min-w-0">
            <button
              type="button"
              onClick={() => setMobileMenuOpen(true)}
              aria-label="Open navigation"
              className="lg:hidden p-2 rounded-lg border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] shrink-0"
            >
              <Menu className="w-4 h-4" />
            </button>

            {(me?.available_tenants?.length ?? 0) > 1 ? (
              <select
                aria-label="Active Workspace"
                value={me?.tenant.id ?? ""}
                onChange={(e) => {
                  const nextId = e.target.value;
                  if (nextId && nextId !== me?.tenant.id) {
                    void switchTenant(nextId);
                  }
                }}
                className="hidden sm:inline-block shrink-0 px-2.5 py-1.5 rounded-lg border border-[var(--border-subtle)] bg-slate-100/80 dark:bg-white/[0.06] text-[var(--text-secondary)] text-xs font-medium max-w-[200px] truncate focus:outline-none focus:border-brand-500"
              >
                {me?.available_tenants.map((ws) => (
                  <option key={ws.id} value={ws.id}>
                    {ws.slug === "demo-sandbox" ? `${ws.name} (Shared Demo)` : ws.name}
                  </option>
                ))}
              </select>
            ) : (
              <span className="hidden sm:inline-flex shrink-0 px-2.5 py-1 rounded-md bg-slate-100 dark:bg-white/[0.06] text-[var(--text-secondary)] text-xs font-medium whitespace-nowrap">
                {me?.tenant.name}
              </span>
            )}

            {organizations.length > 0 ? (
              <select
                aria-label="Active Organization"
                value={activeOrgId ?? ""}
                onChange={(e) => setActiveOrgId(e.target.value)}
                className="min-w-0 flex-1 sm:flex-initial px-2.5 sm:px-3 py-1.5 border border-[var(--border-subtle)] rounded-lg text-xs sm:text-sm font-medium text-[var(--text-primary)] bg-[var(--bg-surface)] max-w-[200px] sm:max-w-[340px] lg:max-w-[400px] truncate focus:outline-none focus:border-brand-500"
              >
                {organizations.map((org) => (
                  <option key={org.id} value={org.id}>
                    {org.code} — {org.name} ({org.functional_currency})
                  </option>
                ))}
              </select>
            ) : (
              <span className="text-xs text-[var(--text-muted)] truncate">No active company selected</span>
            )}

            {hasPermission("organization:create") && (
              <NavLink
                to="/organizations?create=1"
                className={`hidden sm:inline-flex shrink-0 whitespace-nowrap ${buttonClasses("outline", "sm", "border-brand-200 dark:border-brand-500/30 bg-brand-50/70 dark:bg-brand-500/15 text-brand-700 dark:text-brand-300 hover:bg-brand-100/80 dark:hover:bg-brand-500/25")}`}
              >
                <Plus className="w-3.5 h-3.5" />
                Add Company
              </NavLink>
            )}

            {(() => {
              const demoTenant = me?.available_tenants?.find((ws) => ws.slug === "demo-sandbox");
              if (!demoTenant) return null;
              if (me?.tenant.slug === "demo-sandbox") {
                return (
                  <Badge variant="brand" dot className="hidden xl:inline-flex shrink-0 whitespace-nowrap">
                    Demo Explorer
                  </Badge>
                );
              }
              return (
                <button
                  type="button"
                  onClick={() => void switchTenant(demoTenant.id)}
                  className={`hidden lg:inline-flex shrink-0 whitespace-nowrap ${buttonClasses("outline", "sm", "border-amber-300 dark:border-amber-500/40 bg-amber-50/70 dark:bg-amber-500/10 text-amber-800 dark:text-amber-200 hover:bg-amber-100/80")}`}
                >
                  Explore Demo
                </button>
              );
            })()}
          </div>

          <div className="flex items-center gap-2 sm:gap-3 shrink-0">
            {hasPermission("ai:chat") && (
              <button
                type="button"
                onClick={() => setAiDrawerOpen((prev) => !prev)}
                aria-label="Open AI Financial Chat"
                title="Ask LedgerAI Assistant (Cmd/Ctrl + J)"
                className="inline-flex items-center gap-1.5 px-2.5 sm:px-3 py-1.5 rounded-lg border border-brand-300/70 dark:border-brand-500/40 bg-gradient-to-r from-brand-500/10 via-indigo-500/10 to-violet-500/10 text-xs font-semibold text-brand-700 dark:text-brand-300 hover:from-brand-500/20 hover:to-violet-500/20 transition-all shrink-0"
              >
                <Sparkles className="w-3.5 h-3.5 text-brand-500" />
                <span className="hidden sm:inline">Ask AI</span>
              </button>
            )}
            <button
              type="button"
              onClick={() => setCommandOpen(true)}
              aria-label="Quick jump"
              className="md:hidden p-2 rounded-lg border border-[var(--border-subtle)] bg-slate-50/70 dark:bg-white/[0.04] text-[var(--text-muted)] hover:text-[var(--text-primary)] transition-colors"
            >
              <Search className="w-4 h-4" />
            </button>
            <button
              type="button"
              onClick={() => setCommandOpen(true)}
              className="hidden md:inline-flex items-center gap-2 px-3 py-1.5 rounded-lg border border-[var(--border-subtle)] bg-slate-50/70 dark:bg-white/[0.04] text-xs text-[var(--text-muted)] hover:text-[var(--text-primary)] transition-colors"
            >
              <Search className="w-3.5 h-3.5" />
              <span>Quick jump...</span>
              <kbd className="inline-flex items-center gap-0.5 px-1.5 py-0.5 text-[10px] font-mono rounded bg-[var(--bg-surface)] border border-[var(--border-subtle)]">
                <Command className="w-2.5 h-2.5" />K
              </kbd>
            </button>

            <button
              type="button"
              onClick={toggleTheme}
              aria-label="Toggle theme"
              title={theme === "dark" ? "Switch to Light Theme" : "Switch to Dark Theme"}
              className="p-2 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-slate-50 dark:hover:bg-white/[0.06] transition-colors"
            >
              {theme === "dark" ? <Sun className="w-4 h-4" /> : <Moon className="w-4 h-4" />}
            </button>

            <div className="hidden sm:flex items-center gap-2.5 pl-2 border-l border-[var(--border-subtle)]">
              <div className="text-right">
                <div className="text-xs font-semibold text-[var(--text-primary)]">
                  {me?.user.full_name}
                </div>
                <div className="text-[11px] text-[var(--text-muted)]">{me?.user.email}</div>
              </div>
              <div className="w-8 h-8 rounded-full bg-brand-600/15 text-brand-600 dark:text-brand-300 font-semibold text-xs flex items-center justify-center border border-brand-500/20">
                {(me?.user.full_name ?? "U").slice(0, 1).toUpperCase()}
              </div>
            </div>
          </div>
        </header>

        <main className="flex-1 p-4 sm:p-6 lg:p-8 max-w-[1440px] w-full mx-auto bg-workspace-glow">
          <Outlet key={activeOrgId ?? "no-org"} />
        </main>
      </div>

      {/* Quick Command Palette */}
      {aiDrawerOpen && hasPermission("ai:chat") && (
        <div
          className="fixed inset-0 z-50 bg-slate-950/40 backdrop-blur-[1px] flex justify-end"
          onClick={() => setAiDrawerOpen(false)}
          role="dialog"
          aria-label="AI Financial Chat Drawer"
        >
          <div
            className="w-full max-w-[520px] h-full bg-[var(--bg-surface)] border-l border-[var(--border-subtle)] shadow-modal animate-fade-in"
            onClick={(e) => e.stopPropagation()}
          >
            <AiChatPanel mode="drawer" onClose={() => setAiDrawerOpen(false)} />
          </div>
        </div>
      )}

      {commandOpen && (
        <div
          className="fixed inset-0 z-50 bg-slate-950/55 backdrop-blur-xs flex items-start justify-center pt-[14vh] p-4"
          onClick={() => setCommandOpen(false)}
          role="dialog"
          aria-label="Command palette"
        >
          <div
            className="w-full max-w-lg rounded-2xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] shadow-modal overflow-hidden animate-scale-in"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center gap-3 px-4 py-3 border-b border-[var(--border-subtle)]">
              <Search className="w-4 h-4 text-[var(--text-muted)]" />
              <input
                autoFocus
                type="text"
                value={commandQuery}
                onChange={(e) => setCommandQuery(e.target.value)}
                placeholder="Jump to module, report, or workspace..."
                className="flex-1 bg-transparent text-sm text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:outline-none border-0 p-0"
              />
              <button
                type="button"
                onClick={() => setCommandOpen(false)}
                className="text-[11px] font-mono px-1.5 py-0.5 rounded border border-[var(--border-subtle)] text-[var(--text-muted)]"
              >
                ESC
              </button>
            </div>
            <div className="max-h-72 overflow-y-auto p-2 space-y-0.5">
              {matchingCompanies.length > 0 && (
                <div className="pb-1.5 mb-1.5 border-b border-[var(--border-subtle)]">
                  <div className="px-3 py-1 text-[10px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
                    Switch Company ({organizations.length})
                  </div>
                  {matchingCompanies.map((org) => (
                    <button
                      key={`switch-${org.id}`}
                      type="button"
                      onClick={() => {
                        setActiveOrgId(org.id);
                        setCommandOpen(false);
                        setCommandQuery("");
                      }}
                      className="w-full flex items-center justify-between px-3 py-2 rounded-lg text-sm text-[var(--text-primary)] hover:bg-brand-50/70 dark:hover:bg-brand-500/15 transition-colors text-left"
                    >
                      <span className="flex items-center gap-2.5 min-w-0">
                        <Building2 className="w-4 h-4 text-brand-600 dark:text-brand-400 shrink-0" />
                        <span className="font-medium truncate">
                          {org.code} — {org.name}
                        </span>
                      </span>
                      <span className="text-[11px] font-mono text-[var(--text-muted)] shrink-0">
                        {org.id === activeOrgId ? "Active" : org.functional_currency}
                      </span>
                    </button>
                  ))}
                </div>
              )}
              {filteredCommands.map((item) => {
                const Icon = item.icon;
                return (
                  <button
                    key={item.to}
                    type="button"
                    onClick={() => {
                      navigate(item.to);
                      setCommandOpen(false);
                      setCommandQuery("");
                    }}
                    className="w-full flex items-center justify-between px-3 py-2.5 rounded-lg text-sm text-[var(--text-primary)] hover:bg-brand-50/70 dark:hover:bg-brand-500/15 transition-colors text-left"
                  >
                    <span className="flex items-center gap-2.5">
                      <Icon className="w-4 h-4 text-brand-600 dark:text-brand-400" />
                      <span className="font-medium">{item.label}</span>
                    </span>
                    <span className="text-[11px] text-[var(--text-muted)]">{item.section}</span>
                  </button>
                );
              })}
              {filteredCommands.length === 0 && matchingCompanies.length === 0 && (
                <div className="py-6 text-center text-xs text-[var(--text-muted)]">
                  No matching navigation items or companies.
                </div>
              )}
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
