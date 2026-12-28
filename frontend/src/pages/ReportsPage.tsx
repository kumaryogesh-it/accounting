import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import {
  ArrowDownUp,
  BarChart3,
  BookOpen,
  CheckCircle2,
  Clock,
  Download,
  FileSpreadsheet,
  FileText,
  Scale,
  TrendingUp,
} from "lucide-react";
import { api } from "../services/api";
import { useOptionalActiveOrg } from "../hooks/useActiveOrg";
import { useAuth } from "../hooks/useAuth";
import { AgingReportView } from "../components/SubledgerViews";
import {
  BudgetVsActualPanel,
  CashFlowForecastPanel,
} from "../components/ReportsForecastAndBudget";
import type { StatementAccountLine } from "../types/api";
import {
  Alert,
  Badge,
  Button,
  Card,
  CardBody,
  CardHeader,
  CompositionBar,
  Field,
  FinancialBarChart,
  Input,
  Modal,
  PageHeader,
  Select,
  StatCard,
  Table,
  Tabs,
  Tbody,
  Td,
  Tfoot,
  Th,
  Thead,
  Tr,
} from "../components/ui";

type ReportTab =
  | "profit_and_loss"
  | "balance_sheet"
  | "cash_flow"
  | "cash_forecast"
  | "budget_vs_actual"
  | "trial_balance"
  | "ledger_summary"
  | "aging";

interface DrillDownTarget {
  accountId: string;
  code: string;
  name: string;
  fromDate?: string;
  toDate?: string;
}

function StatementSection({
  title,
  lines,
  subtotalLabel,
  subtotalAmount,
  currencyCode,
  showComparative,
  showRevenuePercent,
  onDrillDown,
}: {
  title: string;
  lines: StatementAccountLine[];
  subtotalLabel: string;
  subtotalAmount: string;
  currencyCode: string;
  showComparative: boolean;
  showRevenuePercent?: boolean;
  onDrillDown: (line: StatementAccountLine) => void;
}) {
  return (
    <Card className="overflow-hidden">
      <CardHeader
        title={title}
        action={<Badge variant="neutral">{currencyCode}</Badge>}
      />
      <div className="overflow-x-auto">
        <Table>
          <Thead>
            <Tr>
              <Th>Code</Th>
              <Th>Account</Th>
              <Th align="right">Amount</Th>
              {showComparative && (
                <>
                  <Th align="right">Comparative</Th>
                  <Th align="right">Variance</Th>
                </>
              )}
              {showRevenuePercent && <Th align="right">% of Revenue</Th>}
            </Tr>
          </Thead>
          <Tbody>
            {lines.map((line) => (
              <Tr
                key={`${line.code}-${line.name}`}
                onClick={() => line.account_id && onDrillDown(line)}
                className={
                  line.account_id
                    ? "hover:bg-brand-50/50 dark:hover:bg-brand-500/10 cursor-pointer transition-colors"
                    : "hover:bg-[var(--bg-hover)]"
                }
              >
                <Td className="font-mono text-xs text-[var(--text-muted)]">
                  {line.code}
                </Td>
                <Td className="font-medium text-[var(--text-primary)]">
                  {line.name}
                  {line.account_id && (
                    <span className="ml-2 text-[11px] font-normal text-brand-600 dark:text-brand-400">
                      Drill down
                    </span>
                  )}
                </Td>
                <Td align="right" className="font-mono tabular-nums text-[var(--text-primary)]">
                  {line.amount}
                </Td>
                {showComparative && (
                  <>
                    <Td align="right" className="font-mono tabular-nums text-[var(--text-muted)]">
                      {line.comparative_amount ?? "—"}
                    </Td>
                    <Td align="right" className="font-mono tabular-nums text-[var(--text-secondary)]">
                      {line.variance ?? "—"}
                    </Td>
                  </>
                )}
                {showRevenuePercent && (
                  <Td align="right" className="font-mono tabular-nums text-[var(--text-muted)]">
                    {line.percentage_of_revenue ? `${line.percentage_of_revenue}%` : "—"}
                  </Td>
                )}
              </Tr>
            ))}
            {lines.length === 0 && (
              <Tr>
                <Td
                  colSpan={3 + (showComparative ? 2 : 0) + (showRevenuePercent ? 1 : 0)}
                  align="center"
                  className="py-5 text-xs text-[var(--text-muted)]"
                >
                  No posted activity in this section for the selected period.
                </Td>
              </Tr>
            )}
          </Tbody>
          <Tfoot>
            <Tr>
              <Td colSpan={2}>{subtotalLabel}</Td>
              <Td align="right" className="font-mono tabular-nums">
                {subtotalAmount} {currencyCode}
              </Td>
              {showComparative && <Td colSpan={2} />}
              {showRevenuePercent && <Td />}
            </Tr>
          </Tfoot>
        </Table>
      </div>
    </Card>
  );
}

