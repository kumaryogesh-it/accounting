import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import {
  ArrowDownUp,
  BarChart3,
  CheckCircle2,
  Clock,
  Download,
  FileSpreadsheet,
  FileText,
  Scale,
  TrendingUp,
  X,
} from "lucide-react";
import { api } from "../services/api";
import { useOptionalActiveOrg } from "../hooks/useActiveOrg";
import { useAuth } from "../hooks/useAuth";
import { AgingReportView } from "../components/SubledgerViews";
import type { StatementAccountLine } from "../types/api";

type ReportTab = "profit_and_loss" | "balance_sheet" | "cash_flow" | "trial_balance" | "aging";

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
    <div className="bg-white rounded-xl border border-slate-200 overflow-hidden">
      <div className="px-5 py-3 bg-slate-50 border-b border-slate-200 flex items-center justify-between">
        <h3 className="text-sm font-semibold text-slate-800">{title}</h3>
        <span className="text-xs font-mono text-slate-500">{currencyCode}</span>
      </div>
      <table className="w-full text-sm text-left">
        <thead className="bg-slate-50/70 border-b border-slate-200 text-xs text-slate-500">
          <tr>
            <th className="px-4 py-2.5 font-medium">Code</th>
            <th className="px-4 py-2.5 font-medium">Account</th>
            <th className="px-4 py-2.5 font-medium text-right">Amount</th>
            {showComparative && (
              <>
                <th className="px-4 py-2.5 font-medium text-right">Comparative</th>
                <th className="px-4 py-2.5 font-medium text-right">Variance</th>
              </>
            )}
            {showRevenuePercent && (
              <th className="px-4 py-2.5 font-medium text-right">% of Revenue</th>
            )}
          </tr>
        </thead>
        <tbody className="divide-y divide-slate-100">
          {lines.map((line) => (
            <tr
              key={`${line.code}-${line.name}`}
              onClick={() => line.account_id && onDrillDown(line)}
              className={
                line.account_id
                  ? "hover:bg-blue-50/60 cursor-pointer transition-colors"
                  : "hover:bg-slate-50"
              }
            >
              <td className="px-4 py-2.5 font-mono text-xs text-slate-600">{line.code}</td>
              <td className="px-4 py-2.5 text-slate-900 font-medium">
                {line.name}
                {line.account_id && (
                  <span className="ml-2 text-[11px] font-normal text-blue-600">
                    Drill down
                  </span>
                )}
              </td>
              <td className="px-4 py-2.5 font-mono text-right text-slate-900">{line.amount}</td>
              {showComparative && (
                <>
                  <td className="px-4 py-2.5 font-mono text-right text-slate-500">
                    {line.comparative_amount ?? "—"}
                  </td>
                  <td className="px-4 py-2.5 font-mono text-right text-slate-600">
                    {line.variance ?? "—"}
                  </td>
                </>
              )}
              {showRevenuePercent && (
                <td className="px-4 py-2.5 font-mono text-right text-slate-500">
                  {line.percentage_of_revenue ? `${line.percentage_of_revenue}%` : "—"}
                </td>
              )}
            </tr>
          ))}
          {lines.length === 0 && (
            <tr>
              <td
                colSpan={3 + (showComparative ? 2 : 0) + (showRevenuePercent ? 1 : 0)}
                className="px-4 py-4 text-center text-xs text-slate-400"
              >
                No posted activity in this section for the selected period.
              </td>
            </tr>
          )}
        </tbody>
        <tfoot className="bg-slate-50 border-t border-slate-200 font-semibold text-slate-900">
          <tr>
            <td colSpan={2} className="px-4 py-2.5">
              {subtotalLabel}
            </td>
            <td className="px-4 py-2.5 font-mono text-right">
              {subtotalAmount} {currencyCode}
            </td>
            {showComparative && <td colSpan={2} />}
            {showRevenuePercent && <td />}
          </tr>
        </tfoot>
      </table>
    </div>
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
      <div className="p-8 bg-white rounded-xl border border-slate-200 text-sm text-slate-500">
        Select or create an active company to open Financial Reports.
      </div>
    );
  }

  const handleExport = async (format: "pdf" | "xlsx" | "csv" | "json") => {
    setExportError(null);
    setExportingFormat(format);
    const reportName = tab === "aging" ? agingKind : tab;
    try {
      await api.downloadReportExport(activeOrgId, {
        report: reportName,
        format,
        from_date: tab === "profit_and_loss" || tab === "cash_flow" ? fromDate : undefined,
        to_date: tab === "profit_and_loss" || tab === "cash_flow" ? toDate : undefined,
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
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-2xl font-bold text-slate-900">Financial Reports</h1>
          <p className="text-sm text-slate-500 mt-1">
            {activeOrg?.name} ({activeOrg?.functional_currency}) — Auditable financial statements
            generated from posted general ledger entries
          </p>
        </div>

        {canExportReports && (
          <div className="flex flex-wrap items-center gap-2">
            {(["pdf", "xlsx", "csv", "json"] as const).map((fmt) => (
              <button
                key={fmt}
                type="button"
                disabled={exportingFormat !== null}
                onClick={() => handleExport(fmt)}
                className="flex items-center gap-1.5 px-3 py-1.5 text-xs font-semibold rounded-lg border border-slate-300 bg-white text-slate-700 hover:bg-slate-50 disabled:opacity-50"
              >
                <Download className="w-3.5 h-3.5" />
                {exportingFormat === fmt ? `Exporting ${fmt.toUpperCase()}...` : fmt.toUpperCase()}
              </button>
            ))}
          </div>
        )}
      </div>

      {exportError && (
        <div className="p-3 rounded-lg bg-red-50 border border-red-200 text-xs text-red-700">
          {exportError}
        </div>
      )}

      {/* Statement Tabs */}
      <div className="flex flex-wrap gap-2 border-b border-slate-200">
        {(
          [
            { id: "profit_and_loss", label: "Profit & Loss", icon: TrendingUp },
            { id: "balance_sheet", label: "Balance Sheet", icon: Scale },
            { id: "cash_flow", label: "Cash Flow", icon: ArrowDownUp },
            { id: "trial_balance", label: "Trial Balance", icon: FileSpreadsheet },
            { id: "aging", label: "AR & AP Aging", icon: Clock },
          ] as const
        ).map((item) => {
          const Icon = item.icon;
          return (
            <button
              key={item.id}
              type="button"
              onClick={() => setTab(item.id)}
              className={`flex items-center gap-2 px-4 py-2.5 text-sm font-medium border-b-2 transition-colors ${
                tab === item.id
                  ? "border-blue-600 text-blue-600"
                  : "border-transparent text-slate-600 hover:text-slate-900"
              }`}
            >
              <Icon className="w-4 h-4" />
              {item.label}
            </button>
          );
        })}
      </div>

      {/* Filters Toolbar */}
      <div className="bg-white rounded-xl border border-slate-200 p-4 flex flex-wrap items-end gap-4">
        {(tab === "profit_and_loss" || tab === "cash_flow") && (
          <>
            <div>
              <label className="block text-xs font-medium text-slate-600 mb-1">From Date</label>
              <input
                type="date"
                value={fromDate}
                onChange={(e) => setFromDate(e.target.value)}
                className="px-3 py-1.5 bg-white border border-slate-300 rounded-lg text-sm"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-600 mb-1">To Date</label>
              <input
                type="date"
                value={toDate}
                onChange={(e) => setToDate(e.target.value)}
                className="px-3 py-1.5 bg-white border border-slate-300 rounded-lg text-sm"
              />
            </div>
          </>
        )}

        {tab === "profit_and_loss" && (
          <>
            <div>
              <label className="block text-xs font-medium text-slate-600 mb-1">
                Compare From (Optional)
              </label>
              <input
                type="date"
                value={compareFromDate}
                onChange={(e) => setCompareFromDate(e.target.value)}
                className="px-3 py-1.5 bg-white border border-slate-300 rounded-lg text-sm"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-600 mb-1">
                Compare To (Optional)
              </label>
              <input
                type="date"
                value={compareToDate}
                onChange={(e) => setCompareToDate(e.target.value)}
                className="px-3 py-1.5 bg-white border border-slate-300 rounded-lg text-sm"
              />
            </div>
          </>
        )}

        {(tab === "balance_sheet" || tab === "trial_balance") && (
          <div>
            <label className="block text-xs font-medium text-slate-600 mb-1">As Of Date</label>
            <input
              type="date"
              value={asOfDate}
              onChange={(e) => setAsOfDate(e.target.value)}
              className="px-3 py-1.5 bg-white border border-slate-300 rounded-lg text-sm"
            />
          </div>
        )}

        {tab === "balance_sheet" && (
          <div>
            <label className="block text-xs font-medium text-slate-600 mb-1">
              Comparative Date (Optional)
            </label>
            <input
              type="date"
              value={compareAsOfDate}
              onChange={(e) => setCompareAsOfDate(e.target.value)}
              className="px-3 py-1.5 bg-white border border-slate-300 rounded-lg text-sm"
            />
          </div>
        )}

        {tab === "cash_flow" && (
          <div>
            <label className="block text-xs font-medium text-slate-600 mb-1">Method</label>
            <select
              value={cashFlowMethod}
              onChange={(e) => setCashFlowMethod(e.target.value as "indirect" | "direct")}
              className="px-3 py-1.5 bg-white border border-slate-300 rounded-lg text-sm"
            >
              <option value="indirect">Indirect Method</option>
              <option value="direct">Direct Method</option>
            </select>
          </div>
        )}

        {tab === "aging" && (
          <div>
            <label className="block text-xs font-medium text-slate-600 mb-1">Subledger</label>
            <select
              value={agingKind}
              onChange={(e) => setAgingKind(e.target.value as "ar_aging" | "ap_aging")}
              className="px-3 py-1.5 bg-white border border-slate-300 rounded-lg text-sm"
            >
              <option value="ar_aging">Accounts Receivable Aging</option>
              <option value="ap_aging">Accounts Payable Aging</option>
            </select>
          </div>
        )}

        {tab !== "trial_balance" && tab !== "aging" && (
          <div>
            <label className="block text-xs font-medium text-slate-600 mb-1">
              Reporting Currency
            </label>
            <select
              value={reportingCurrency}
              onChange={(e) => setReportingCurrency(e.target.value)}
              className="px-3 py-1.5 bg-white border border-slate-300 rounded-lg text-sm"
            >
              <option value="">Functional ({activeOrg?.functional_currency ?? "USD"})</option>
              {currencies
                ?.filter((c) => c.code !== activeOrg?.functional_currency)
                .map((c) => (
                  <option key={c.code} value={c.code}>
                    {c.code} — {c.name}
                  </option>
                ))}
            </select>
          </div>
        )}
      </div>

      {/* Profit & Loss */}
      {tab === "profit_and_loss" && (
        <div className="space-y-6">
          {loadingPnl && <div className="text-sm text-slate-500">Generating Profit &amp; Loss...</div>}
          {pnl && (
            <>
              <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
                <div className="bg-white rounded-xl border border-slate-200 p-4">
                  <div className="text-xs text-slate-500">Total Revenue</div>
                  <div className="text-xl font-bold font-mono text-slate-900 mt-1">
                    {pnl.total_revenue} {pnl.currency_code}
                  </div>
                </div>
                <div className="bg-white rounded-xl border border-slate-200 p-4">
                  <div className="text-xs text-slate-500">Gross Profit</div>
                  <div className="text-xl font-bold font-mono text-slate-900 mt-1">
                    {pnl.gross_profit} {pnl.currency_code}
                  </div>
                  {pnl.gross_margin_percent && (
                    <div className="text-xs text-slate-500 mt-1">
                      Margin: {pnl.gross_margin_percent}%
                    </div>
                  )}
                </div>
                <div className="bg-white rounded-xl border border-slate-200 p-4">
                  <div className="text-xs text-slate-500">Operating Income</div>
                  <div className="text-xl font-bold font-mono text-slate-900 mt-1">
                    {pnl.operating_income} {pnl.currency_code}
                  </div>
                </div>
                <div className="bg-emerald-50 rounded-xl border border-emerald-200 p-4">
                  <div className="text-xs text-emerald-700 font-medium">Net Profit / (Loss)</div>
                  <div className="text-xl font-bold font-mono text-emerald-900 mt-1">
                    {pnl.net_profit} {pnl.currency_code}
                  </div>
                  {pnl.net_margin_percent && (
                    <div className="text-xs text-emerald-700 mt-1">
                      Net Margin: {pnl.net_margin_percent}%
                    </div>
                  )}
                </div>
              </div>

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
          {loadingBs && <div className="text-sm text-slate-500">Generating Balance Sheet...</div>}
          {balanceSheet && (
            <>
              <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
                <div className="bg-white rounded-xl border border-slate-200 p-4">
                  <div className="text-xs text-slate-500">Total Assets</div>
                  <div className="text-xl font-bold font-mono text-slate-900 mt-1">
                    {balanceSheet.total_assets} {balanceSheet.currency_code}
                  </div>
                </div>
                <div className="bg-white rounded-xl border border-slate-200 p-4">
                  <div className="text-xs text-slate-500">Total Liabilities</div>
                  <div className="text-xl font-bold font-mono text-slate-900 mt-1">
                    {balanceSheet.total_liabilities} {balanceSheet.currency_code}
                  </div>
                </div>
                <div className="bg-white rounded-xl border border-slate-200 p-4">
                  <div className="text-xs text-slate-500">Total Equity</div>
                  <div className="text-xl font-bold font-mono text-slate-900 mt-1">
                    {balanceSheet.total_equity} {balanceSheet.currency_code}
                  </div>
                </div>
                <div
                  className={`rounded-xl border p-4 ${
                    balanceSheet.is_balanced
                      ? "bg-emerald-50 border-emerald-200 text-emerald-900"
                      : "bg-red-50 border-red-200 text-red-900"
                  }`}
                >
                  <div className="flex items-center gap-1.5 text-xs font-medium">
                    <CheckCircle2 className="w-4 h-4" />
                    Accounting Equation
                  </div>
                  <div className="text-sm font-semibold mt-1">
                    {balanceSheet.is_balanced
                      ? "Assets = Liabilities + Equity"
                      : "Imbalance Detected"}
                  </div>
                  <div className="text-xs font-mono mt-0.5">
                    L+E: {balanceSheet.total_liabilities_and_equity} {balanceSheet.currency_code}
                  </div>
                </div>
              </div>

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
          {loadingCf && <div className="text-sm text-slate-500">Generating Cash Flow Statement...</div>}
          {cashFlow && (
            <>
              <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
                <div className="bg-white rounded-xl border border-slate-200 p-4">
                  <div className="text-xs text-slate-500">Operating Cash Flow</div>
                  <div className="text-xl font-bold font-mono text-slate-900 mt-1">
                    {cashFlow.net_cash_from_operating} {cashFlow.currency_code}
                  </div>
                </div>
                <div className="bg-white rounded-xl border border-slate-200 p-4">
                  <div className="text-xs text-slate-500">Investing Cash Flow</div>
                  <div className="text-xl font-bold font-mono text-slate-900 mt-1">
                    {cashFlow.net_cash_from_investing} {cashFlow.currency_code}
                  </div>
                </div>
                <div className="bg-white rounded-xl border border-slate-200 p-4">
                  <div className="text-xs text-slate-500">Financing Cash Flow</div>
                  <div className="text-xl font-bold font-mono text-slate-900 mt-1">
                    {cashFlow.net_cash_from_financing} {cashFlow.currency_code}
                  </div>
                </div>
                <div
                  className={`rounded-xl border p-4 ${
                    cashFlow.reconciles_to_cash
                      ? "bg-emerald-50 border-emerald-200 text-emerald-900"
                      : "bg-amber-50 border-amber-200 text-amber-900"
                  }`}
                >
                  <div className="text-xs font-medium">Closing Cash Balance</div>
                  <div className="text-xl font-bold font-mono mt-1">
                    {cashFlow.closing_cash_balance} {cashFlow.currency_code}
                  </div>
                  <div className="text-xs mt-1">
                    Opening {cashFlow.opening_cash_balance} + Net {cashFlow.net_change_in_cash}
                  </div>
                </div>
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
                <div key={sec.title} className="bg-white rounded-xl border border-slate-200 overflow-hidden">
                  <div className="px-5 py-3 bg-slate-50 border-b border-slate-200 flex items-center justify-between">
                    <h3 className="text-sm font-semibold text-slate-800">{sec.title}</h3>
                    <span className="text-xs uppercase text-slate-500">
                      {cashFlow.method} method
                    </span>
                  </div>
                  <table className="w-full text-sm text-left">
                    <tbody className="divide-y divide-slate-100">
                      {sec.lines.map((line, idx) => (
                        <tr key={`${line.label}-${idx}`} className="hover:bg-slate-50">
                          <td className="px-4 py-2.5 text-slate-800">
                            {line.account_code && (
                              <span className="font-mono text-xs text-slate-500 mr-2">
                                {line.account_code}
                              </span>
                            )}
                            {line.label}
                          </td>
                          <td className="px-4 py-2.5 font-mono text-right text-slate-900">
                            {line.amount}
                          </td>
                        </tr>
                      ))}
                      {sec.lines.length === 0 && (
                        <tr>
                          <td colSpan={2} className="px-4 py-4 text-center text-xs text-slate-400">
                            No cash movements in this section.
                          </td>
                        </tr>
                      )}
                    </tbody>
                    <tfoot className="bg-slate-50 border-t border-slate-200 font-semibold text-slate-900">
                      <tr>
                        <td className="px-4 py-2.5">{sec.totalLabel}</td>
                        <td className="px-4 py-2.5 font-mono text-right">
                          {sec.total} {cashFlow.currency_code}
                        </td>
                      </tr>
                    </tfoot>
                  </table>
                </div>
              ))}
            </>
          )}
        </div>
      )}

      {/* Trial Balance */}
      {tab === "trial_balance" && (
        <div className="bg-white rounded-xl border border-slate-200 overflow-hidden">
          <div className="px-5 py-3 bg-slate-50 border-b border-slate-200 flex items-center justify-between">
            <div className="flex items-center gap-2 text-sm font-semibold text-slate-800">
              <BarChart3 className="w-4 h-4 text-blue-600" />
              Trial Balance (Posted GL)
            </div>
            {trialBalance && (
              <span
                className={`text-xs font-semibold px-2.5 py-0.5 rounded-full ${
                  trialBalance.is_balanced
                    ? "bg-emerald-100 text-emerald-800"
                    : "bg-red-100 text-red-800"
                }`}
              >
                {trialBalance.is_balanced ? "Balanced (Dr = Cr)" : "Out of Balance"}
              </span>
            )}
          </div>
          {loadingTb ? (
            <div className="p-6 text-sm text-slate-500">Loading Trial Balance...</div>
          ) : (
            <table className="w-full text-sm text-left">
              <thead className="bg-slate-50 border-b border-slate-200 text-xs text-slate-500">
                <tr>
                  <th className="px-4 py-2.5 font-medium">Code</th>
                  <th className="px-4 py-2.5 font-medium">Account</th>
                  <th className="px-4 py-2.5 font-medium">Type</th>
                  <th className="px-4 py-2.5 font-medium text-right">Total Debits</th>
                  <th className="px-4 py-2.5 font-medium text-right">Total Credits</th>
                  <th className="px-4 py-2.5 font-medium text-right">Ending Debit</th>
                  <th className="px-4 py-2.5 font-medium text-right">Ending Credit</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100">
                {trialBalance?.lines.map((line) => (
                  <tr
                    key={line.account_id}
                    onClick={() =>
                      setDrillDown({
                        accountId: line.account_id,
                        code: line.code,
                        name: line.name,
                        toDate: asOfDate || undefined,
                      })
                    }
                    className="hover:bg-blue-50/60 cursor-pointer"
                  >
                    <td className="px-4 py-2.5 font-mono text-xs text-slate-600">{line.code}</td>
                    <td className="px-4 py-2.5 font-medium text-slate-900">{line.name}</td>
                    <td className="px-4 py-2.5 text-xs uppercase text-slate-500">
                      {line.account_type}
                    </td>
                    <td className="px-4 py-2.5 font-mono text-right">{line.debit_total}</td>
                    <td className="px-4 py-2.5 font-mono text-right">{line.credit_total}</td>
                    <td className="px-4 py-2.5 font-mono text-right font-medium">
                      {line.ending_debit}
                    </td>
                    <td className="px-4 py-2.5 font-mono text-right font-medium">
                      {line.ending_credit}
                    </td>
                  </tr>
                ))}
              </tbody>
              {trialBalance && (
                <tfoot className="bg-slate-50 border-t border-slate-200 font-semibold text-slate-900">
                  <tr>
                    <td colSpan={3} className="px-4 py-2.5">
                      Totals
                    </td>
                    <td className="px-4 py-2.5 font-mono text-right">
                      {trialBalance.total_debits}
                    </td>
                    <td className="px-4 py-2.5 font-mono text-right">
                      {trialBalance.total_credits}
                    </td>
                    <td className="px-4 py-2.5 font-mono text-right">
                      {trialBalance.total_ending_debits}
                    </td>
                    <td className="px-4 py-2.5 font-mono text-right">
                      {trialBalance.total_ending_credits}
                    </td>
                  </tr>
                </tfoot>
              )}
            </table>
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

      {/* Account Drill-Down Modal */}
      {drillDown && (
        <div
          className="fixed inset-0 z-50 bg-slate-900/40 flex items-center justify-center p-4"
          role="dialog"
          aria-label="Account Ledger Drill-Down"
        >
          <div className="bg-white rounded-2xl border border-slate-200 shadow-xl w-full max-w-4xl max-h-[80vh] flex flex-col overflow-hidden">
            <div className="px-6 py-4 bg-slate-50 border-b border-slate-200 flex items-center justify-between">
              <div className="flex items-center gap-2">
                <FileText className="w-5 h-5 text-blue-600" />
                <div>
                  <h2 className="text-base font-bold text-slate-900">
                    {drillDown.code} — {drillDown.name}
                  </h2>
                  <p className="text-xs text-slate-500">
                    Posted General Ledger Transactions
                    {drillDown.fromDate ? ` from ${drillDown.fromDate}` : ""}
                    {drillDown.toDate ? ` through ${drillDown.toDate}` : ""}
                  </p>
                </div>
              </div>
              <button
                type="button"
                onClick={() => setDrillDown(null)}
                aria-label="Close drill-down"
                className="p-1.5 rounded-lg text-slate-500 hover:bg-slate-200"
              >
                <X className="w-5 h-5" />
              </button>
            </div>
            <div className="overflow-auto flex-1">
              {loadingDrillDown ? (
                <div className="p-6 text-sm text-slate-500">Loading ledger entries...</div>
              ) : (
                <table className="w-full text-sm text-left">
                  <thead className="bg-slate-50 border-b border-slate-200 text-xs text-slate-500 sticky top-0">
                    <tr>
                      <th className="px-4 py-2.5 font-medium">Date</th>
                      <th className="px-4 py-2.5 font-medium">Journal #</th>
                      <th className="px-4 py-2.5 font-medium">Description</th>
                      <th className="px-4 py-2.5 font-medium text-right">Debit</th>
                      <th className="px-4 py-2.5 font-medium text-right">Credit</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-100">
                    {drillDownEntries?.items.map((entry) => (
                      <tr key={entry.line_id} className="hover:bg-slate-50">
                        <td className="px-4 py-2.5 font-mono text-xs text-slate-600">
                          {entry.posting_date}
                        </td>
                        <td className="px-4 py-2.5 font-mono text-xs text-blue-700 font-semibold">
                          {entry.journal_number}
                        </td>
                        <td className="px-4 py-2.5 text-slate-800">
                          <div>{entry.line_description || entry.journal_description}</div>
                          <div className="text-[11px] text-slate-400">
                            {entry.journal_description}
                          </div>
                        </td>
                        <td className="px-4 py-2.5 font-mono text-right">{entry.functional_debit}</td>
                        <td className="px-4 py-2.5 font-mono text-right">
                          {entry.functional_credit}
                        </td>
                      </tr>
                    ))}
                    {drillDownEntries?.items.length === 0 && (
                      <tr>
                        <td colSpan={5} className="px-4 py-6 text-center text-xs text-slate-400">
                          No posted ledger lines found for this account and period.
                        </td>
                      </tr>
                    )}
                  </tbody>
                </table>
              )}
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
