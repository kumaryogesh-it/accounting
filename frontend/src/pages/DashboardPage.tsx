import { useQuery } from "@tanstack/react-query";
import {
  ArrowRight,
  BarChart3,
  BookOpen,
  Bot,
  Building2,
  CheckCircle2,
  FileSearch,
  Landmark,
  Plug,
  Plus,
  Receipt,
  Scale,
  TrendingUp,
  Truck,
} from "lucide-react";
import { Link } from "react-router-dom";
import { api } from "../services/api";
import { useAuth } from "../hooks/useAuth";
import { useActiveOrg } from "../hooks/useActiveOrg";
import { useI18n } from "../hooks/useI18n";
import {
  Badge,
  Button,
  Card,
  CardBody,
  CardHeader,
  CompositionBar,
  FinancialBarChart,
  PageHeader,
  StatCard,
  buttonClasses,
} from "../components/ui";

function formatAmount2(raw: string | undefined | null): string {
  if (!raw) return "0.00";
  const parsed = Number(raw);
  return Number.isFinite(parsed) ? parsed.toFixed(2) : raw;
}

export function DashboardPage() {
  const { me, hasPermission, switchTenant } = useAuth();
  const { activeOrg, activeOrgId } = useActiveOrg();
  const demoTenant = me?.available_tenants?.find((ws) => ws.slug === "demo-sandbox");
  const { t } = useI18n();

  const { data: orgs } = useQuery({
    queryKey: ["organizations", me?.tenant.id ?? null, { status: "active" }],
    queryFn: () => api.listAllOrganizations({ status: "active" }),
    enabled: Boolean(me) && hasPermission("organization:list"),
  });

  const { data: summary } = useQuery({
    queryKey: ["accounting-summary", activeOrgId],
    queryFn: () => api.getAccountingSummary(activeOrgId!),
    enabled: Boolean(activeOrgId) && hasPermission("ledger:read"),
  });

  const { data: pnl } = useQuery({
    queryKey: ["dashboard-pnl", activeOrgId],
    queryFn: () =>
      api.getProfitAndLoss(activeOrgId!, {
        from_date: "2026-01-01",
        to_date: "2026-12-31",
      }),
    enabled:
      Boolean(activeOrgId) &&
      (hasPermission("report:read") || hasPermission("ledger:read")),
  });

  const { data: cashFlow } = useQuery({
    queryKey: ["dashboard-cf", activeOrgId],
    queryFn: () =>
      api.getCashFlow(activeOrgId!, {
        from_date: "2026-01-01",
        to_date: "2026-12-31",
        method: "indirect",
      }),
    enabled:
      Boolean(activeOrgId) &&
      (hasPermission("report:read") || hasPermission("ledger:read")),
  });

  const { data: arAging } = useQuery({
    queryKey: ["dashboard-ar", activeOrgId],
    queryFn: () => api.getArAging(activeOrgId!),
    enabled: Boolean(activeOrgId) && hasPermission("invoice:read"),
  });

  const { data: apAging } = useQuery({
    queryKey: ["dashboard-ap", activeOrgId],
    queryFn: () => api.getApAging(activeOrgId!),
    enabled: Boolean(activeOrgId) && hasPermission("bill:read"),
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
  const currency = summary?.currency_code ?? activeOrg?.functional_currency ?? "USD";

  const chartData = [
    {
      label: "Revenue / Exp",
      primary: Number(summary?.total_revenue ?? pnl?.total_revenue ?? 0),
      secondary: Number(summary?.total_expenses ?? pnl?.total_operating_expenses ?? 0),
    },
    {
      label: "Net Profit",
      primary: Number(summary?.net_profit ?? pnl?.net_profit ?? 0),
      secondary: 0,
    },
    {
      label: "Cash Position",
      primary: Number(cashFlow?.closing_cash_balance ?? 0),
      secondary: Number(cashFlow?.opening_cash_balance ?? 0),
    },
    {
      label: "AR / AP Open",
      primary: Number(arAging?.summary.total ?? 0),
      secondary: Number(apAging?.summary.total ?? 0),
    },
  ];

  return (
    <div className="space-y-7 animate-fade-up">
      <PageHeader
        title={t.dashboard.title}
        subtitle={
          activeOrg
            ? `${activeOrg.name} (${activeOrg.functional_currency}) — ${t.dashboard.subtitle}`
            : t.dashboard.subtitle
        }
        badge={
          summary && (
            <Badge variant={summary.trial_balance_balanced ? "success" : "danger"} dot>
              <Scale className="w-3 h-3" />
              {summary.trial_balance_balanced
                ? "Double-Entry Trial Balance Verified"
                : "Ledger Imbalance Detected"}
            </Badge>
          )
        }
        actions={
          <div className="flex flex-wrap items-center gap-2">
            <Link to="/reports" className={buttonClasses("outline", "sm")}>
              <BarChart3 className="w-3.5 h-3.5 text-brand-500" />
              Financial Reports
            </Link>
            <Link to="/accounting/journals" className={buttonClasses("primary", "sm")}>
              <Plus className="w-3.5 h-3.5" />
              New Journal Entry
            </Link>
          </div>
        }
      />

      {orgs && orgs.total === 0 && hasPermission("organization:create") && (
        <Card className="border-brand-300 dark:border-brand-500/30 bg-brand-50/40 dark:bg-brand-500/10">
          <CardBody className="flex flex-wrap items-center justify-between gap-4">
            <div>
              <h2 className="text-base font-semibold text-[var(--text-primary)]">
                Create Your First Company to Begin
              </h2>
              <p className="text-sm text-[var(--text-secondary)] mt-1">
                Add one or more companies under your workspace with ready-to-use Chart of Accounts
                and fiscal periods, and switch between them anytime.
              </p>
            </div>
            <div className="flex flex-wrap gap-2">
              {demoTenant && me?.tenant.slug !== "demo-sandbox" && (
                <Button
                  variant="outline"
                  onClick={() => void switchTenant(demoTenant.id)}
                >
                  Open Shared Demo Company
                </Button>
              )}
              <Link to="/organizations?create=1" className={buttonClasses("primary", "md")}>
                <Plus className="w-4 h-4" />
                Add Company
              </Link>
            </div>
          </CardBody>
        </Card>
      )}

      {/* Primary Financial KPIs */}
      {summary && (
        <div className="grid grid-cols-1 sm:grid-cols-2 xl:grid-cols-4 gap-4">
          <StatCard
            label={`Total Assets (${activeOrg?.code ?? "ORG"})`}
            value={`${formatAmount2(summary.total_assets)} ${currency}`}
            hint="Balance Sheet total"
            icon={<Landmark className="w-4 h-4" />}
          />
          <StatCard
            label="Total Revenue"
            value={`${formatAmount2(summary.total_revenue)} ${currency}`}
            hint="Posted income ledger"
            tone="success"
            icon={<TrendingUp className="w-4 h-4" />}
          />
          <StatCard
            label="Total Expenses"
            value={`${formatAmount2(summary.total_expenses)} ${currency}`}
            hint="COGS & operating expenses"
            tone="warning"
            icon={<Receipt className="w-4 h-4" />}
          />
          <StatCard
            label="Net Profit"
            value={`${formatAmount2(summary.net_profit)} ${currency}`}
            hint={
              pnl?.net_margin_percent ? `Margin ${pnl.net_margin_percent}%` : "Revenue − Expenses"
            }
            tone="brand"
            icon={<Scale className="w-4 h-4" />}
          />
        </div>
      )}

      {/* Financial Visualizations Grid */}
      {summary && (
        <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
          <Card className="lg:col-span-2">
            <CardHeader
              title="Financial Performance & Working Capital"
              subtitle="Posted General Ledger performance vs. Cash & AR/AP position"
              icon={<BarChart3 className="w-4 h-4" />}
              action={
                <Link
                  to="/reports"
                  className="text-xs font-medium text-brand-600 dark:text-brand-400 hover:underline inline-flex items-center gap-1"
                >
                  Open Reports <ArrowRight className="w-3 h-3" />
                </Link>
              }
            />
            <CardBody>
              <FinancialBarChart
                data={chartData}
                primaryLabel="Assets / Revenue / Inflow / AR"
                secondaryLabel="Expenses / Opening Cash / AP"
                currencyCode={currency}
              />
            </CardBody>
          </Card>

          <Card>
            <CardHeader
              title="Capital Structure & Cash"
              subtitle="Accounting equation & liquidity snapshot"
              icon={<Scale className="w-4 h-4" />}
            />
            <CardBody className="space-y-5">
              <CompositionBar
                segments={[
                  {
                    label: "Assets",
                    value: Number(summary.total_assets),
                    colorClass: "bg-brand-500",
                    formatted: `${formatAmount2(summary.total_assets)} ${currency}`,
                  },
                  {
                    label: "Liabilities",
                    value: Number(summary.total_liabilities),
                    colorClass: "bg-amber-500",
                    formatted: `${formatAmount2(summary.total_liabilities)} ${currency}`,
                  },
                  {
                    label: "Equity",
                    value: Number(summary.total_equity),
                    colorClass: "bg-emerald-500",
                    formatted: `${formatAmount2(summary.total_equity)} ${currency}`,
                  },
                ]}
              />

              <div className="pt-3 border-t border-[var(--border-subtle)] space-y-2.5 text-xs">
                <div className="flex items-center justify-between">
                  <span className="text-[var(--text-secondary)]">Closing Cash Balance</span>
                  <span className="font-mono font-semibold text-[var(--text-primary)] tabular-nums">
                    {cashFlow?.closing_cash_balance ?? "0.00"} {currency}
                  </span>
                </div>
                <div className="flex items-center justify-between">
                  <span className="text-[var(--text-secondary)]">Open Receivables (AR)</span>
                  <span className="font-mono font-semibold text-emerald-600 dark:text-emerald-400 tabular-nums">
                    {arAging?.summary.total ?? "0.00"} {currency}
                  </span>
                </div>
                <div className="flex items-center justify-between">
                  <span className="text-[var(--text-secondary)]">Open Payables (AP)</span>
                  <span className="font-mono font-semibold text-amber-600 dark:text-amber-400 tabular-nums">
                    {apAging?.summary.total ?? "0.00"} {currency}
                  </span>
                </div>
              </div>
            </CardBody>
          </Card>
        </div>
      )}

      {/* Workspace Summary Cards */}
      <div className="grid grid-cols-1 md:grid-cols-4 gap-4">
        <Link
          to="/organizations"
          className="bg-[var(--bg-surface)] rounded-xl border border-[var(--border-subtle)] p-5 shadow-card hover:shadow-card-hover transition-all"
        >
          <div className="flex items-center justify-between">
            <span className="text-xs font-medium text-[var(--text-muted)]">
              {t.dashboard.activeOrgs}
            </span>
            <Building2 className="w-4 h-4 text-brand-500" />
          </div>
          <div className="mt-2.5 text-2xl font-bold tabular-nums">{orgs?.total ?? 0}</div>
          <div className="mt-1 text-xs text-[var(--text-muted)]">Tenant: {me?.tenant.slug}</div>
        </Link>

        <Link
          to="/accounting/journals"
          className="bg-[var(--bg-surface)] rounded-xl border border-[var(--border-subtle)] p-5 shadow-card hover:shadow-card-hover transition-all"
        >
          <div className="flex items-center justify-between">
            <span className="text-xs font-medium text-[var(--text-muted)]">
              Posted / Draft Journals
            </span>
            <BookOpen className="w-4 h-4 text-emerald-500" />
          </div>
          <div className="mt-2.5 text-2xl font-bold tabular-nums">
            {summary ? `${summary.posted_journal_count} / ${summary.draft_journal_count}` : "—"}
          </div>
          <div className="mt-1 text-xs text-[var(--text-muted)] flex items-center gap-1">
            <CheckCircle2 className="w-3 h-3 text-emerald-500" />
            Immutable posted ledger
          </div>
        </Link>

        <Link
          to="/payables"
          className="bg-[var(--bg-surface)] rounded-xl border border-[var(--border-subtle)] p-5 shadow-card hover:shadow-card-hover transition-all"
        >
          <div className="flex items-center justify-between">
            <span className="text-xs font-medium text-[var(--text-muted)]">
              Receivables &amp; Payables
            </span>
            <Truck className="w-4 h-4 text-amber-500" />
          </div>
          <div className="mt-2.5 text-lg font-bold font-mono tabular-nums">
            {arAging?.documents.length ?? 0} AR · {apAging?.documents.length ?? 0} AP
          </div>
          <div className="mt-1 text-xs text-[var(--text-muted)]">Open subledger documents</div>
        </Link>

        <Link
          to="/integrations"
          className="bg-[var(--bg-surface)] rounded-xl border border-[var(--border-subtle)] p-5 shadow-card hover:shadow-card-hover transition-all"
        >
          <div className="flex items-center justify-between">
            <span className="text-xs font-medium text-[var(--text-muted)]">
              {t.dashboard.mcpTokens}
            </span>
            <div className="flex items-center gap-1.5">
              <Plug className="w-4 h-4 text-sky-500" />
              <Bot className="w-4 h-4 text-violet-500" />
            </div>
          </div>
          <div className="mt-2.5 text-2xl font-bold tabular-nums">{activeTokens}</div>
          <div className="mt-1 text-xs text-[var(--text-muted)]">
            MCP + Xero / QBO / DATEV sync
          </div>
        </Link>
      </div>

      {/* Audit Activity Feed */}
      <Card>
        <CardHeader
          title={t.dashboard.recentAudit}
          icon={<FileSearch className="w-4 h-4" />}
          action={
            <Link
              to="/audit"
              className="text-xs font-medium text-brand-600 dark:text-brand-400 hover:underline"
            >
              View all
            </Link>
          }
        />
        <div className="divide-y divide-[var(--border-subtle)]">
          {auditLogs?.items.slice(0, 6).map((log) => (
            <div
              key={log.id}
              className="px-5 py-3 flex flex-wrap items-center justify-between gap-3 text-sm hover:bg-[var(--bg-hover)] transition-colors"
            >
              <div className="flex flex-wrap items-center gap-2">
                <span className="font-medium text-[var(--text-primary)]">{log.action}</span>
                <span className="text-[var(--text-muted)]">·</span>
                <span className="text-[var(--text-secondary)] text-xs">{log.resource_type}</span>
                {log.mcp_client_name && (
                  <Badge variant="brand">{log.mcp_client_name}</Badge>
                )}
              </div>
              <div className="flex items-center gap-3">
                <Badge variant="neutral">
                  <span className="font-mono text-[11px]">{log.source_interface}</span>
                </Badge>
                <span className="text-xs text-[var(--text-muted)] font-mono tabular-nums">
                  {new Date(log.created_at).toLocaleString()}
                </span>
              </div>
            </div>
          ))}
          {(!auditLogs || auditLogs.items.length === 0) && (
            <div className="px-6 py-8 text-center text-sm text-[var(--text-muted)]">
              No audit events recorded yet.
            </div>
          )}
        </div>
      </Card>
    </div>
  );
}