export function ReportsPage() {
  const activeOrgCtx = useOptionalActiveOrg();
  const activeOrg = activeOrgCtx?.activeOrg ?? null;
  const activeOrgId = activeOrgCtx?.activeOrgId ?? null;
  const { hasPermission } = useAuth();

  const [tab, setTab] = useState<ReportTab>("profit_and_loss");
  const [fromDate, setFromDate] = useState("2026-01-01");
  const [toDate, setToDate] = useState("2026-12-31");
  const [compareFromDate, setCompareFromDate] = useState("");
  const [compareToDate, setCompareToDate] = useState("");
  const [asOfDate, setAsOfDate] = useState("2026-12-31");
  const [compareAsOfDate, setCompareAsOfDate] = useState("");
  const [cashFlowMethod, setCashFlowMethod] = useState<"indirect" | "direct">("indirect");
  const [reportingCurrency, setReportingCurrency] = useState("");
  const [agingKind, setAgingKind] = useState<"ar_aging" | "ap_aging">("ar_aging");
  const [ledgerAccountType, setLedgerAccountType] = useState("");
  const [ledgerSearch, setLedgerSearch] = useState("");
  const [includeZeroLedger, setIncludeZeroLedger] = useState(false);
  const [exportingFormat, setExportingFormat] = useState<string | null>(null);
  const [exportError, setExportError] = useState<string | null>(null);
  const [drillDown, setDrillDown] = useState<DrillDownTarget | null>(null);

  const canReadReports = hasPermission("report:read") || hasPermission("ledger:read");
  const canExportReports = hasPermission("report:export") || hasPermission("ledger:read");

  const { data: currencies } = useQuery({
    queryKey: ["currencies"],
    queryFn: () => api.listCurrencies(),
    enabled: Boolean(activeOrgId),
  });

  const { data: pnl, isLoading: loadingPnl } = useQuery({
    queryKey: [
      "report-pnl",
      activeOrgId,
      fromDate,
      toDate,
      compareFromDate,
      compareToDate,
      reportingCurrency,
    ],
    queryFn: () =>
      api.getProfitAndLoss(activeOrgId!, {
        from_date: fromDate || undefined,
        to_date: toDate || undefined,
        compare_from_date: compareFromDate || undefined,
        compare_to_date: compareToDate || undefined,
        reporting_currency: reportingCurrency || undefined,
      }),
    enabled: Boolean(activeOrgId) && tab === "profit_and_loss" && canReadReports,
  });

  const { data: balanceSheet, isLoading: loadingBs } = useQuery({
    queryKey: ["report-bs", activeOrgId, asOfDate, compareAsOfDate, reportingCurrency],
    queryFn: () =>
      api.getBalanceSheet(activeOrgId!, {
        as_of_date: asOfDate || undefined,
        comparative_as_of_date: compareAsOfDate || undefined,
        reporting_currency: reportingCurrency || undefined,
      }),
    enabled: Boolean(activeOrgId) && tab === "balance_sheet" && canReadReports,
  });

  const { data: cashFlow, isLoading: loadingCf } = useQuery({
    queryKey: ["report-cf", activeOrgId, fromDate, toDate, cashFlowMethod, reportingCurrency],
    queryFn: () =>
      api.getCashFlow(activeOrgId!, {
        from_date: fromDate || undefined,
        to_date: toDate || undefined,
        method: cashFlowMethod,
        reporting_currency: reportingCurrency || undefined,
      }),
    enabled: Boolean(activeOrgId) && tab === "cash_flow" && canReadReports,
  });

  const { data: trialBalance, isLoading: loadingTb } = useQuery({
    queryKey: ["trial-balance", activeOrgId, asOfDate],
    queryFn: () => api.getTrialBalance(activeOrgId!, asOfDate || undefined),
    enabled: Boolean(activeOrgId) && tab === "trial_balance" && hasPermission("ledger:read"),
  });

  const { data: ledgerActivity, isLoading: loadingLedgerSummary } = useQuery({
    queryKey: [
      "report-ledger-summary",
      activeOrgId,
      fromDate,
      toDate,
      ledgerAccountType,
      ledgerSearch,
      includeZeroLedger,
      reportingCurrency,
    ],
    queryFn: () =>
      api.getLedgerActivity(activeOrgId!, {
        from_date: fromDate || undefined,
        to_date: toDate || undefined,
        account_type: ledgerAccountType || undefined,
        search: ledgerSearch || undefined,
        include_zero_activity: includeZeroLedger,
        reporting_currency: reportingCurrency || undefined,
      }),
    enabled: Boolean(activeOrgId) && tab === "ledger_summary" && canReadReports,
  });

  const { data: arAging } = useQuery({
    queryKey: ["report-ar-aging", activeOrgId, asOfDate],
    queryFn: () => api.getArAging(activeOrgId!, asOfDate || undefined),
    enabled:
      Boolean(activeOrgId) &&
      tab === "aging" &&
      agingKind === "ar_aging" &&
      hasPermission("invoice:read"),
  });

  const { data: apAging } = useQuery({
    queryKey: ["report-ap-aging", activeOrgId, asOfDate],
    queryFn: () => api.getApAging(activeOrgId!, asOfDate || undefined),
    enabled:
      Boolean(activeOrgId) &&
      tab === "aging" &&
      agingKind === "ap_aging" &&
      hasPermission("bill:read"),
  });

  const { data: drillDownEntries, isLoading: loadingDrillDown } = useQuery({
    queryKey: ["report-drilldown", activeOrgId, drillDown],
    queryFn: () =>
      api.listLedgerEntries(activeOrgId!, {
        account_id: drillDown!.accountId,
        from_date: drillDown?.fromDate,
        to_date: drillDown?.toDate,
      }),
    enabled: Boolean(activeOrgId && drillDown) && hasPermission("ledger:read"),
  });

  if (!activeOrgId) {
    return (
      <Card>
        <CardBody className="text-sm text-[var(--text-muted)]">
          Select or create an active company to open Financial Reports.
        </CardBody>
      </Card>
    );
  }

  const handleExport = async (format: "pdf" | "xlsx" | "csv" | "json") => {
    setExportError(null);
    setExportingFormat(format);
    const reportName =
      tab === "aging"
        ? agingKind
        : tab === "cash_forecast"
        ? "cash_flow"
        : tab === "budget_vs_actual"
        ? "profit_and_loss"
        : tab;
    try {
      await api.downloadReportExport(activeOrgId, {
        report: reportName,
        format,
        from_date:
          tab === "profit_and_loss" || tab === "cash_flow" || tab === "ledger_summary"
            ? fromDate
            : undefined,
        to_date:
          tab === "profit_and_loss" || tab === "cash_flow" || tab === "ledger_summary"
            ? toDate
            : undefined,
        as_of_date:
          tab === "balance_sheet" || tab === "trial_balance" || tab === "aging"
            ? asOfDate
            : undefined,
        method: tab === "cash_flow" ? cashFlowMethod : undefined,
        reporting_currency: reportingCurrency || undefined,
      });
    } catch (err) {
      setExportError(err instanceof Error ? err.message : "Failed to export report");
    } finally {
      setExportingFormat(null);
    }
  };

  return (
    <div className="space-y-6 animate-fade-up">
      <PageHeader
        title="Financial Reports"
        subtitle={`${activeOrg?.name ?? ""} (${
          activeOrg?.functional_currency ?? "USD"
        }) — Auditable financial statements generated from posted general ledger entries`}
        actions={
          canExportReports &&
          tab !== "cash_forecast" &&
          tab !== "budget_vs_actual" && (
            <div className="flex flex-wrap items-center gap-2">
              {(["pdf", "xlsx", "csv", "json"] as const).map((fmt) => (
                <Button
                  key={fmt}
                  variant="outline"
                  size="sm"
                  icon={<Download className="w-3.5 h-3.5" />}
                  disabled={exportingFormat !== null}
                  loading={exportingFormat === fmt}
                  onClick={() => handleExport(fmt)}
                >
                  {fmt.toUpperCase()}
                </Button>
              ))}
            </div>
          )
        }
      />

      {exportError && <Alert tone="error">{exportError}</Alert>}

      <Tabs
        active={tab}
        onChange={setTab}
        items={[
          { id: "profit_and_loss", label: "Profit & Loss", icon: <TrendingUp className="w-4 h-4" /> },
          { id: "balance_sheet", label: "Balance Sheet", icon: <Scale className="w-4 h-4" /> },
          { id: "cash_flow", label: "Cash Flow", icon: <ArrowDownUp className="w-4 h-4" /> },
          { id: "cash_forecast", label: "Cash Forecast (30/90/180d)", icon: <TrendingUp className="w-4 h-4" /> },
          { id: "budget_vs_actual", label: "Budget vs Actual", icon: <BarChart3 className="w-4 h-4" /> },
          { id: "trial_balance", label: "Trial Balance", icon: <FileSpreadsheet className="w-4 h-4" /> },
          { id: "ledger_summary", label: "Per-Ledger Activity", icon: <BookOpen className="w-4 h-4" /> },
          { id: "aging", label: "AR & AP Aging", icon: <Clock className="w-4 h-4" /> },
        ]}
      />

      {/* Filters Toolbar */}
      <Card>
        <CardBody className="flex flex-wrap items-end gap-4 py-3.5">
          {(tab === "profit_and_loss" || tab === "cash_flow" || tab === "ledger_summary") && (
            <>
              <Field label="From Date" className="w-40">
                <Input type="date" value={fromDate} onChange={(e) => setFromDate(e.target.value)} />
              </Field>
              <Field label="To Date" className="w-40">
                <Input type="date" value={toDate} onChange={(e) => setToDate(e.target.value)} />
              </Field>
            </>
          )}

          {tab === "ledger_summary" && (
            <>
              <Field label="Account Type" className="w-44">
                <Select
                  value={ledgerAccountType}
                  onChange={(e) => setLedgerAccountType(e.target.value)}
                >
                  <option value="">All Ledger Types</option>
                  <option value="assets">Assets</option>
                  <option value="liabilities">Liabilities</option>
                  <option value="equity">Equity</option>
                  <option value="revenue">Revenue</option>
                  <option value="cost_of_goods_sold">COGS</option>
                  <option value="expenses">Expenses</option>
                </Select>
              </Field>
              <Field label="Search Ledger" className="w-52">
                <Input
                  value={ledgerSearch}
                  onChange={(e) => setLedgerSearch(e.target.value)}
                  placeholder="Code or account name..."
                />
              </Field>
              <label className="inline-flex items-center gap-2 text-xs text-[var(--text-secondary)] pb-2 cursor-pointer">
                <input
                  type="checkbox"
                  checked={includeZeroLedger}
                  onChange={(e) => setIncludeZeroLedger(e.target.checked)}
                />
                <span>Include zero-activity ledgers</span>
              </label>
            </>
          )}

          {tab === "profit_and_loss" && (
            <>
              <Field label="Compare From (Optional)" className="w-40">
                <Input
                  type="date"
                  value={compareFromDate}
                  onChange={(e) => setCompareFromDate(e.target.value)}
                />
              </Field>
              <Field label="Compare To (Optional)" className="w-40">
                <Input
                  type="date"
                  value={compareToDate}
                  onChange={(e) => setCompareToDate(e.target.value)}
                />
              </Field>
            </>
          )}

          {(tab === "balance_sheet" || tab === "trial_balance") && (
            <Field label="As Of Date" className="w-40">
              <Input type="date" value={asOfDate} onChange={(e) => setAsOfDate(e.target.value)} />
            </Field>
          )}

          {tab === "balance_sheet" && (
            <Field label="Comparative Date (Optional)" className="w-44">
              <Input
                type="date"
                value={compareAsOfDate}
                onChange={(e) => setCompareAsOfDate(e.target.value)}
              />
            </Field>
          )}

          {tab === "cash_flow" && (
            <Field label="Method" className="w-44">
              <Select
                value={cashFlowMethod}
                onChange={(e) => setCashFlowMethod(e.target.value as "indirect" | "direct")}
              >
                <option value="indirect">Indirect Method</option>
                <option value="direct">Direct Method</option>
              </Select>
            </Field>
          )}

          {tab === "aging" && (
            <Field label="Subledger" className="w-60">
              <Select
                value={agingKind}
                onChange={(e) => setAgingKind(e.target.value as "ar_aging" | "ap_aging")}
              >
                <option value="ar_aging">Accounts Receivable Aging</option>
                <option value="ap_aging">Accounts Payable Aging</option>
              </Select>
            </Field>
          )}

          {tab !== "trial_balance" && tab !== "aging" && (
            <Field label="Reporting Currency" className="w-56">
              <Select
                value={reportingCurrency}
                onChange={(e) => setReportingCurrency(e.target.value)}
              >
                <option value="">Functional ({activeOrg?.functional_currency ?? "USD"})</option>
                {currencies
                  ?.filter((c) => c.code !== activeOrg?.functional_currency)
                  .map((c) => (
                    <option key={c.code} value={c.code}>
                      {c.code} — {c.name}
                    </option>
                  ))}
              </Select>
            </Field>
          )}
        </CardBody>
      </Card>

      {/* Profit & Loss */}
      {tab === "profit_and_loss" && (
        <div className="space-y-6">
          {loadingPnl && (
            <div className="text-sm text-[var(--text-muted)]">Generating Profit &amp; Loss...</div>
          )}
          {pnl && (
            <>
              <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
                <StatCard
                  label="Total Revenue"
                  value={`${pnl.total_revenue} ${pnl.currency_code}`}
                />
                <StatCard
                  label="Gross Profit"
                  value={`${pnl.gross_profit} ${pnl.currency_code}`}
                  hint={pnl.gross_margin_percent ? `Margin: ${pnl.gross_margin_percent}%` : undefined}
                />
                <StatCard
                  label="Operating Income"
                  value={`${pnl.operating_income} ${pnl.currency_code}`}
                />
                <StatCard
                  label="Net Profit / (Loss)"
                  value={`${pnl.net_profit} ${pnl.currency_code}`}
                  tone="success"
                  hint={pnl.net_margin_percent ? `Net Margin: ${pnl.net_margin_percent}%` : undefined}
                />
              </div>

              <Card>
                <CardHeader
                  title="Income Statement Mix"
                  subtitle={`${pnl.from_date} to ${pnl.to_date}`}
                  icon={<BarChart3 className="w-4 h-4" />}
                />
                <CardBody>
                  <FinancialBarChart
                    currencyCode={pnl.currency_code}
                    primaryLabel="Period Total"
                    secondaryLabel="Cost / Expense"
                    data={[
                      { label: "Revenue", primary: Number(pnl.total_revenue) },
                      {
                        label: "COGS & OpEx",
                        primary: Number(pnl.total_cogs) + Number(pnl.total_operating_expenses),
                      },
                      { label: "Operating Income", primary: Number(pnl.operating_income) },
                      { label: "Net Profit", primary: Number(pnl.net_profit) },
                    ]}
                  />
                </CardBody>
              </Card>

              <StatementSection
                title="Revenue"
                lines={pnl.revenue_lines}
                subtotalLabel="Total Revenue"
                subtotalAmount={pnl.total_revenue}
                currencyCode={pnl.currency_code}
                showComparative={Boolean(pnl.compare_from_date)}
                showRevenuePercent
                onDrillDown={(line) =>
                  line.account_id &&
                  setDrillDown({
                    accountId: line.account_id,
                    code: line.code,
                    name: line.name,
                    fromDate: pnl.from_date,
                    toDate: pnl.to_date,
                  })
                }
              />

              <StatementSection
                title="Cost of Goods Sold"
                lines={pnl.cogs_lines}
                subtotalLabel="Total Cost of Goods Sold"
                subtotalAmount={pnl.total_cogs}
                currencyCode={pnl.currency_code}
                showComparative={Boolean(pnl.compare_from_date)}
                showRevenuePercent
                onDrillDown={(line) =>
                  line.account_id &&
                  setDrillDown({
                    accountId: line.account_id,
                    code: line.code,
                    name: line.name,
                    fromDate: pnl.from_date,
                    toDate: pnl.to_date,
                  })
                }
              />

              <StatementSection
                title="Operating Expenses"
                lines={pnl.operating_expense_lines}
                subtotalLabel="Total Operating Expenses"
                subtotalAmount={pnl.total_operating_expenses}
                currencyCode={pnl.currency_code}
                showComparative={Boolean(pnl.compare_from_date)}
                showRevenuePercent
                onDrillDown={(line) =>
                  line.account_id &&
                  setDrillDown({
                    accountId: line.account_id,
                    code: line.code,
                    name: line.name,
                    fromDate: pnl.from_date,
                    toDate: pnl.to_date,
                  })
                }
              />

              {(pnl.other_income_lines.length > 0 || pnl.other_expense_lines.length > 0) && (
                <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
                  <StatementSection
                    title="Other Income"
                    lines={pnl.other_income_lines}
                    subtotalLabel="Total Other Income"
                    subtotalAmount={pnl.total_other_income}
                    currencyCode={pnl.currency_code}
                    showComparative={Boolean(pnl.compare_from_date)}
                    onDrillDown={(line) =>
                      line.account_id &&
                      setDrillDown({
                        accountId: line.account_id,
                        code: line.code,
                        name: line.name,
                        fromDate: pnl.from_date,
                        toDate: pnl.to_date,
                      })
                    }
                  />
                  <StatementSection
                    title="Other Expenses"
                    lines={pnl.other_expense_lines}
                    subtotalLabel="Total Other Expenses"
                    subtotalAmount={pnl.total_other_expenses}
                    currencyCode={pnl.currency_code}
                    showComparative={Boolean(pnl.compare_from_date)}
                    onDrillDown={(line) =>
                      line.account_id &&
                      setDrillDown({
                        accountId: line.account_id,
                        code: line.code,
                        name: line.name,
                        fromDate: pnl.from_date,
                        toDate: pnl.to_date,
                      })
                    }
                  />
                </div>
              )}
            </>
          )}
        </div>
      )}

      {/* Balance Sheet */}
      {tab === "balance_sheet" && (
        <div className="space-y-6">
          {loadingBs && (
            <div className="text-sm text-[var(--text-muted)]">Generating Balance Sheet...</div>
          )}
          {balanceSheet && (
            <>
              <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
                <StatCard
                  label="Total Assets"
                  value={`${balanceSheet.total_assets} ${balanceSheet.currency_code}`}
                />
                <StatCard
                  label="Total Liabilities"
                  value={`${balanceSheet.total_liabilities} ${balanceSheet.currency_code}`}
                />
                <StatCard
                  label="Total Equity"
                  value={`${balanceSheet.total_equity} ${balanceSheet.currency_code}`}
                />
                <StatCard
                  label="Accounting Equation"
                  tone={balanceSheet.is_balanced ? "success" : "danger"}
                  icon={<CheckCircle2 className="w-4 h-4" />}
                  value={
                    balanceSheet.is_balanced
                      ? "Assets = Liabilities + Equity"
                      : "Imbalance Detected"
                  }
                  hint={`L+E: ${balanceSheet.total_liabilities_and_equity} ${balanceSheet.currency_code}`}
                />
              </div>

              <Card>
                <CardHeader
                  title="Position Composition"
                  subtitle={`As of ${balanceSheet.as_of_date}`}
                />
                <CardBody>
                  <CompositionBar
                    segments={[
                      {
                        label: "Current Assets",
                        value: Number(balanceSheet.total_current_assets),
                        colorClass: "bg-brand-500",
                        formatted: `${balanceSheet.total_current_assets} ${balanceSheet.currency_code}`,
                      },
                      {
                        label: "Non-Current Assets",
                        value: Number(balanceSheet.total_non_current_assets),
                        colorClass: "bg-sky-500",
                        formatted: `${balanceSheet.total_non_current_assets} ${balanceSheet.currency_code}`,
                      },
                      {
                        label: "Liabilities",
                        value: Number(balanceSheet.total_liabilities),
                        colorClass: "bg-amber-500",
                        formatted: `${balanceSheet.total_liabilities} ${balanceSheet.currency_code}`,
                      },
                      {
                        label: "Equity",
                        value: Number(balanceSheet.total_equity),
                        colorClass: "bg-emerald-500",
                        formatted: `${balanceSheet.total_equity} ${balanceSheet.currency_code}`,
                      },
                    ]}
                  />
                </CardBody>
              </Card>

              <StatementSection
                title="Current Assets"
                lines={balanceSheet.current_assets}
                subtotalLabel="Total Current Assets"
                subtotalAmount={balanceSheet.total_current_assets}
                currencyCode={balanceSheet.currency_code}
                showComparative={Boolean(balanceSheet.comparative_as_of_date)}
                onDrillDown={(line) =>
                  line.account_id &&
                  setDrillDown({
                    accountId: line.account_id,
                    code: line.code,
                    name: line.name,
                    toDate: balanceSheet.as_of_date,
                  })
                }
              />

              <StatementSection
                title="Non-Current Assets"
                lines={balanceSheet.non_current_assets}
                subtotalLabel="Total Non-Current Assets"
                subtotalAmount={balanceSheet.total_non_current_assets}
                currencyCode={balanceSheet.currency_code}
                showComparative={Boolean(balanceSheet.comparative_as_of_date)}
                onDrillDown={(line) =>
                  line.account_id &&
                  setDrillDown({
                    accountId: line.account_id,
                    code: line.code,
                    name: line.name,
                    toDate: balanceSheet.as_of_date,
                  })
                }
              />

              <StatementSection
                title="Current Liabilities"
                lines={balanceSheet.current_liabilities}
                subtotalLabel="Total Current Liabilities"
                subtotalAmount={balanceSheet.total_current_liabilities}
                currencyCode={balanceSheet.currency_code}
                showComparative={Boolean(balanceSheet.comparative_as_of_date)}
                onDrillDown={(line) =>
                  line.account_id &&
                  setDrillDown({
                    accountId: line.account_id,
                    code: line.code,
                    name: line.name,
                    toDate: balanceSheet.as_of_date,
                  })
                }
              />

              <StatementSection
                title="Non-Current Liabilities"
                lines={balanceSheet.non_current_liabilities}
                subtotalLabel="Total Non-Current Liabilities"
                subtotalAmount={balanceSheet.total_non_current_liabilities}
                currencyCode={balanceSheet.currency_code}
                showComparative={Boolean(balanceSheet.comparative_as_of_date)}
                onDrillDown={(line) =>
                  line.account_id &&
                  setDrillDown({
                    accountId: line.account_id,
                    code: line.code,
                    name: line.name,
                    toDate: balanceSheet.as_of_date,
                  })
                }
              />

              <StatementSection
                title="Equity (including Current Period Earnings)"
                lines={balanceSheet.equity_lines}
                subtotalLabel="Total Equity"
                subtotalAmount={balanceSheet.total_equity}
                currencyCode={balanceSheet.currency_code}
                showComparative={Boolean(balanceSheet.comparative_as_of_date)}
                onDrillDown={(line) =>
                  line.account_id &&
                  setDrillDown({
                    accountId: line.account_id,
                    code: line.code,
                    name: line.name,
                    toDate: balanceSheet.as_of_date,
                  })
                }
              />
            </>
          )}
        </div>
      )}

      {/* Cash Flow Statement */}
      {tab === "cash_flow" && (
        <div className="space-y-6">
          {loadingCf && (
            <div className="text-sm text-[var(--text-muted)]">
              Generating Cash Flow Statement...
            </div>
          )}
          {cashFlow && (
            <>
              <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
                <StatCard
                  label="Operating Cash Flow"
                  value={`${cashFlow.net_cash_from_operating} ${cashFlow.currency_code}`}
                />
                <StatCard
                  label="Investing Cash Flow"
                  value={`${cashFlow.net_cash_from_investing} ${cashFlow.currency_code}`}
                />
                <StatCard
                  label="Financing Cash Flow"
                  value={`${cashFlow.net_cash_from_financing} ${cashFlow.currency_code}`}
                />
                <StatCard
                  label="Closing Cash Balance"
                  tone={cashFlow.reconciles_to_cash ? "success" : "warning"}
                  value={`${cashFlow.closing_cash_balance} ${cashFlow.currency_code}`}
                  hint={`Opening ${cashFlow.opening_cash_balance} + Net ${cashFlow.net_change_in_cash}`}
                />
              </div>

              {(
                [
                  {
                    title: "Operating Activities",
                    lines: cashFlow.operating_activities,
                    totalLabel: "Net Cash from Operating Activities",
                    total: cashFlow.net_cash_from_operating,
                  },
                  {
                    title: "Investing Activities",
                    lines: cashFlow.investing_activities,
                    totalLabel: "Net Cash from Investing Activities",
                    total: cashFlow.net_cash_from_investing,
                  },
                  {
                    title: "Financing Activities",
                    lines: cashFlow.financing_activities,
                    totalLabel: "Net Cash from Financing Activities",
                    total: cashFlow.net_cash_from_financing,
                  },
                ] as const
              ).map((sec) => (
                <Card key={sec.title} className="overflow-hidden">
                  <CardHeader
                    title={sec.title}
                    action={<Badge variant="neutral">{cashFlow.method} method</Badge>}
                  />
                  <div className="overflow-x-auto">
                    <Table>
                    <Tbody>
                      {sec.lines.map((line, idx) => (
                        <Tr
                          key={`${line.label}-${idx}`}
                          className="hover:bg-[var(--bg-hover)] transition-colors"
                        >
                          <Td className="text-[var(--text-primary)]">
                            {line.account_code && (
                              <span className="font-mono text-xs text-[var(--text-muted)] mr-2">
                                {line.account_code}
                              </span>
                            )}
                            {line.label}
                          </Td>
                          <Td align="right" className="font-mono tabular-nums text-[var(--text-primary)]">
                            {line.amount}
                          </Td>
                        </Tr>
                      ))}
                      {sec.lines.length === 0 && (
                        <Tr>
                          <Td
                            colSpan={2}
                            align="center"
                            className="py-4 text-xs text-[var(--text-muted)]"
                          >
                            No cash movements in this section.
                          </Td>
                        </Tr>
                      )}
                    </Tbody>
                    <Tfoot>
                      <Tr>
                        <Td>{sec.totalLabel}</Td>
                        <Td align="right" className="font-mono tabular-nums">
                          {sec.total} {cashFlow.currency_code}
                        </Td>
                      </Tr>
                    </Tfoot>
                  </Table>
                  </div>
                </Card>
              ))}
            </>
          )}
        </div>
      )}

      {/* Trial Balance */}
      {tab === "trial_balance" && (
        <Card className="overflow-hidden">
          <CardHeader
            title="Trial Balance (Posted GL)"
            icon={<BarChart3 className="w-4 h-4" />}
            action={
              trialBalance && (
                <Badge variant={trialBalance.is_balanced ? "success" : "danger"} dot>
                  {trialBalance.is_balanced ? "Balanced (Dr = Cr)" : "Out of Balance"}
                </Badge>
              )
            }
          />
          {loadingTb ? (
            <div className="p-6 text-sm text-[var(--text-muted)]">Loading Trial Balance...</div>
          ) : (
            <div className="overflow-x-auto">
              <Table>
                <Thead>
                  <Tr>
                    <Th>Code</Th>
                    <Th>Account</Th>
                    <Th>Type</Th>
                    <Th align="right">Total Debits</Th>
                    <Th align="right">Total Credits</Th>
                    <Th align="right">Ending Debit</Th>
                    <Th align="right">Ending Credit</Th>
                  </Tr>
                </Thead>
                <Tbody>
                  {trialBalance?.lines.map((line) => (
                    <Tr
                      key={line.account_id}
                      onClick={() =>
                        setDrillDown({
                          accountId: line.account_id,
                          code: line.code,
                          name: line.name,
                          toDate: asOfDate || undefined,
                        })
                      }
                      className="hover:bg-brand-50/40 dark:hover:bg-brand-500/10 cursor-pointer transition-colors"
                    >
                      <Td className="font-mono text-xs text-[var(--text-muted)]">
                        {line.code}
                      </Td>
                      <Td className="font-medium text-[var(--text-primary)]">
                        {line.name}
                      </Td>
                      <Td className="text-xs uppercase text-[var(--text-muted)]">
                        {line.account_type}
                      </Td>
                      <Td align="right" className="font-mono tabular-nums">
                        {line.debit_total}
                      </Td>
                      <Td align="right" className="font-mono tabular-nums">
                        {line.credit_total}
                      </Td>
                      <Td align="right" className="font-mono tabular-nums font-medium">
                        {line.ending_debit}
                      </Td>
                      <Td align="right" className="font-mono tabular-nums font-medium">
                        {line.ending_credit}
                      </Td>
                    </Tr>
                  ))}
                </Tbody>
                {trialBalance && (
                  <Tfoot>
                    <Tr>
                      <Td colSpan={3}>Totals</Td>
                      <Td align="right" className="font-mono tabular-nums">
                        {trialBalance.total_debits}
                      </Td>
                      <Td align="right" className="font-mono tabular-nums">
                        {trialBalance.total_credits}
                      </Td>
                      <Td align="right" className="font-mono tabular-nums">
                        {trialBalance.total_ending_debits}
                      </Td>
                      <Td align="right" className="font-mono tabular-nums">
                        {trialBalance.total_ending_credits}
                      </Td>
                    </Tr>
                  </Tfoot>
                )}
              </Table>
            </div>
          )}
        </Card>
      )}

      {/* Per-Ledger Activity */}
      {tab === "ledger_summary" && (
        <div className="space-y-6">
          {loadingLedgerSummary && (
            <div className="text-sm text-[var(--text-muted)]">
              Calculating per-ledger transaction counts and balances...
            </div>
          )}
          {ledgerActivity && (
            <>
              <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
                <StatCard
                  label="Active Ledgers"
                  value={ledgerActivity.active_ledger_count}
                  icon={<BookOpen className="w-4 h-4" />}
                  tone="brand"
                  hint={`${ledgerActivity.accounts.length} ledgers displayed`}
                />
                <StatCard
                  label="Total Posted Transactions"
                  value={ledgerActivity.total_transaction_count}
                  hint={`${ledgerActivity.from_date} to ${ledgerActivity.to_date}`}
                />
                <StatCard
                  label="Period Total Debits"
                  value={`${ledgerActivity.total_debits} ${ledgerActivity.currency_code}`}
                />
                <StatCard
                  label="Period Total Credits"
                  value={`${ledgerActivity.total_credits} ${ledgerActivity.currency_code}`}
                  tone={
                    ledgerActivity.total_debits === ledgerActivity.total_credits
                      ? "success"
                      : "warning"
                  }
                />
              </div>

              <Card className="overflow-hidden">
                <CardHeader
                  title="Per-Ledger Transaction Volume & Balances"
                  subtitle="Click any ledger account row to inspect every posted journal transaction in this period."
                  action={<Badge variant="neutral">{ledgerActivity.currency_code}</Badge>}
                />
                <div className="overflow-x-auto">
                  <Table>
                    <Thead>
                      <Tr>
                        <Th>Code</Th>
                        <Th>Ledger Account</Th>
                        <Th>Type</Th>
                        <Th align="right">Transactions</Th>
                        <Th align="right">Opening</Th>
                        <Th align="right">Debits</Th>
                        <Th align="right">Credits</Th>
                        <Th align="right">Closing</Th>
                        <Th>Last Tx</Th>
                      </Tr>
                    </Thead>
                    <Tbody>
                      {ledgerActivity.accounts.map((row) => (
                        <Tr
                          key={row.account_id}
                          onClick={() =>
                            setDrillDown({
                              accountId: row.account_id,
                              code: row.code,
                              name: row.name,
                              fromDate: ledgerActivity.from_date,
                              toDate: ledgerActivity.to_date,
                            })
                          }
                          className="hover:bg-brand-50/40 dark:hover:bg-brand-500/10 cursor-pointer transition-colors"
                        >
                          <Td className="font-mono text-xs text-[var(--text-muted)]">
                            {row.code}
                          </Td>
                          <Td className="font-medium text-[var(--text-primary)]">
                            <div>{row.name}</div>
                            <span className="text-[11px] font-normal text-brand-600 dark:text-brand-400">
                              View transactions
                            </span>
                          </Td>
                          <Td className="text-xs uppercase text-[var(--text-muted)]">
                            {row.account_type}
                          </Td>
                          <Td align="right">
                            <Badge variant={row.transaction_count > 0 ? "brand" : "neutral"}>
                              {row.transaction_count} tx
                            </Badge>
                            {row.journal_line_count !== row.transaction_count && (
                              <div className="text-[10px] text-[var(--text-muted)] mt-0.5 font-mono">
                                {row.journal_line_count} lines
                              </div>
                            )}
                          </Td>
                          <Td align="right" className="font-mono tabular-nums text-[var(--text-secondary)]">
                            {row.opening_balance}
                          </Td>
                          <Td align="right" className="font-mono tabular-nums">
                            {row.debit_total}
                          </Td>
                          <Td align="right" className="font-mono tabular-nums">
                            {row.credit_total}
                          </Td>
                          <Td align="right" className="font-mono tabular-nums font-semibold text-[var(--text-primary)]">
                            {row.closing_balance}
                          </Td>
                          <Td className="font-mono text-xs text-[var(--text-muted)]">
                            {row.last_transaction_date ?? "—"}
                          </Td>
                        </Tr>
                      ))}
                      {ledgerActivity.accounts.length === 0 && (
                        <Tr>
                          <Td
                            colSpan={9}
                            align="center"
                            className="py-6 text-xs text-[var(--text-muted)]"
                          >
                            No ledger transactions match the selected filters.
                          </Td>
                        </Tr>
                      )}
                    </Tbody>
                    <Tfoot>
                      <Tr>
                        <Td colSpan={3}>Period Totals</Td>
                        <Td align="right" className="font-mono">
                          {ledgerActivity.total_transaction_count} tx
                        </Td>
                        <Td />
                        <Td align="right" className="font-mono tabular-nums">
                          {ledgerActivity.total_debits}
                        </Td>
                        <Td align="right" className="font-mono tabular-nums">
                          {ledgerActivity.total_credits}
                        </Td>
                        <Td colSpan={2} />
                      </Tr>
                    </Tfoot>
                  </Table>
                </div>
              </Card>
            </>
          )}
        </div>
      )}

      {/* AR / AP Aging */}
      {tab === "aging" && (
        <AgingReportView
          aging={agingKind === "ar_aging" ? arAging : apAging}
          asOfDate={asOfDate}
          onAsOfDateChange={setAsOfDate}
          partyLabel={agingKind === "ar_aging" ? "Customer" : "Supplier"}
          documentLabel={agingKind === "ar_aging" ? "Invoice" : "Bill"}
        />
      )}

      {/* 30/90/180-Day Cash Flow Forecast */}
      {tab === "cash_forecast" && (
        <CashFlowForecastPanel orgId={activeOrgId} asOfDate={asOfDate} />
      )}

      {/* Budget vs Actual Variance */}
      {tab === "budget_vs_actual" && <BudgetVsActualPanel orgId={activeOrgId} />}

      {/* Account Drill-Down Modal */}
      <Modal
        open={Boolean(drillDown)}
        onClose={() => setDrillDown(null)}
        ariaLabel="Account Ledger Drill-Down"
        closeAriaLabel="Close drill-down"
        icon={<FileText className="w-4 h-4" />}
        title={drillDown ? `${drillDown.code} — ${drillDown.name}` : ""}
        subtitle={
          drillDown
            ? `Posted General Ledger Transactions${
                drillDown.fromDate ? ` from ${drillDown.fromDate}` : ""
              }${drillDown.toDate ? ` through ${drillDown.toDate}` : ""}`
            : ""
        }
      >
        {loadingDrillDown ? (
          <div className="p-6 text-sm text-[var(--text-muted)]">Loading ledger entries...</div>
        ) : (
          <div className="overflow-x-auto">
            <Table>
            <Thead className="sticky top-0">
              <Tr>
                <Th>Date</Th>
                <Th>Journal #</Th>
                <Th>Description</Th>
                <Th align="right">Debit</Th>
                <Th align="right">Credit</Th>
              </Tr>
            </Thead>
            <Tbody>
              {drillDownEntries?.items.map((entry) => (
                <Tr key={entry.line_id} className="hover:bg-[var(--bg-hover)] transition-colors">
                  <Td className="font-mono text-xs text-[var(--text-muted)]">
                    {entry.posting_date}
                  </Td>
                  <Td className="font-mono text-xs text-brand-600 dark:text-brand-400 font-semibold">
                    {entry.journal_number}
                  </Td>
                  <Td className="text-[var(--text-primary)]">
                    <div>{entry.line_description || entry.journal_description}</div>
                    <div className="text-[11px] text-[var(--text-muted)]">
                      {entry.journal_description}
                    </div>
                  </Td>
                  <Td align="right" className="font-mono tabular-nums">
                    {entry.functional_debit}
                  </Td>
                  <Td align="right" className="font-mono tabular-nums">
                    {entry.functional_credit}
                  </Td>
                </Tr>
              ))}
              {drillDownEntries?.items.length === 0 && (
                <Tr>
                  <Td
                    colSpan={5}
                    align="center"
                    className="py-6 text-xs text-[var(--text-muted)]"
                  >
                    No posted ledger lines found for this account and period.
                  </Td>
                </Tr>
              )}
            </Tbody>
          </Table>
          </div>
        )}
      </Modal>
    </div>
  );
}
