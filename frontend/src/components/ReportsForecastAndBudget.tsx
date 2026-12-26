import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Plus, TrendingUp } from "lucide-react";
import { api, ApiError } from "../services/api";
import { useAuth } from "../hooks/useAuth";
import {
  Alert,
  Badge,
  Button,
  Card,
  CardBody,
  CardHeader,
  DataTable,
  Field,
  FinancialBarChart,
  Input,
  Modal,
  Select,
  StatCard,
} from "./ui";
import type { BudgetVarianceRow } from "../types/api";

export function BudgetVsActualPanel({ orgId }: { orgId: string }) {
  const { hasPermission } = useAuth();
  const queryClient = useQueryClient();

  const [selectedBudgetId, setSelectedBudgetId] = useState("");
  const [throughMonth, setThroughMonth] = useState(12);
  const [showCreate, setShowCreate] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const [budgetName, setBudgetName] = useState("FY2027 Operating Plan");
  const [fiscalYear, setFiscalYear] = useState("2026");
  const [revAcctId, setRevAcctId] = useState("");
  const [revAmt, setRevAmt] = useState("10000.00");
  const [expAcctId, setExpAcctId] = useState("");
  const [expAmt, setExpAmt] = useState("4000.00");
  const [monthIdx, setMonthIdx] = useState("12");

  const { data: budgets } = useQuery({
    queryKey: ["budgets", orgId],
    queryFn: () => api.listBudgets(orgId),
    enabled: Boolean(orgId) && hasPermission("budget:read"),
  });

  const activeBudgetId = selectedBudgetId || budgets?.[0]?.id || "";

  const { data: report, isLoading } = useQuery({
    queryKey: ["budget-vs-actual", orgId, activeBudgetId, throughMonth],
    queryFn: () => api.getBudgetVsActual(orgId, activeBudgetId, throughMonth),
    enabled: Boolean(orgId && activeBudgetId) && hasPermission("budget:read"),
  });

  const { data: accounts } = useQuery({
    queryKey: ["accounts", orgId],
    queryFn: () => api.listAccounts(orgId, { per_page: 200 }),
    enabled: Boolean(orgId),
  });

  const revAccounts = (accounts?.items ?? []).filter(
    (a) => a.is_active && (a.account_type === "revenue" || a.account_type === "other_income")
  );
  const expAccounts = (accounts?.items ?? []).filter(
    (a) => a.is_active && (a.account_type === "expenses" || a.account_type === "cost_of_goods_sold")
  );

  const createMut = useMutation({
    mutationFn: () => {
      const m = Math.max(1, Math.min(12, Number(monthIdx) || 12));
      const lines = [];
      if (revAcctId || revAccounts[0]?.id) {
        lines.push({
          account_id: revAcctId || revAccounts[0].id,
          month_index: m,
          budget_amount: revAmt,
        });
      }
      if (expAcctId || expAccounts[0]?.id) {
        lines.push({
          account_id: expAcctId || expAccounts[0].id,
          month_index: m,
          budget_amount: expAmt,
        });
      }
      return api.createBudget(orgId, {
        name: budgetName.trim(),
        fiscal_year: Number(fiscalYear) || 2026,
        lines,
      });
    },
    onSuccess: (res) => {
      queryClient.invalidateQueries({ queryKey: ["budgets", orgId] });
      setSelectedBudgetId(res.budget.id);
      setShowCreate(false);
      setNotice(`Budget '${res.budget.name}' created.`);
      setErrorMsg(null);
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Failed to create budget"),
  });

  return (
    <div className="space-y-4">
      {notice && (
        <Alert tone="success" action={<Button size="sm" variant="ghost" onClick={() => setNotice(null)}>Dismiss</Button>}>
          {notice}
        </Alert>
      )}
      {errorMsg && (
        <Alert tone="error" action={<Button size="sm" variant="ghost" onClick={() => setErrorMsg(null)}>Dismiss</Button>}>
          {errorMsg}
        </Alert>
      )}

      <Card>
        <CardBody className="flex flex-wrap items-end justify-between gap-4 py-3.5">
          <div className="flex flex-wrap items-end gap-3">
            <Field label="Budget Plan">
              <Select
                value={activeBudgetId}
                onChange={(e) => setSelectedBudgetId(e.target.value)}
              >
                <option value="">Select budget...</option>
                {(budgets ?? []).map((b) => (
                  <option key={b.id} value={b.id}>
                    {b.name} (FY {b.fiscal_year})
                  </option>
                ))}
              </Select>
            </Field>
            <Field label="YTD Through Month">
              <Select
                value={String(throughMonth)}
                onChange={(e) => setThroughMonth(Number(e.target.value))}
              >
                {Array.from({ length: 12 }, (_, idx) => idx + 1).map((m) => (
                  <option key={m} value={m}>
                    Month {m}
                  </option>
                ))}
              </Select>
            </Field>
          </div>
          {hasPermission("budget:manage") && (
            <Button size="sm" icon={<Plus className="w-3.5 h-3.5" />} onClick={() => setShowCreate(true)}>
              New Budget
            </Button>
          )}
        </CardBody>
      </Card>

      {report && (
        <>
          <div className="grid grid-cols-2 md:grid-cols-4 gap-3">
            <StatCard
              label="Budget Revenue"
              value={`${report.total_budget_revenue} ${report.currency_code}`}
            />
            <StatCard
              label="Actual Revenue"
              tone="success"
              value={`${report.total_actual_revenue} ${report.currency_code}`}
            />
            <StatCard
              label="Budget Expense"
              value={`${report.total_budget_expense} ${report.currency_code}`}
            />
            <StatCard
              label="Actual Expense"
              tone="warning"
              value={`${report.total_actual_expense} ${report.currency_code}`}
            />
          </div>

          <Card>
            <CardHeader
              title={`Budget vs. Actual — ${report.budget_name}`}
              subtitle={`FY ${report.fiscal_year} through Month ${report.through_month} (${report.currency_code})`}
            />
            <CardBody>
              <DataTable<BudgetVarianceRow>
                loading={isLoading}
                data={report.rows}
                rowKey={(r) => r.account_id}
                emptyTitle="No budget or P&L lines in this period"
                columns={[
                  {
                    key: "code",
                    header: "Code",
                    render: (r) => <span className="font-mono text-xs">{r.account_code}</span>,
                  },
                  { key: "name", header: "Account", render: (r) => r.account_name },
                  { key: "type", header: "Type", render: (r) => r.account_type },
                  {
                    key: "budget",
                    header: "Budget YTD",
                    align: "right",
                    render: (r) => <span className="font-mono">{r.budget_amount}</span>,
                  },
                  {
                    key: "actual",
                    header: "Actual YTD",
                    align: "right",
                    render: (r) => <span className="font-mono font-semibold">{r.actual_amount}</span>,
                  },
                  {
                    key: "var",
                    header: "Variance",
                    align: "right",
                    render: (r) => (
                      <Badge variant={r.favorable ? "success" : "danger"}>
                        {r.variance_amount}
                        {r.variance_percent ? ` (${r.variance_percent}%)` : ""}
                      </Badge>
                    ),
                  },
                ]}
              />
            </CardBody>
          </Card>
        </>
      )}

      <Modal open={showCreate} onClose={() => setShowCreate(false)} title="Create Fiscal Budget" maxWidth="max-w-2xl">
        <div className="space-y-4">
          <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
            <Field label="Budget Name" className="md:col-span-2">
              <Input value={budgetName} onChange={(e) => setBudgetName(e.target.value)} />
            </Field>
            <Field label="Fiscal Year">
              <Input type="number" value={fiscalYear} onChange={(e) => setFiscalYear(e.target.value)} />
            </Field>
          </div>
          <Field label="Month Target (1-12)">
            <Input type="number" min={1} max={12} value={monthIdx} onChange={(e) => setMonthIdx(e.target.value)} />
          </Field>
          <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
            <Field label="Revenue Account Target">
              <Select value={revAcctId || revAccounts[0]?.id || ""} onChange={(e) => setRevAcctId(e.target.value)}>
                {revAccounts.map((a) => (
                  <option key={a.id} value={a.id}>{a.code} — {a.name}</option>
                ))}
              </Select>
            </Field>
            <Field label="Budget Revenue Amount">
              <Input type="number" step="0.01" value={revAmt} onChange={(e) => setRevAmt(e.target.value)} />
            </Field>
          </div>
          <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
            <Field label="Expense Account Target">
              <Select value={expAcctId || expAccounts[0]?.id || ""} onChange={(e) => setExpAcctId(e.target.value)}>
                {expAccounts.map((a) => (
                  <option key={a.id} value={a.id}>{a.code} — {a.name}</option>
                ))}
              </Select>
            </Field>
            <Field label="Budget Expense Amount">
              <Input type="number" step="0.01" value={expAmt} onChange={(e) => setExpAmt(e.target.value)} />
            </Field>
          </div>
          <div className="flex justify-end gap-2 pt-2 border-t border-[var(--border-subtle)]">
            <Button variant="ghost" onClick={() => setShowCreate(false)}>Cancel</Button>
            <Button onClick={() => createMut.mutate()} loading={createMut.isPending} disabled={!budgetName.trim()}>
              Save Budget
            </Button>
          </div>
        </div>
      </Modal>
    </div>
  );
}

export function CashFlowForecastPanel({
  orgId,
  asOfDate,
}: {
  orgId: string;
  asOfDate: string;
}) {
  const { hasPermission } = useAuth();
  const { data: forecast, isLoading } = useQuery({
    queryKey: ["report-cash-forecast", orgId, asOfDate],
    queryFn: () => api.getCashFlowForecast(orgId, asOfDate || undefined),
    enabled: Boolean(orgId) && hasPermission("report:read"),
  });

  if (isLoading) {
    return (
      <Card>
        <CardBody className="text-sm text-[var(--text-muted)]">
          Calculating 30 / 90 / 180-day cash flow runway forecast...
        </CardBody>
      </Card>
    );
  }
  if (!forecast) return null;

  const h30 = forecast.horizons[0];
  const h90 = forecast.horizons[1];
  const h180 = forecast.horizons[2];

  return (
    <div className="space-y-4">
      <div className="grid grid-cols-2 md:grid-cols-4 gap-3">
        <StatCard
          label={`Liquid Cash (${forecast.as_of_date})`}
          value={`${forecast.current_cash_balance} ${forecast.currency_code}`}
        />
        {h30 && (
          <StatCard
            label="30-Day Ending Cash"
            tone={Number(h30.projected_ending_cash) >= 0 ? "success" : "danger"}
            value={`${h30.projected_ending_cash} ${forecast.currency_code}`}
          />
        )}
        {h90 && (
          <StatCard
            label="90-Day Ending Cash"
            tone={Number(h90.projected_ending_cash) >= 0 ? "success" : "danger"}
            value={`${h90.projected_ending_cash} ${forecast.currency_code}`}
          />
        )}
        {h180 && (
          <StatCard
            label="180-Day Ending Cash"
            tone={Number(h180.projected_ending_cash) >= 0 ? "success" : "danger"}
            value={`${h180.projected_ending_cash} ${forecast.currency_code}`}
          />
        )}
      </div>

      <Card>
        <CardHeader
          title="30 / 90 / 180-Day Cash Flow Runway Forecast"
          subtitle="Projects expected cash inflows & outflows from open AR/AP invoices/bills and active recurring schedules"
          icon={<TrendingUp className="w-4 h-4" />}
        />
        <CardBody className="space-y-5">
          <FinancialBarChart
            currencyCode={forecast.currency_code}
            primaryLabel="Projected Inflows"
            secondaryLabel="Projected Outflows"
            data={forecast.horizons.map((h) => ({
              label: h.label,
              primary: Number(h.total_inflows),
              secondary: Number(h.total_outflows),
            }))}
          />
          <DataTable
            data={forecast.horizons}
            rowKey={(h) => String(h.horizon_days)}
            hideToolbar
            columns={[
              { key: "horizon", header: "Horizon", render: (h) => <span className="font-semibold">{h.label}</span> },
              { key: "end", header: "Through", render: (h) => <span className="font-mono text-xs">{h.end_date}</span> },
              { key: "ar", header: "Open AR", align: "right", render: (h) => <span className="font-mono">{h.expected_ar_inflows}</span> },
              { key: "rin", header: "Recurring In", align: "right", render: (h) => <span className="font-mono">{h.expected_recurring_inflows}</span> },
              { key: "ap", header: "Open AP", align: "right", render: (h) => <span className="font-mono">{h.expected_ap_outflows}</span> },
              { key: "rout", header: "Recurring Out", align: "right", render: (h) => <span className="font-mono">{h.expected_recurring_outflows}</span> },
              {
                key: "net",
                header: "Net Flow",
                align: "right",
                render: (h) => (
                  <Badge variant={Number(h.net_cash_flow) >= 0 ? "success" : "danger"}>
                    {h.net_cash_flow}
                  </Badge>
                ),
              },
              {
                key: "endcash",
                header: "Projected Cash",
                align: "right",
                render: (h) => <span className="font-mono font-semibold">{h.projected_ending_cash}</span>,
              },
            ]}
          />
        </CardBody>
      </Card>
    </div>
  );
}
