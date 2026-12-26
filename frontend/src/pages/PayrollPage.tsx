import { useMemo, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Briefcase,
  CheckCircle2,
  DollarSign,
  Eye,
  Plus,
  Send,
  Users,
  XCircle,
} from "lucide-react";
import { api, ApiError } from "../services/api";
import { useOptionalActiveOrg } from "../hooks/useActiveOrg";
import { useAuth } from "../hooks/useAuth";
import type { Employee, PayrollRun } from "../types/api";
import {
  Alert,
  Badge,
  Button,
  Card,
  CardBody,
  CardHeader,
  DataTable,
  EmptyState,
  Field,
  Input,
  Modal,
  PageHeader,
  Select,
  StatCard,
  Tabs,
  statusBadgeVariant,
  type ColumnDef,
} from "../components/ui";

type PayrollTab = "runs" | "employees";

function fmtMoney(val: string | number | null | undefined, ccy = "USD") {
  const num = Number(val ?? 0);
  if (Number.isNaN(num)) return `${ccy} 0.00`;
  return `${ccy} ${num.toLocaleString(undefined, {
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  })}`;
}

export function PayrollPage() {
  const activeOrgCtx = useOptionalActiveOrg();
  const activeOrg = activeOrgCtx?.activeOrg ?? null;
  const activeOrgId = activeOrgCtx?.activeOrgId ?? null;
  const { hasPermission } = useAuth();
  const queryClient = useQueryClient();

  const canManage = hasPermission("payroll:manage");
  const canApprove = hasPermission("payroll:approve");
  const canPay = hasPermission("payroll:pay");

  const [tab, setTab] = useState<PayrollTab>("runs");
  const [notice, setNotice] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [selectedRunId, setSelectedRunId] = useState<string | null>(null);

  // Employee modal
  const [showNewEmp, setShowNewEmp] = useState(false);
  const [empCode, setEmpCode] = useState("");
  const [empName, setEmpName] = useState("");
  const [empEmail, setEmpEmail] = useState("");
  const [empDept, setEmpDept] = useState("Operations");
  const [empTitle, setEmpTitle] = useState("Financial Analyst");
  const [empFreq, setEmpFreq] = useState("monthly");
  const [empSalary, setEmpSalary] = useState("8500.00");
  const [empTaxPct, setEmpTaxPct] = useState("20.0");
  const [empDeduction, setEmpDeduction] = useState("200.00");
  const [empErTaxPct, setEmpErTaxPct] = useState("7.65");

  // Payroll run modal
  const [showNewRun, setShowNewRun] = useState(false);
  const [periodStart, setPeriodStart] = useState("2026-12-01");
  const [periodEnd, setPeriodEnd] = useState("2026-12-31");
  const [payDate, setPayDate] = useState("2026-12-31");
  const [runFreq, setRunFreq] = useState("");
  const [runNotes, setRunNotes] = useState("Monthly Regular Payroll");

  const { data: employees = [], isLoading: empLoading } = useQuery({
    queryKey: ["payroll-employees", activeOrgId],
    queryFn: () => api.listEmployees(activeOrgId!),
    enabled: Boolean(activeOrgId),
  });

  const { data: runs = [], isLoading: runsLoading } = useQuery({
    queryKey: ["payroll-runs", activeOrgId],
    queryFn: () => api.listPayrollRuns(activeOrgId!),
    enabled: Boolean(activeOrgId),
  });

  const { data: runDetail } = useQuery({
    queryKey: ["payroll-run-detail", activeOrgId, selectedRunId],
    queryFn: () => api.getPayrollRun(activeOrgId!, selectedRunId!),
    enabled: Boolean(activeOrgId && selectedRunId),
  });

  const ccy = activeOrg?.functional_currency ?? "USD";

  const stats = useMemo(() => {
    const activeEmps = employees.filter((e) => e.status === "active");
    const totalBase = activeEmps.reduce((sum, e) => sum + Number(e.base_salary), 0);
    const totalNetRuns = runs
      .filter((r) => r.status !== "cancelled")
      .reduce((sum, r) => sum + Number(r.total_net), 0);
    const paidCount = runs.filter((r) => r.status === "paid").length;
    return {
      activeCount: activeEmps.length,
      monthlyBase: totalBase,
      totalNetRuns,
      paidCount,
    };
  }, [employees, runs]);

  const invalidatePayroll = () => {
    queryClient.invalidateQueries({ queryKey: ["payroll-employees", activeOrgId] });
    queryClient.invalidateQueries({ queryKey: ["payroll-runs", activeOrgId] });
    if (selectedRunId) {
      queryClient.invalidateQueries({ queryKey: ["payroll-run-detail", activeOrgId, selectedRunId] });
    }
  };

  const createEmpMut = useMutation({
    mutationFn: () =>
      api.createEmployee(activeOrgId!, {
        employee_code: empCode.trim(),
        full_name: empName.trim(),
        email: empEmail.trim() || undefined,
        department: empDept.trim() || undefined,
        job_title: empTitle.trim() || undefined,
        pay_frequency: empFreq,
        base_salary: empSalary,
        tax_rate_percent: empTaxPct,
        deduction_amount: empDeduction,
        employer_tax_rate_percent: empErTaxPct,
      }),
    onSuccess: (created) => {
      setShowNewEmp(false);
      setEmpCode("");
      setEmpName("");
      setEmpEmail("");
      setErrorMsg(null);
      setNotice(`Added employee ${created.employee_code} (${created.full_name}).`);
      invalidatePayroll();
    },
    onError: (e: unknown) => {
      setErrorMsg(e instanceof ApiError ? e.message : "Failed to create employee.");
    },
  });

  const createRunMut = useMutation({
    mutationFn: () =>
      api.createPayrollRun(activeOrgId!, {
        period_start: periodStart,
        period_end: periodEnd,
        pay_date: payDate,
        pay_frequency: runFreq || undefined,
        notes: runNotes.trim() || undefined,
      }),
    onSuccess: (created) => {
      setShowNewRun(false);
      setSelectedRunId(created.id);
      setErrorMsg(null);
      setNotice(
        `Created draft payroll run ${created.run_number} (${created.lines.length} employees).`
      );
      invalidatePayroll();
    },
    onError: (e: unknown) => {
      setErrorMsg(e instanceof ApiError ? e.message : "Failed to create payroll run.");
    },
  });

  const approveRunMut = useMutation({
    mutationFn: (runId: string) => api.approvePayrollRun(activeOrgId!, runId),
    onSuccess: (res) => {
      setErrorMsg(null);
      setNotice(
        `Approved ${res.run_number} and posted accrual GL entry (${res.accrual_journal_entry_id?.slice(0, 8)}).`
      );
      invalidatePayroll();
    },
    onError: (e: unknown) => {
      setErrorMsg(e instanceof ApiError ? e.message : "Failed to approve payroll run.");
    },
  });

  const payRunMut = useMutation({
    mutationFn: (runId: string) => api.payPayrollRun(activeOrgId!, runId, {}),
    onSuccess: (res) => {
      setErrorMsg(null);
      setNotice(
        `Paid ${res.run_number} and posted cash disbursement GL entry (${res.payment_journal_entry_id?.slice(0, 8)}).`
      );
      invalidatePayroll();
    },
    onError: (e: unknown) => {
      setErrorMsg(e instanceof ApiError ? e.message : "Failed to pay payroll run.");
    },
  });

  const cancelRunMut = useMutation({
    mutationFn: (runId: string) => api.cancelPayrollRun(activeOrgId!, runId),
    onSuccess: (res) => {
      setErrorMsg(null);
      setNotice(`Cancelled payroll run ${res.run_number}.`);
      invalidatePayroll();
    },
    onError: (e: unknown) => {
      setErrorMsg(e instanceof ApiError ? e.message : "Failed to cancel payroll run.");
    },
  });

  const runColumns: ColumnDef<PayrollRun>[] = [
    {
      key: "number",
      header: "Run #",
      sortValue: (r) => r.run_number,
      render: (r) => (
        <div>
          <div className="font-mono text-xs font-semibold text-[var(--text-primary)]">
            {r.run_number}
          </div>
          <div className="text-xs text-[var(--text-muted)]">
            {r.period_start} to {r.period_end}
          </div>
        </div>
      ),
    },
    {
      key: "status",
      header: "Status",
      sortValue: (r) => r.status,
      render: (r) => (
        <Badge variant={statusBadgeVariant(r.status)} dot>
          {r.status}
        </Badge>
      ),
    },
    {
      key: "gross",
      header: "Gross Pay",
      align: "right",
      sortValue: (r) => Number(r.total_gross),
      render: (r) => (
        <span className="font-mono tabular-nums text-[var(--text-primary)]">
          {fmtMoney(r.total_gross, r.currency_code)}
        </span>
      ),
    },
    {
      key: "taxes",
      header: "Withheld + Ded.",
      align: "right",
      render: (r) => (
        <span className="font-mono tabular-nums text-[var(--text-secondary)]">
          {fmtMoney(Number(r.total_employee_taxes) + Number(r.total_deductions), r.currency_code)}
        </span>
      ),
    },
    {
      key: "net",
      header: "Net Pay",
      align: "right",
      sortValue: (r) => Number(r.total_net),
      render: (r) => (
        <span className="font-mono tabular-nums font-semibold text-[var(--text-primary)]">
          {fmtMoney(r.total_net, r.currency_code)}
        </span>
      ),
    },
    {
      key: "employer_tax",
      header: "Employer Tax",
      align: "right",
      render: (r) => (
        <span className="font-mono tabular-nums text-[var(--text-muted)]">
          {fmtMoney(r.total_employer_taxes, r.currency_code)}
        </span>
      ),
    },
    {
      key: "actions",
      header: "",
      align: "right",
      render: (r) => (
        <div className="inline-flex items-center gap-1.5">
          <Button
            size="sm"
            variant="ghost"
            icon={<Eye className="w-3.5 h-3.5" />}
            onClick={() => setSelectedRunId(r.id)}
          >
            View
          </Button>
          {r.status === "draft" && canApprove && (
            <Button
              size="sm"
              variant="secondary"
              icon={<CheckCircle2 className="w-3.5 h-3.5" />}
              loading={approveRunMut.isPending}
              onClick={() => approveRunMut.mutate(r.id)}
            >
              Approve
            </Button>
          )}
          {r.status === "approved" && canPay && (
            <Button
              size="sm"
              variant="primary"
              icon={<Send className="w-3.5 h-3.5" />}
              loading={payRunMut.isPending}
              onClick={() => payRunMut.mutate(r.id)}
            >
              Disburse
            </Button>
          )}
        </div>
      ),
    },
  ];

  const employeeColumns: ColumnDef<Employee>[] = [
    {
      key: "name",
      header: "Employee",
      sortValue: (e) => e.full_name,
      render: (e) => (
        <div>
          <div className="font-mono text-xs font-semibold text-[var(--text-primary)]">
            {e.employee_code}
          </div>
          <div className="text-sm font-medium text-[var(--text-primary)]">{e.full_name}</div>
          {e.email && <div className="text-xs text-[var(--text-muted)]">{e.email}</div>}
        </div>
      ),
    },
    {
      key: "role",
      header: "Department / Title",
      render: (e) => (
        <div>
          <div className="text-sm text-[var(--text-primary)]">{e.job_title}</div>
          <div className="text-xs text-[var(--text-muted)]">
            {e.department} · {e.pay_frequency}
          </div>
        </div>
      ),
    },
    {
      key: "salary",
      header: "Base Salary",
      align: "right",
      sortValue: (e) => Number(e.base_salary),
      render: (e) => (
        <span className="font-mono tabular-nums font-medium text-[var(--text-primary)]">
          {fmtMoney(e.base_salary, e.currency_code)}
        </span>
      ),
    },
    {
      key: "rates",
      header: "Tax / Ded. / ER%",
      align: "right",
      render: (e) => (
        <span className="font-mono text-xs text-[var(--text-secondary)]">
          {e.tax_rate_percent}% · {fmtMoney(e.deduction_amount, e.currency_code)} ·{" "}
          {e.employer_tax_rate_percent}%
        </span>
      ),
    },
    {
      key: "status",
      header: "Status",
      sortValue: (e) => e.status,
      render: (e) => (
        <Badge variant={statusBadgeVariant(e.status)} dot>
          {e.status}
        </Badge>
      ),
    },
  ];

  if (!activeOrgId) {
    return (
      <EmptyState
        icon={<Briefcase className="w-6 h-6" />}
        title="No organization selected"
        description="Select or create an organization in the top bar to manage payroll."
      />
    );
  }

  return (
    <div className="space-y-6">
      <PageHeader
        title="Global Payroll & Compensation"
        subtitle={`Employee directory, gross-to-net calculations, and automated GL accrual & cash disbursements for ${
          activeOrg?.name ?? "selected entity"
        }.`}
        badge={<Badge variant="brand">{ccy}</Badge>}
        actions={
          <>
            {canManage && (
              <Button
                variant="secondary"
                size="sm"
                icon={<Plus className="w-4 h-4" />}
                onClick={() => setShowNewEmp(true)}
              >
                Add Employee
              </Button>
            )}
            {canManage && (
              <Button
                variant="primary"
                size="sm"
                icon={<Plus className="w-4 h-4" />}
                onClick={() => setShowNewRun(true)}
              >
                New Payroll Run
              </Button>
            )}
          </>
        }
      />

      {notice && (
        <Alert
          tone="success"
          action={
            <button type="button" onClick={() => setNotice(null)} className="text-xs underline">
              Dismiss
            </button>
          }
        >
          {notice}
        </Alert>
      )}
      {errorMsg && (
        <Alert
          tone="error"
          action={
            <button type="button" onClick={() => setErrorMsg(null)} className="text-xs underline">
              Dismiss
            </button>
          }
        >
          {errorMsg}
        </Alert>
      )}

      <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
        <StatCard
          label="Active Employees"
          value={stats.activeCount}
          icon={<Users className="w-4 h-4" />}
          tone="brand"
          hint="On active payroll roster"
        />
        <StatCard
          label="Base Payroll Commitment"
          value={fmtMoney(stats.monthlyBase, ccy)}
          icon={<DollarSign className="w-4 h-4" />}
          hint="Scheduled base salaries"
        />
        <StatCard
          label="Total Net Processed"
          value={fmtMoney(stats.totalNetRuns, ccy)}
          tone="success"
          hint="Across non-cancelled runs"
        />
        <StatCard
          label="Completed Runs"
          value={stats.paidCount}
          icon={<CheckCircle2 className="w-4 h-4" />}
          hint={`${runs.length} total payroll runs`}
        />
      </div>

      <Card>
        <CardHeader
          title="Payroll Ledger"
          subtitle="Approve runs to accrue Payroll Expense (6010) & Liabilities (2100/2200), then disburse Cash (1010)."
          action={
            <Tabs
              variant="pills"
              active={tab}
              onChange={setTab}
              items={[
                { id: "runs", label: "Payroll Runs", count: runs.length },
                { id: "employees", label: "Employees", count: employees.length },
              ]}
            />
          }
        />
        <CardBody>
          {tab === "runs" ? (
            <DataTable
              data={runs}
              columns={runColumns}
              rowKey={(r) => r.id}
              loading={runsLoading}
              searchPlaceholder="Filter by run # or status..."
              searchFilter={(r, q) =>
                r.run_number.toLowerCase().includes(q) || r.status.toLowerCase().includes(q)
              }
              emptyTitle="No payroll runs created"
              emptyDescription="Create a draft payroll run to calculate payslips for active employees."
            />
          ) : (
            <DataTable
              data={employees}
              columns={employeeColumns}
              rowKey={(e) => e.id}
              loading={empLoading}
              searchPlaceholder="Filter by code, name, or department..."
              searchFilter={(e, q) =>
                e.employee_code.toLowerCase().includes(q) ||
                e.full_name.toLowerCase().includes(q) ||
                e.department.toLowerCase().includes(q)
              }
              emptyTitle="No employees on roster"
              emptyDescription="Add employees with salary and withholding configuration to run payroll."
            />
          )}
        </CardBody>
      </Card>

      <Modal
        open={showNewEmp}
        onClose={() => setShowNewEmp(false)}
        title="Add Employee"
        subtitle="Configure base salary, withholding rate, benefits deductions, and employer tax."
        maxWidth="max-w-xl"
        footer={
          <div className="flex justify-end gap-2">
            <Button variant="secondary" onClick={() => setShowNewEmp(false)}>
              Cancel
            </Button>
            <Button
              variant="primary"
              loading={createEmpMut.isPending}
              disabled={!empCode.trim() || !empName.trim() || !empSalary}
              onClick={() => createEmpMut.mutate()}
            >
              Save Employee
            </Button>
          </div>
        }
      >
        <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
          <Field label="Employee Code *">
            <Input
              value={empCode}
              onChange={(e) => setEmpCode(e.target.value)}
              placeholder="EMP-1003"
            />
          </Field>
          <Field label="Full Name *">
            <Input
              value={empName}
              onChange={(e) => setEmpName(e.target.value)}
              placeholder="Liam Patel"
            />
          </Field>
          <Field label="Email">
            <Input
              type="email"
              value={empEmail}
              onChange={(e) => setEmpEmail(e.target.value)}
              placeholder="liam@company.io"
            />
          </Field>
          <Field label="Pay Frequency">
            <Select value={empFreq} onChange={(e) => setEmpFreq(e.target.value)}>
              <option value="monthly">Monthly</option>
              <option value="semimonthly">Semimonthly</option>
              <option value="biweekly">Biweekly</option>
              <option value="weekly">Weekly</option>
            </Select>
          </Field>
          <Field label="Department">
            <Input value={empDept} onChange={(e) => setEmpDept(e.target.value)} />
          </Field>
          <Field label="Job Title">
            <Input value={empTitle} onChange={(e) => setEmpTitle(e.target.value)} />
          </Field>
          <Field label={`Base Salary (${ccy}) *`}>
            <Input
              type="number"
              step="0.01"
              value={empSalary}
              onChange={(e) => setEmpSalary(e.target.value)}
            />
          </Field>
          <Field label="Withholding Tax (%)">
            <Input
              type="number"
              step="0.01"
              value={empTaxPct}
              onChange={(e) => setEmpTaxPct(e.target.value)}
            />
          </Field>
          <Field label={`Other Deductions (${ccy})`}>
            <Input
              type="number"
              step="0.01"
              value={empDeduction}
              onChange={(e) => setEmpDeduction(e.target.value)}
            />
          </Field>
          <Field label="Employer Tax (%)">
            <Input
              type="number"
              step="0.01"
              value={empErTaxPct}
              onChange={(e) => setEmpErTaxPct(e.target.value)}
            />
          </Field>
        </div>
      </Modal>

      <Modal
        open={showNewRun}
        onClose={() => setShowNewRun(false)}
        title="Create Draft Payroll Run"
        subtitle="Generates payslip calculations for active employees matching the pay frequency."
        maxWidth="max-w-lg"
        footer={
          <div className="flex justify-end gap-2">
            <Button variant="secondary" onClick={() => setShowNewRun(false)}>
              Cancel
            </Button>
            <Button
              variant="primary"
              loading={createRunMut.isPending}
              onClick={() => createRunMut.mutate()}
            >
              Generate Payroll Run
            </Button>
          </div>
        }
      >
        <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
          <Field label="Period Start *">
            <Input
              type="date"
              value={periodStart}
              onChange={(e) => setPeriodStart(e.target.value)}
            />
          </Field>
          <Field label="Period End *">
            <Input type="date" value={periodEnd} onChange={(e) => setPeriodEnd(e.target.value)} />
          </Field>
          <Field label="Pay Date *">
            <Input type="date" value={payDate} onChange={(e) => setPayDate(e.target.value)} />
          </Field>
          <Field label="Pay Frequency Filter">
            <Select value={runFreq} onChange={(e) => setRunFreq(e.target.value)}>
              <option value="">All active employees</option>
              <option value="monthly">Monthly only</option>
              <option value="biweekly">Biweekly only</option>
              <option value="weekly">Weekly only</option>
            </Select>
          </Field>
          <div className="sm:col-span-2">
            <Field label="Notes">
              <Input value={runNotes} onChange={(e) => setRunNotes(e.target.value)} />
            </Field>
          </div>
        </div>
      </Modal>

      <Modal
        open={Boolean(selectedRunId && runDetail)}
        onClose={() => setSelectedRunId(null)}
        title={runDetail ? `${runDetail.run_number} Payslip Breakdown` : "Payroll Run"}
        subtitle={
          runDetail
            ? `Period ${runDetail.period_start} to ${runDetail.period_end} · Pay Date ${runDetail.pay_date}`
            : undefined
        }
        maxWidth="max-w-4xl"
        footer={
          runDetail && (
            <div className="flex flex-wrap items-center justify-between gap-2 w-full">
              <div className="text-xs font-mono text-[var(--text-muted)]">
                {runDetail.accrual_journal_entry_id &&
                  `Accrual JE: ${runDetail.accrual_journal_entry_id.slice(0, 8)} `}
                {runDetail.payment_journal_entry_id &&
                  `· Cash JE: ${runDetail.payment_journal_entry_id.slice(0, 8)}`}
              </div>
              <div className="flex items-center gap-2">
                {runDetail.status === "draft" && canApprove && (
                  <Button
                    variant="secondary"
                    icon={<CheckCircle2 className="w-4 h-4" />}
                    loading={approveRunMut.isPending}
                    onClick={() => approveRunMut.mutate(runDetail.id)}
                  >
                    Approve & Post Accrual
                  </Button>
                )}
                {runDetail.status === "approved" && canPay && (
                  <Button
                    variant="primary"
                    icon={<Send className="w-4 h-4" />}
                    loading={payRunMut.isPending}
                    onClick={() => payRunMut.mutate(runDetail.id)}
                  >
                    Pay & Disburse Cash
                  </Button>
                )}
                {["draft", "approved"].includes(runDetail.status) && canApprove && (
                  <Button
                    variant="danger"
                    icon={<XCircle className="w-4 h-4" />}
                    loading={cancelRunMut.isPending}
                    onClick={() => cancelRunMut.mutate(runDetail.id)}
                  >
                    Cancel Run
                  </Button>
                )}
                <Button variant="secondary" onClick={() => setSelectedRunId(null)}>
                  Close
                </Button>
              </div>
            </div>
          )
        }
      >
        {runDetail && (
          <div className="space-y-4">
            <div className="grid grid-cols-2 sm:grid-cols-4 gap-3">
              <div className="p-3 rounded-lg bg-slate-50 dark:bg-white/[0.03] border border-[var(--border-subtle)]">
                <div className="text-xs text-[var(--text-muted)]">Total Gross</div>
                <div className="font-mono font-semibold text-sm text-[var(--text-primary)]">
                  {fmtMoney(runDetail.total_gross, runDetail.currency_code)}
                </div>
              </div>
              <div className="p-3 rounded-lg bg-slate-50 dark:bg-white/[0.03] border border-[var(--border-subtle)]">
                <div className="text-xs text-[var(--text-muted)]">Employee Tax</div>
                <div className="font-mono font-semibold text-sm text-[var(--text-primary)]">
                  {fmtMoney(runDetail.total_employee_taxes, runDetail.currency_code)}
                </div>
              </div>
              <div className="p-3 rounded-lg bg-slate-50 dark:bg-white/[0.03] border border-[var(--border-subtle)]">
                <div className="text-xs text-[var(--text-muted)]">Employer Tax</div>
                <div className="font-mono font-semibold text-sm text-[var(--text-primary)]">
                  {fmtMoney(runDetail.total_employer_taxes, runDetail.currency_code)}
                </div>
              </div>
              <div className="p-3 rounded-lg bg-emerald-50/70 dark:bg-emerald-500/10 border border-emerald-200/80 dark:border-emerald-500/30">
                <div className="text-xs text-emerald-700 dark:text-emerald-300">Net Disbursement</div>
                <div className="font-mono font-bold text-sm text-emerald-700 dark:text-emerald-300">
                  {fmtMoney(runDetail.total_net, runDetail.currency_code)}
                </div>
              </div>
            </div>

            <div className="overflow-x-auto border border-[var(--border-subtle)] rounded-xl">
              <table className="w-full text-sm">
                <thead className="bg-slate-50 dark:bg-white/[0.03] border-b border-[var(--border-subtle)] text-xs text-[var(--text-muted)]">
                  <tr>
                    <th className="text-left px-3 py-2">Employee</th>
                    <th className="text-right px-3 py-2">Gross + Bonus</th>
                    <th className="text-right px-3 py-2">Withholding</th>
                    <th className="text-right px-3 py-2">Deductions</th>
                    <th className="text-right px-3 py-2">Net Pay</th>
                    <th className="text-right px-3 py-2">ER Tax</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-[var(--border-subtle)]">
                  {runDetail.lines.map((ln) => (
                    <tr key={ln.id}>
                      <td className="px-3 py-2">
                        <div className="font-mono text-xs text-[var(--text-muted)]">
                          {ln.employee_code}
                        </div>
                        <div className="font-medium text-[var(--text-primary)]">
                          {ln.employee_name}
                        </div>
                      </td>
                      <td className="px-3 py-2 text-right font-mono tabular-nums">
                        {fmtMoney(Number(ln.gross_pay) + Number(ln.bonus), runDetail.currency_code)}
                      </td>
                      <td className="px-3 py-2 text-right font-mono tabular-nums">
                        {fmtMoney(ln.employee_tax, runDetail.currency_code)}
                      </td>
                      <td className="px-3 py-2 text-right font-mono tabular-nums">
                        {fmtMoney(ln.other_deductions, runDetail.currency_code)}
                      </td>
                      <td className="px-3 py-2 text-right font-mono tabular-nums font-semibold">
                        {fmtMoney(ln.net_pay, runDetail.currency_code)}
                      </td>
                      <td className="px-3 py-2 text-right font-mono tabular-nums text-[var(--text-muted)]">
                        {fmtMoney(ln.employer_tax, runDetail.currency_code)}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        )}
      </Modal>
    </div>
  );
}
