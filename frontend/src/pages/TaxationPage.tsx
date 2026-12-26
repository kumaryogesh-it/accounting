import { useMemo, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Calculator,
  CheckCircle2,
  Eye,
  FileCheck2,
  Globe2,
  History,
  Percent,
  Plus,
  Send,
  ShieldCheck,
} from "lucide-react";
import { api, ApiError } from "../services/api";
import { useOptionalActiveOrg } from "../hooks/useActiveOrg";
import { useAuth } from "../hooks/useAuth";
import type {
  CalculateTaxResponse,
  TaxCodeWithRate,
  TaxReturn,
} from "../types/api";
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

type TaxTab = "returns" | "codes" | "calculator";

function fmtMoney(val: string | number | null | undefined, ccy = "USD") {
  const num = Number(val ?? 0);
  if (Number.isNaN(num)) return `${ccy} 0.00`;
  return `${ccy} ${num.toLocaleString(undefined, {
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  })}`;
}

export function TaxationPage() {
  const activeOrgCtx = useOptionalActiveOrg();
  const activeOrg = activeOrgCtx?.activeOrg ?? null;
  const activeOrgId = activeOrgCtx?.activeOrgId ?? null;
  const { hasPermission } = useAuth();
  const queryClient = useQueryClient();

  const canManage = hasPermission("tax:manage");
  const canFile = hasPermission("tax:file");

  const [tab, setTab] = useState<TaxTab>("returns");
  const [notice, setNotice] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  // Return modals
  const [showGenReturn, setShowGenReturn] = useState(false);
  const [periodStart, setPeriodStart] = useState("2026-12-01");
  const [periodEnd, setPeriodEnd] = useState("2026-12-31");
  const [retNotes, setRetNotes] = useState("");
  const [selectedReturn, setSelectedReturn] = useState<TaxReturn | null>(null);

  // Country bootstrap modal
  const [showBootstrap, setShowBootstrap] = useState(false);
  const [bootstrapCountry, setBootstrapCountry] = useState("");

  // Create Tax Code modal
  const [showNewCode, setShowNewCode] = useState(false);
  const [newCode, setNewCode] = useState("");
  const [newName, setNewName] = useState("");
  const [newType, setNewType] = useState("gst");
  const [newAppliesTo, setNewAppliesTo] = useState("both");
  const [newRate, setNewRate] = useState("18.0");
  const [newHsnSac, setNewHsnSac] = useState("");
  const [newReverseCharge, setNewReverseCharge] = useState(false);

  // Rate Version History modal
  const [versionTaxId, setVersionTaxId] = useState<string | null>(null);
  const [verRate, setVerRate] = useState("20.0");
  const [verDate, setVerDate] = useState("2027-01-01");
  const [verNotes, setVerNotes] = useState("Statutory rate update");

  // Calculator state
  const [calcTaxCodeId, setCalcTaxCodeId] = useState("");
  const [calcAmount, setCalcAmount] = useState("1000.00");
  const [calcDate, setCalcDate] = useState("2026-12-26");
  const [calcInclusive, setCalcInclusive] = useState(false);
  const [calcScope, setCalcScope] = useState<"intra_state" | "inter_state">("intra_state");
  const [calcResult, setCalcResult] = useState<CalculateTaxResponse | null>(null);

  const { data: regimes = [] } = useQuery({
    queryKey: ["tax-regimes"],
    queryFn: api.listTaxRegimes,
  });

  const { data: profile } = useQuery({
    queryKey: ["tax-profile", activeOrgId],
    queryFn: () => api.getOrgTaxProfile(activeOrgId!),
    enabled: Boolean(activeOrgId),
  });

  const { data: codes = [], isLoading: codesLoading } = useQuery({
    queryKey: ["tax-codes", activeOrgId],
    queryFn: () => api.listTaxCodes(activeOrgId!),
    enabled: Boolean(activeOrgId),
  });

  const { data: returns = [], isLoading: returnsLoading } = useQuery({
    queryKey: ["tax-returns", activeOrgId],
    queryFn: () => api.listTaxReturns(activeOrgId!),
    enabled: Boolean(activeOrgId),
  });

  const { data: codeDetail } = useQuery({
    queryKey: ["tax-code-detail", activeOrgId, versionTaxId],
    queryFn: () => api.getTaxCode(activeOrgId!, versionTaxId!),
    enabled: Boolean(activeOrgId && versionTaxId),
  });

  const ccy = profile?.currency_code ?? activeOrg?.functional_currency ?? "USD";

  const summary = useMemo(() => {
    const activeReturns = returns.filter((r) => r.status !== "cancelled");
    const outputTax = activeReturns.reduce((s, r) => s + Number(r.output_tax_total), 0);
    const inputTax = activeReturns.reduce((s, r) => s + Number(r.input_tax_total), 0);
    const netPayable = activeReturns.reduce((s, r) => s + Number(r.net_tax_payable), 0);
    const activeCodesCount = codes.filter((c) => c.is_active).length;
    return { outputTax, inputTax, netPayable, activeCodesCount };
  }, [returns, codes]);

  const invalidateTax = () => {
    queryClient.invalidateQueries({ queryKey: ["tax-profile", activeOrgId] });
    queryClient.invalidateQueries({ queryKey: ["tax-codes", activeOrgId] });
    queryClient.invalidateQueries({ queryKey: ["tax-returns", activeOrgId] });
    if (versionTaxId) {
      queryClient.invalidateQueries({ queryKey: ["tax-code-detail", activeOrgId, versionTaxId] });
    }
  };

  const bootstrapMut = useMutation({
    mutationFn: () =>
      api.bootstrapCountryTaxes(activeOrgId!, bootstrapCountry || profile?.country_code),
    onSuccess: (created) => {
      setShowBootstrap(false);
      setErrorMsg(null);
      setNotice(
        created.length > 0
          ? `Provisioned ${created.length} country GST/VAT tax codes.`
          : "All default tax codes for the selected country are already active."
      );
      invalidateTax();
    },
    onError: (e: unknown) => {
      setErrorMsg(e instanceof ApiError ? e.message : "Failed to bootstrap country taxes.");
    },
  });

  const createCodeMut = useMutation({
    mutationFn: () =>
      api.createTaxCode(activeOrgId!, {
        code: newCode.trim(),
        name: newName.trim(),
        tax_type: newType,
        country_code: profile?.country_code,
        applies_to: newAppliesTo,
        is_reverse_charge: newReverseCharge,
        hsn_sac_category: newHsnSac.trim() || undefined,
        rate: newRate,
      }),
    onSuccess: (res) => {
      setShowNewCode(false);
      setNewCode("");
      setNewName("");
      setNewHsnSac("");
      setErrorMsg(null);
      setNotice(`Created tax code ${res.code} (${res.name}).`);
      invalidateTax();
    },
    onError: (e: unknown) => {
      setErrorMsg(e instanceof ApiError ? e.message : "Failed to create tax code.");
    },
  });

  const addVersionMut = useMutation({
    mutationFn: () =>
      api.addTaxRateVersion(activeOrgId!, versionTaxId!, {
        rate: verRate,
        effective_from: verDate,
        notes: verNotes.trim() || undefined,
      }),
    onSuccess: (res) => {
      setErrorMsg(null);
      setNotice(
        `Added new effective rate (${verRate}% from ${verDate}) for ${res.code}; historical rates preserved.`
      );
      invalidateTax();
    },
    onError: (e: unknown) => {
      setErrorMsg(e instanceof ApiError ? e.message : "Failed to add rate version.");
    },
  });

  const genReturnMut = useMutation({
    mutationFn: () =>
      api.generateTaxReturn(activeOrgId!, {
        period_start: periodStart,
        period_end: periodEnd,
        notes: retNotes.trim() || undefined,
      }),
    onSuccess: (ret) => {
      setShowGenReturn(false);
      setRetNotes("");
      setSelectedReturn(ret);
      setErrorMsg(null);
      setNotice(
        `Generated ${ret.form_name} return ${ret.return_number} from posted invoices & bills.`
      );
      invalidateTax();
    },
    onError: (e: unknown) => {
      setErrorMsg(e instanceof ApiError ? e.message : "Failed to generate tax return.");
    },
  });

  const fileReturnMut = useMutation({
    mutationFn: (id: string) => api.fileTaxReturn(activeOrgId!, id),
    onSuccess: (ret) => {
      setSelectedReturn(ret);
      setErrorMsg(null);
      setNotice(`Filed tax return ${ret.return_number}.`);
      invalidateTax();
    },
    onError: (e: unknown) => {
      setErrorMsg(e instanceof ApiError ? e.message : "Failed to file tax return.");
    },
  });

  const settleReturnMut = useMutation({
    mutationFn: (id: string) => api.settleTaxReturn(activeOrgId!, id, {}),
    onSuccess: (ret) => {
      setSelectedReturn(ret);
      setErrorMsg(null);
      setNotice(
        `Settled ${ret.return_number} and posted GL entry ${ret.settlement_journal_entry_id?.slice(0, 8) ?? ""}.`
      );
      invalidateTax();
    },
    onError: (e: unknown) => {
      setErrorMsg(e instanceof ApiError ? e.message : "Failed to settle tax return.");
    },
  });

  const calcMut = useMutation({
    mutationFn: () => {
      const targetId = calcTaxCodeId || codes[0]?.id;
      if (!targetId) throw new Error("Select a tax code");
      return api.calculateTax(activeOrgId!, {
        tax_code_id: targetId,
        amount: calcAmount,
        transaction_date: calcDate,
        is_tax_inclusive: calcInclusive,
        supply_scope: calcScope,
      });
    },
    onSuccess: (res) => {
      setCalcResult(res);
      setErrorMsg(null);
    },
    onError: (e: unknown) => {
      setErrorMsg(e instanceof ApiError ? e.message : String(e));
    },
  });

  const returnColumns: ColumnDef<TaxReturn>[] = [
    {
      key: "number",
      header: "Return # / Form",
      sortValue: (r) => r.return_number,
      render: (r) => (
        <div>
          <div className="font-mono text-xs font-semibold text-[var(--text-primary)]">
            {r.return_number}
          </div>
          <div className="text-sm font-medium text-[var(--text-primary)]">{r.form_name}</div>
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
      key: "output",
      header: "Output Tax",
      align: "right",
      sortValue: (r) => Number(r.output_tax_total),
      render: (r) => (
        <span className="font-mono tabular-nums text-[var(--text-primary)]">
          {fmtMoney(r.output_tax_total, r.currency_code)}
        </span>
      ),
    },
    {
      key: "input",
      header: "Input Credit (ITC)",
      align: "right",
      sortValue: (r) => Number(r.input_tax_total),
      render: (r) => (
        <span className="font-mono tabular-nums text-emerald-600 dark:text-emerald-400">
          {fmtMoney(r.input_tax_total, r.currency_code)}
        </span>
      ),
    },
    {
      key: "net",
      header: "Net Payable",
      align: "right",
      sortValue: (r) => Number(r.net_tax_payable),
      render: (r) => (
        <span className="font-mono tabular-nums font-semibold text-[var(--text-primary)]">
          {fmtMoney(r.net_tax_payable, r.currency_code)}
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
            onClick={() => setSelectedReturn(r)}
          >
            Boxes
          </Button>
          {r.status === "draft" && canFile && (
            <Button
              size="sm"
              variant="secondary"
              icon={<FileCheck2 className="w-3.5 h-3.5" />}
              loading={fileReturnMut.isPending}
              onClick={() => fileReturnMut.mutate(r.id)}
            >
              File
            </Button>
          )}
          {r.status === "filed" && canFile && (
            <Button
              size="sm"
              variant="primary"
              icon={<Send className="w-3.5 h-3.5" />}
              loading={settleReturnMut.isPending}
              onClick={() => settleReturnMut.mutate(r.id)}
            >
              Settle GL
            </Button>
          )}
        </div>
      ),
    },
  ];

  const codeColumns: ColumnDef<TaxCodeWithRate>[] = [
    {
      key: "code",
      header: "Tax Code",
      sortValue: (c) => c.code,
      render: (c) => (
        <div>
          <div className="font-mono text-xs font-semibold text-[var(--text-primary)]">
            {c.code}{" "}
            <span className="text-[11px] font-normal text-[var(--text-muted)]">
              ({c.country_code})
            </span>
          </div>
          <div className="text-sm font-medium text-[var(--text-primary)]">{c.name}</div>
          {c.hsn_sac_category && (
            <div className="text-xs text-[var(--text-muted)]">{c.hsn_sac_category}</div>
          )}
        </div>
      ),
    },
    {
      key: "type",
      header: "Regime / Scope",
      render: (c) => (
        <div className="flex flex-wrap gap-1.5">
          <Badge variant="brand">{c.tax_type.toUpperCase()}</Badge>
          <Badge variant="neutral">{c.applies_to}</Badge>
          {c.is_reverse_charge && <Badge variant="warning">Reverse Charge</Badge>}
        </div>
      ),
    },
    {
      key: "rate",
      header: "Effective Rate",
      align: "right",
      sortValue: (c) => Number(c.current_rate ?? 0),
      render: (c) => (
        <div className="text-right">
          <div className="font-mono tabular-nums font-semibold text-[var(--text-primary)]">
            {c.current_rate !== null ? `${Number(c.current_rate).toFixed(2)}%` : "—"}
          </div>
          {c.current_components && c.current_components.length > 1 && (
            <div className="text-[11px] text-[var(--text-muted)]">
              {c.current_components.map((sp) => `${sp.code} ${sp.rate}%`).join(" + ")}
            </div>
          )}
        </div>
      ),
    },
    {
      key: "effective",
      header: "Effective From",
      render: (c) => (
        <span className="font-mono text-xs text-[var(--text-secondary)]">
          {c.current_effective_from ?? "—"}
        </span>
      ),
    },
    {
      key: "actions",
      header: "",
      align: "right",
      render: (c) => (
        <Button
          size="sm"
          variant="secondary"
          icon={<History className="w-3.5 h-3.5" />}
          onClick={() => setVersionTaxId(c.id)}
        >
          Versions
        </Button>
      ),
    },
  ];

  if (!activeOrgId) {
    return (
      <EmptyState
        icon={<Percent className="w-6 h-6" />}
        title="No organization selected"
        description="Select or create an organization in the top bar to configure country GST / VAT compliance."
      />
    );
  }

  return (
    <div className="space-y-6">
      <PageHeader
        title="Country GST / VAT & Tax Compliance"
        subtitle={
          profile
            ? `${profile.regime_info.country_name} (${profile.country_code}) · ${profile.regime_info.regime} — ${profile.regime_info.tax_authority}`
            : "Configurable country tax regimes, effective-dated rates, and statutory GST/VAT return filing."
        }
        badge={
          profile ? (
            <Badge variant="brand">
              {profile.country_code} · {profile.regime_info.regime}
            </Badge>
          ) : undefined
        }
        actions={
          <>
            {canManage && (
              <Button
                variant="secondary"
                size="sm"
                icon={<Globe2 className="w-4 h-4" />}
                onClick={() => {
                  setBootstrapCountry(profile?.country_code ?? "US");
                  setShowBootstrap(true);
                }}
              >
                Country Templates
              </Button>
            )}
            {canManage && (
              <Button
                variant="secondary"
                size="sm"
                icon={<Plus className="w-4 h-4" />}
                onClick={() => setShowNewCode(true)}
              >
                New Tax Code
              </Button>
            )}
            {canManage && (
              <Button
                variant="primary"
                size="sm"
                icon={<FileCheck2 className="w-4 h-4" />}
                onClick={() => setShowGenReturn(true)}
              >
                Generate Return
              </Button>
            )}
          </>
        }
      />

      {profile && (
        <div className="rounded-xl border border-brand-200/70 dark:border-brand-500/30 bg-brand-50/40 dark:bg-brand-500/10 p-4 flex flex-wrap items-center justify-between gap-4">
          <div className="flex items-start gap-3">
            <ShieldCheck className="w-5 h-5 text-brand-600 dark:text-brand-400 mt-0.5 shrink-0" />
            <div className="text-xs space-y-1">
              <div className="font-semibold text-[var(--text-primary)]">
                Active Regime: {profile.regime_info.return_form_name} ·{" "}
                {profile.regime_info.statutory_id_label}:{" "}
                <span className="font-mono">{profile.tax_id || "Not Set in Org Profile"}</span>
              </div>
              <p className="text-[var(--text-secondary)] max-w-4xl">
                {profile.regime_info.compliance_disclaimer}
              </p>
            </div>
          </div>
        </div>
      )}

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
          label="Output Tax (Sales)"
          value={fmtMoney(summary.outputTax, ccy)}
          icon={<Percent className="w-4 h-4" />}
          tone="brand"
          hint="Across generated returns"
        />
        <StatCard
          label="Input Tax Credit (ITC)"
          value={fmtMoney(summary.inputTax, ccy)}
          tone="success"
          hint="Recoverable tax on bills"
        />
        <StatCard
          label="Net Tax Payable"
          value={fmtMoney(summary.netPayable, ccy)}
          tone={summary.netPayable > 0 ? "warning" : "default"}
          hint="Output minus Input Credit"
        />
        <StatCard
          label="Active Country Tax Codes"
          value={summary.activeCodesCount}
          icon={<Globe2 className="w-4 h-4" />}
          hint="Versioned by effective date"
        />
      </div>

      <Card>
        <CardHeader
          title="GST / VAT Control Center"
          subtitle="Generate statutory tax returns from posted AR/AP documents, manage rate versions, and test jurisdiction rules."
          action={
            <Tabs
              variant="pills"
              active={tab}
              onChange={setTab}
              items={[
                { id: "returns", label: "Tax Returns", count: returns.length },
                { id: "codes", label: "Tax Codes & Rates", count: codes.length },
                { id: "calculator", label: "Tax Calculator" },
              ]}
            />
          }
        />
        <CardBody>
          {tab === "returns" && (
            <DataTable
              data={returns}
              columns={returnColumns}
              rowKey={(r) => r.id}
              loading={returnsLoading}
              searchPlaceholder="Filter returns by number, form, or status..."
              searchFilter={(r, q) =>
                r.return_number.toLowerCase().includes(q) ||
                r.form_name.toLowerCase().includes(q) ||
                r.status.toLowerCase().includes(q)
              }
              emptyTitle="No GST / VAT returns generated"
              emptyDescription="Click Generate Return to compile output tax, input tax credit, and country boxes."
            />
          )}

          {tab === "codes" && (
            <DataTable
              data={codes}
              columns={codeColumns}
              rowKey={(c) => c.id}
              loading={codesLoading}
              searchPlaceholder="Filter tax codes by code, country, or HSN/SAC..."
              searchFilter={(c, q) =>
                c.code.toLowerCase().includes(q) ||
                c.name.toLowerCase().includes(q) ||
                c.country_code.toLowerCase().includes(q)
              }
              emptyTitle="No tax codes configured"
              emptyDescription="Click Country Templates to provision standard GST/VAT codes for your jurisdiction."
            />
          )}

          {tab === "calculator" && (
            <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
              <div className="space-y-4">
                <Field label="Tax Code">
                  <Select
                    value={calcTaxCodeId || codes[0]?.id || ""}
                    onChange={(e) => setCalcTaxCodeId(e.target.value)}
                  >
                    {codes.map((c) => (
                      <option key={c.id} value={c.id}>
                        {c.code} — {c.name} ({c.current_rate ?? "0"}%)
                      </option>
                    ))}
                  </Select>
                </Field>
                <div className="grid grid-cols-2 gap-3">
                  <Field label={`Amount (${ccy})`}>
                    <Input
                      type="number"
                      step="0.01"
                      value={calcAmount}
                      onChange={(e) => setCalcAmount(e.target.value)}
                    />
                  </Field>
                  <Field label="Transaction Date (Rate Version)">
                    <Input
                      type="date"
                      value={calcDate}
                      onChange={(e) => setCalcDate(e.target.value)}
                    />
                  </Field>
                </div>
                <div className="grid grid-cols-2 gap-3">
                  <Field label="Supply Scope (GST CGST+SGST vs IGST)">
                    <Select
                      value={calcScope}
                      onChange={(e) =>
                        setCalcScope(e.target.value as "intra_state" | "inter_state")
                      }
                    >
                      <option value="intra_state">Intra-State / Local (CGST + SGST)</option>
                      <option value="inter_state">Inter-State / Cross-Border (IGST)</option>
                    </Select>
                  </Field>
                  <Field label="Pricing Mode">
                    <Select
                      value={calcInclusive ? "inclusive" : "exclusive"}
                      onChange={(e) => setCalcInclusive(e.target.value === "inclusive")}
                    >
                      <option value="exclusive">Tax Exclusive (Add tax on net)</option>
                      <option value="inclusive">Tax Inclusive (Extract from gross)</option>
                    </Select>
                  </Field>
                </div>
                <Button
                  variant="primary"
                  icon={<Calculator className="w-4 h-4" />}
                  loading={calcMut.isPending}
                  disabled={codes.length === 0}
                  onClick={() => calcMut.mutate()}
                >
                  Calculate via Rust Engine
                </Button>
              </div>

              <div className="rounded-xl border border-[var(--border-subtle)] bg-slate-50/60 dark:bg-white/[0.02] p-5 space-y-4">
                <div className="text-sm font-semibold text-[var(--text-primary)]">
                  Deterministic Tax Calculation Result
                </div>
                {calcResult ? (
                  <div className="space-y-3">
                    <div className="flex justify-between text-sm">
                      <span className="text-[var(--text-secondary)]">Resolved Version</span>
                      <span className="font-mono text-xs text-[var(--text-primary)]">
                        {calcResult.tax_code} · {calcResult.rate}% (from {calcResult.effective_from})
                      </span>
                    </div>
                    <div className="flex justify-between text-sm">
                      <span className="text-[var(--text-secondary)]">Taxable Net Amount</span>
                      <span className="font-mono tabular-nums font-medium">
                        {fmtMoney(calcResult.net_amount, ccy)}
                      </span>
                    </div>
                    <div className="border-t border-[var(--border-subtle)] pt-2 space-y-1.5">
                      {calcResult.components.map((sp) => (
                        <div key={sp.code} className="flex justify-between text-xs">
                          <span className="text-[var(--text-muted)]">
                            {sp.code} — {sp.name} ({sp.rate}%)
                          </span>
                          <span className="font-mono tabular-nums">
                            {fmtMoney(sp.amount, ccy)}
                          </span>
                        </div>
                      ))}
                    </div>
                    <div className="border-t border-[var(--border-subtle)] pt-2 flex justify-between text-sm font-semibold">
                      <span>Total Tax</span>
                      <span className="font-mono tabular-nums">
                        {fmtMoney(calcResult.tax_amount, ccy)}
                      </span>
                    </div>
                    <div className="flex justify-between text-base font-bold text-brand-600 dark:text-brand-400">
                      <span>Gross Total</span>
                      <span className="font-mono tabular-nums">
                        {fmtMoney(calcResult.gross_amount, ccy)}
                      </span>
                    </div>
                  </div>
                ) : (
                  <p className="text-xs text-[var(--text-muted)]">
                    Select a tax code and click Calculate to inspect effective-date lookup and tax component splits.
                  </p>
                )}
              </div>
            </div>
          )}
        </CardBody>
      </Card>

      {/* Provision Country Templates Modal */}
      <Modal
        open={showBootstrap}
        onClose={() => setShowBootstrap(false)}
        title="Provision Country GST / VAT Templates"
        subtitle="Idempotently creates statutory tax codes and effective-dated rates for a jurisdiction."
        maxWidth="max-w-lg"
        footer={
          <div className="flex justify-end gap-2">
            <Button variant="secondary" onClick={() => setShowBootstrap(false)}>
              Cancel
            </Button>
            <Button
              variant="primary"
              loading={bootstrapMut.isPending}
              onClick={() => bootstrapMut.mutate()}
            >
              Provision Tax Codes
            </Button>
          </div>
        }
      >
        <div className="space-y-4">
          <Field label="Country / Jurisdiction Template">
            <Select
              value={bootstrapCountry}
              onChange={(e) => setBootstrapCountry(e.target.value)}
            >
              {regimes.map((r) => (
                <option key={r.country_code} value={r.country_code}>
                  {r.country_code} — {r.country_name} ({r.regime}: {r.return_form_name})
                </option>
              ))}
            </Select>
          </Field>
          {regimes.find((r) => r.country_code === bootstrapCountry) && (
            <div className="text-xs space-y-1.5 text-[var(--text-secondary)]">
              <div className="font-semibold text-[var(--text-primary)]">Included Tax Codes:</div>
              {regimes
                .find((r) => r.country_code === bootstrapCountry)!
                .default_codes.map((dc) => (
                  <div key={dc.code} className="flex justify-between font-mono">
                    <span>
                      {dc.code} ({dc.applies_to})
                    </span>
                    <span>{dc.rate}%</span>
                  </div>
                ))}
            </div>
          )}
        </div>
      </Modal>

      {/* New Tax Code Modal */}
      <Modal
        open={showNewCode}
        onClose={() => setShowNewCode(false)}
        title="Create Custom Tax Code"
        subtitle="Adds a configurable tax code with initial effective rate."
        maxWidth="max-w-lg"
        footer={
          <div className="flex justify-end gap-2">
            <Button variant="secondary" onClick={() => setShowNewCode(false)}>
              Cancel
            </Button>
            <Button
              variant="primary"
              loading={createCodeMut.isPending}
              disabled={!newCode.trim() || !newName.trim()}
              onClick={() => createCodeMut.mutate()}
            >
              Save Tax Code
            </Button>
          </div>
        }
      >
        <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
          <Field label="Tax Code *">
            <Input
              value={newCode}
              onChange={(e) => setNewCode(e.target.value)}
              placeholder="IN-GST-18"
            />
          </Field>
          <Field label="Tax Type *">
            <Select value={newType} onChange={(e) => setNewType(e.target.value)}>
              <option value="gst">GST</option>
              <option value="vat">VAT</option>
              <option value="sales_tax">Sales Tax</option>
              <option value="withholding">Withholding (TDS/TCS)</option>
              <option value="zero_rated">Zero-Rated</option>
              <option value="exempt">Exempt</option>
            </Select>
          </Field>
          <div className="sm:col-span-2">
            <Field label="Description / Label *">
              <Input
                value={newName}
                onChange={(e) => setNewName(e.target.value)}
                placeholder="Standard GST 18%"
              />
            </Field>
          </div>
          <Field label="Rate (%) *">
            <Input
              type="number"
              step="0.01"
              value={newRate}
              onChange={(e) => setNewRate(e.target.value)}
            />
          </Field>
          <Field label="Applies To">
            <Select value={newAppliesTo} onChange={(e) => setNewAppliesTo(e.target.value)}>
              <option value="both">Sales & Purchases</option>
              <option value="sales">Sales Only</option>
              <option value="purchases">Purchases Only</option>
            </Select>
          </Field>
          <Field label="HSN / SAC / Tax Category">
            <Input
              value={newHsnSac}
              onChange={(e) => setNewHsnSac(e.target.value)}
              placeholder="SAC 9983"
            />
          </Field>
          <Field label="Reverse Charge">
            <label className="inline-flex items-center gap-2 text-sm mt-2">
              <input
                type="checkbox"
                checked={newReverseCharge}
                onChange={(e) => setNewReverseCharge(e.target.checked)}
              />
              <span>Self-assessed reverse charge</span>
            </label>
          </Field>
        </div>
      </Modal>

      {/* Rate Versioning Modal */}
      <Modal
        open={Boolean(versionTaxId && codeDetail)}
        onClose={() => setVersionTaxId(null)}
        title={codeDetail ? `Rate History: ${codeDetail.code}` : "Rate History"}
        subtitle={codeDetail?.name}
        maxWidth="max-w-2xl"
        footer={
          <div className="flex justify-end">
            <Button variant="secondary" onClick={() => setVersionTaxId(null)}>
              Close
            </Button>
          </div>
        }
      >
        {codeDetail && (
          <div className="space-y-5">
            <div className="overflow-x-auto border border-[var(--border-subtle)] rounded-xl">
              <table className="w-full text-sm">
                <thead className="bg-slate-50 dark:bg-white/[0.03] border-b border-[var(--border-subtle)] text-xs text-[var(--text-muted)]">
                  <tr>
                    <th className="text-left px-3 py-2">Effective From</th>
                    <th className="text-left px-3 py-2">Effective To</th>
                    <th className="text-right px-3 py-2">Rate (%)</th>
                    <th className="text-left px-3 py-2">Notes</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-[var(--border-subtle)]">
                  {codeDetail.rates.map((r) => (
                    <tr key={r.id}>
                      <td className="px-3 py-2 font-mono text-xs">{r.effective_from}</td>
                      <td className="px-3 py-2 font-mono text-xs">
                        {r.effective_to ?? "Current"}
                      </td>
                      <td className="px-3 py-2 text-right font-mono font-semibold">{r.rate}%</td>
                      <td className="px-3 py-2 text-xs text-[var(--text-muted)]">{r.notes}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>

            {canManage && (
              <div className="p-4 rounded-xl border border-[var(--border-subtle)] space-y-3">
                <div className="text-xs font-semibold text-[var(--text-primary)]">
                  Add New Effective-Dated Rate Version (Immutable History)
                </div>
                <div className="grid grid-cols-1 sm:grid-cols-3 gap-3">
                  <Field label="New Rate (%)">
                    <Input
                      type="number"
                      step="0.01"
                      value={verRate}
                      onChange={(e) => setVerRate(e.target.value)}
                    />
                  </Field>
                  <Field label="Effective From">
                    <Input
                      type="date"
                      value={verDate}
                      onChange={(e) => setVerDate(e.target.value)}
                    />
                  </Field>
                  <Field label="Notes">
                    <Input value={verNotes} onChange={(e) => setVerNotes(e.target.value)} />
                  </Field>
                </div>
                <Button
                  size="sm"
                  variant="primary"
                  loading={addVersionMut.isPending}
                  onClick={() => addVersionMut.mutate()}
                >
                  Publish Rate Version
                </Button>
              </div>
            )}
          </div>
        )}
      </Modal>

      {/* Generate Return Modal */}
      <Modal
        open={showGenReturn}
        onClose={() => setShowGenReturn(false)}
        title="Generate Country GST / VAT Return"
        subtitle="Aggregates posted sales output tax and purchase input tax credit for the selected period."
        maxWidth="max-w-lg"
        footer={
          <div className="flex justify-end gap-2">
            <Button variant="secondary" onClick={() => setShowGenReturn(false)}>
              Cancel
            </Button>
            <Button
              variant="primary"
              loading={genReturnMut.isPending}
              onClick={() => genReturnMut.mutate()}
            >
              Compile Return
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
          <div className="sm:col-span-2">
            <Field label="Filing Notes">
              <Input
                value={retNotes}
                onChange={(e) => setRetNotes(e.target.value)}
                placeholder="Monthly / Quarterly statutory filing"
              />
            </Field>
          </div>
        </div>
      </Modal>

      {/* Return Boxes Detail Modal */}
      <Modal
        open={Boolean(selectedReturn)}
        onClose={() => setSelectedReturn(null)}
        title={selectedReturn ? `${selectedReturn.return_number} — ${selectedReturn.form_name}` : ""}
        subtitle={
          selectedReturn
            ? `${selectedReturn.country_code} (${selectedReturn.regime}) · ${selectedReturn.period_start} to ${selectedReturn.period_end}`
            : undefined
        }
        maxWidth="max-w-3xl"
        footer={
          selectedReturn && (
            <div className="flex flex-wrap items-center justify-between gap-2 w-full">
              <div className="text-xs font-mono text-[var(--text-muted)]">
                {selectedReturn.settlement_journal_entry_id &&
                  `Settlement GL JE: ${selectedReturn.settlement_journal_entry_id.slice(0, 8)}`}
              </div>
              <div className="flex items-center gap-2">
                {selectedReturn.status === "draft" && canFile && (
                  <Button
                    variant="secondary"
                    icon={<FileCheck2 className="w-4 h-4" />}
                    loading={fileReturnMut.isPending}
                    onClick={() => fileReturnMut.mutate(selectedReturn.id)}
                  >
                    File Return
                  </Button>
                )}
                {selectedReturn.status === "filed" && canFile && (
                  <Button
                    variant="primary"
                    icon={<CheckCircle2 className="w-4 h-4" />}
                    loading={settleReturnMut.isPending}
                    onClick={() => settleReturnMut.mutate(selectedReturn.id)}
                  >
                    Settle & Post GL Journal
                  </Button>
                )}
                <Button variant="secondary" onClick={() => setSelectedReturn(null)}>
                  Close
                </Button>
              </div>
            </div>
          )
        }
      >
        {selectedReturn && (
          <div className="overflow-x-auto border border-[var(--border-subtle)] rounded-xl">
            <table className="w-full text-sm">
              <thead className="bg-slate-50 dark:bg-white/[0.03] border-b border-[var(--border-subtle)] text-xs text-[var(--text-muted)]">
                <tr>
                  <th className="text-left px-3 py-2">Box</th>
                  <th className="text-left px-3 py-2">Statutory Line Description</th>
                  <th className="text-right px-3 py-2">Amount ({selectedReturn.currency_code})</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-[var(--border-subtle)]">
                {selectedReturn.return_boxes.map((bx) => (
                  <tr key={bx.box_code}>
                    <td className="px-3 py-2 font-mono text-xs font-semibold">{bx.box_code}</td>
                    <td className="px-3 py-2 text-[var(--text-primary)]">{bx.label}</td>
                    <td className="px-3 py-2 text-right font-mono tabular-nums font-semibold">
                      {fmtMoney(bx.amount, selectedReturn.currency_code)}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </Modal>
    </div>
  );
}
