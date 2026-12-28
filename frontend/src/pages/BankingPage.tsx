import { useEffect, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  CheckCircle2,
  Landmark,
  Link2,
  Link2Off,
  Plus,
  RefreshCw,
  Sparkles,
  Upload,
} from "lucide-react";
import { api, ApiError } from "../services/api";
import { useOptionalActiveOrg } from "../hooks/useActiveOrg";
import { useAuth } from "../hooks/useAuth";
import type { ReconciliationDetail } from "../types/api";
import { BankRulesPanel } from "../components/RecurringAndRulesPanels";
import {
  Alert,
  Badge,
  Button,
  Card,
  CardBody,
  CardHeader,
  EmptyState,
  Field,
  Input,
  NoActiveOrgCard,
  PageHeader,
  Select,
  StatCard,
  Table,
  TableContainer,
  Tbody,
  Td,
  Textarea,
  Th,
  Thead,
  Tr,
  statusBadgeVariant,
} from "../components/ui";

export function BankingPage() {
  const activeOrgCtx = useOptionalActiveOrg();
  const activeOrg = activeOrgCtx?.activeOrg ?? null;
  const activeOrgId = activeOrgCtx?.activeOrgId ?? null;
  const { hasPermission } = useAuth();
  const queryClient = useQueryClient();

  const [selectedBankId, setSelectedBankId] = useState("");
  const [selectedReconId, setSelectedReconId] = useState("");
  const [selectedBankTxId, setSelectedBankTxId] = useState("");
  const [selectedGlLineId, setSelectedGlLineId] = useState("");
  const [partialMatchAmt, setPartialMatchAmt] = useState("");

  const [showNewBank, setShowNewBank] = useState(false);
  const [showImport, setShowImport] = useState(false);
  const [showStartRecon, setShowStartRecon] = useState(false);
  const [showAdjustment, setShowAdjustment] = useState(false);

  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  // Create bank account state
  const [bankCode, setBankCode] = useState("");
  const [bankAccountName, setBankAccountName] = useState("");
  const [bankInstitution, setBankInstitution] = useState("");
  const [bankLast4, setBankLast4] = useState("");
  const [bankCurrency, setBankCurrency] = useState("");
  const [bankGlAccountId, setBankGlAccountId] = useState("");
  const [bankOpeningBal, setBankOpeningBal] = useState("0.00");

  // Import CSV state
  const [csvContent, setCsvContent] = useState(
    "date,description,amount,reference\n2026-12-20,Customer Wire Receipt,5000.00,WIRE-5000\n2026-12-21,Monthly Bank Service Charge,-25.00,FEE-DEC"
  );

  // Start reconciliation state
  const [reconStartDate, setReconStartDate] = useState("2026-12-01");
  const [reconEndDate, setReconEndDate] = useState("2026-12-31");
  const [reconEndingBalance, setReconEndingBalance] = useState("");

  // Adjustment state
  const [adjDate, setAdjDate] = useState("2026-12-26");
  const [adjAmount, setAdjAmount] = useState("-25.00");
  const [adjOffsetId, setAdjOffsetId] = useState("");
  const [adjDescription, setAdjDescription] = useState("Monthly bank service fee");
  const [adjReference, setAdjReference] = useState("");

  const { data: bankAccounts } = useQuery({
    queryKey: ["bank-accounts", activeOrgId],
    queryFn: () => api.listBankAccounts(activeOrgId!),
    enabled: Boolean(activeOrgId),
  });

  useEffect(() => {
    if (!selectedBankId && bankAccounts && bankAccounts.length > 0) {
      setSelectedBankId(bankAccounts[0].id);
    }
  }, [bankAccounts, selectedBankId]);

  const { data: transactions } = useQuery({
    queryKey: ["bank-transactions", activeOrgId, selectedBankId],
    queryFn: () => api.listBankTransactions(activeOrgId!, selectedBankId),
    enabled: Boolean(activeOrgId && selectedBankId),
  });

  const { data: reconciliations } = useQuery({
    queryKey: ["bank-reconciliations", activeOrgId, selectedBankId],
    queryFn: () => api.listBankReconciliations(activeOrgId!, selectedBankId || undefined),
    enabled: Boolean(activeOrgId),
  });

  useEffect(() => {
    if (!selectedReconId && reconciliations && reconciliations.length > 0) {
      const active = reconciliations.find((r) => r.status === "in_progress") ?? reconciliations[0];
      setSelectedReconId(active.id);
    }
  }, [reconciliations, selectedReconId]);

  const { data: reconDetail } = useQuery<ReconciliationDetail>({
    queryKey: ["bank-reconciliation-detail", activeOrgId, selectedReconId],
    queryFn: () => api.getBankReconciliation(activeOrgId!, selectedReconId),
    enabled: Boolean(activeOrgId && selectedReconId),
  });

  const { data: accounts } = useQuery({
    queryKey: ["accounts", activeOrgId, { is_active: true }],
    queryFn: () => api.listAccounts(activeOrgId!, { is_active: true }),
    enabled: Boolean(activeOrgId),
  });

  const { data: currencies } = useQuery({
    queryKey: ["currencies"],
    queryFn: api.listCurrencies,
  });

  const assetAccounts = (accounts?.items ?? []).filter((a) => a.account_type === "assets");
  const adjustmentAccounts = (accounts?.items ?? []).filter((a) => a.account_type !== "assets");

  const invalidateAll = () => {
    queryClient.invalidateQueries({ queryKey: ["bank-accounts", activeOrgId] });
    queryClient.invalidateQueries({ queryKey: ["bank-transactions", activeOrgId] });
    queryClient.invalidateQueries({ queryKey: ["bank-reconciliations", activeOrgId] });
    queryClient.invalidateQueries({ queryKey: ["bank-reconciliation-detail", activeOrgId] });
    queryClient.invalidateQueries({ queryKey: ["journals", activeOrgId] });
    queryClient.invalidateQueries({ queryKey: ["ledger", activeOrgId] });
    queryClient.invalidateQueries({ queryKey: ["trial-balance", activeOrgId] });
    queryClient.invalidateQueries({ queryKey: ["accounting-summary", activeOrgId] });
  };

  const createBankMutation = useMutation({
    mutationFn: () =>
      api.createBankAccount(activeOrgId!, {
        account_code: bankCode,
        account_name: bankAccountName,
        bank_name: bankInstitution,
        account_number_last4: bankLast4 || undefined,
        currency_code: bankCurrency || activeOrg?.functional_currency,
        gl_account_id: bankGlAccountId || undefined,
        opening_balance: bankOpeningBal || "0.00",
      }),
    onSuccess: (created) => {
      setErrorMsg(null);
      setNotice(`Bank account ${created.account_name} (${created.currency_code}) created.`);
      setSelectedBankId(created.id);
      setSelectedReconId("");
      setShowNewBank(false);
      setBankCode("");
      setBankAccountName("");
      setBankInstitution("");
      invalidateAll();
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Failed to create bank account"),
  });

  const importMutation = useMutation({
    mutationFn: () =>
      api.importBankTransactions(activeOrgId!, selectedBankId, {
        csv_content: csvContent,
      }),
    onSuccess: (res) => {
      setErrorMsg(null);
      setNotice(
        `Imported ${res.imported_count} transaction(s); skipped ${res.duplicate_skipped_count} duplicate(s).`
      );
      setShowImport(false);
      invalidateAll();
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Import failed"),
  });

  const startReconMutation = useMutation({
    mutationFn: () =>
      api.startBankReconciliation(activeOrgId!, {
        bank_account_id: selectedBankId,
        statement_start_date: reconStartDate,
        statement_end_date: reconEndDate,
        statement_ending_balance: reconEndingBalance,
      }),
    onSuccess: (detail) => {
      setErrorMsg(null);
      setNotice("Bank reconciliation session started.");
      setSelectedReconId(detail.id);
      setShowStartRecon(false);
      invalidateAll();
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Failed to start reconciliation"),
  });

  const autoMatchMutation = useMutation({
    mutationFn: () => api.autoMatchReconciliation(activeOrgId!, selectedReconId),
    onSuccess: (detail) => {
      setErrorMsg(null);
      setNotice(`Auto-match completed. Remaining difference: ${detail.difference}.`);
      invalidateAll();
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Auto-match failed"),
  });

  const matchPairMutation = useMutation({
    mutationFn: () =>
      api.matchReconciliationItem(activeOrgId!, selectedReconId, {
        bank_transaction_id: selectedBankTxId,
        journal_line_id: selectedGlLineId,
        amount: partialMatchAmt.trim() || undefined,
      }),
    onSuccess: (detail) => {
      setErrorMsg(null);
      setNotice(`Matched item cleanly. Remaining difference: ${detail.difference}.`);
      setSelectedBankTxId("");
      setSelectedGlLineId("");
      setPartialMatchAmt("");
      invalidateAll();
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Match failed"),
  });

  const unmatchMutation = useMutation({
    mutationFn: (matchId: string) =>
      api.unmatchReconciliationItem(activeOrgId!, selectedReconId, matchId),
    onSuccess: (detail) => {
      setErrorMsg(null);
      setNotice(`Match removed. Remaining difference: ${detail.difference}.`);
      invalidateAll();
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Unmatch failed"),
  });

  const adjustmentMutation = useMutation({
    mutationFn: () =>
      api.recordBankAdjustment(activeOrgId!, selectedReconId, {
        bank_transaction_id: selectedBankTxId || undefined,
        adjustment_date: adjDate,
        amount: adjAmount,
        offset_account_id: adjOffsetId,
        description: adjDescription,
        reference: adjReference || undefined,
      }),
    onSuccess: (detail) => {
      setErrorMsg(null);
      setNotice(`Double-entry bank adjustment posted. Difference: ${detail.difference}.`);
      setShowAdjustment(false);
      setSelectedBankTxId("");
      invalidateAll();
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Adjustment failed"),
  });

  const completeMutation = useMutation({
    mutationFn: () => api.completeBankReconciliation(activeOrgId!, selectedReconId),
    onSuccess: () => {
      setErrorMsg(null);
      setNotice("Bank reconciliation completed! Matched transactions locked as reconciled.");
      invalidateAll();
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Cannot complete reconciliation"),
  });

  if (!activeOrgId) {
    return (
      <NoActiveOrgCard description="Select or create an active company to manage bank accounts and reconciliations." />
    );
  }

  return (
    <div className="space-y-6 animate-fade-up">
      <PageHeader
        title="Banking & Bank Reconciliation"
        subtitle={`${activeOrg?.name ?? ""} (${activeOrg?.functional_currency ?? ""}) — Import bank statements, match posted GL lines, record bank fee/interest journals, and reconcile balances`}
        badge={
          <Badge variant="neutral" dot>
            {bankAccounts?.length ?? 0} bank accounts
          </Badge>
        }
        actions={
          hasPermission("banking:manage") && (
            <div className="flex flex-wrap gap-2">
              <Button
                variant="outline"
                icon={<Plus className="w-4 h-4" />}
                onClick={() => {
                  setBankCurrency(activeOrg?.functional_currency ?? "USD");
                  setShowNewBank((v) => !v);
                }}
              >
                New Bank Account
              </Button>
              {selectedBankId && (
                <>
                  <Button
                    variant="outline"
                    icon={<Upload className="w-4 h-4" />}
                    onClick={() => setShowImport((v) => !v)}
                  >
                    Import CSV Statement
                  </Button>
                  <Button
                    icon={<Landmark className="w-4 h-4" />}
                    onClick={() => setShowStartRecon((v) => !v)}
                  >
                    Start Reconciliation
                  </Button>
                </>
              )}
            </div>
          )
        }
      />

      {notice && <Alert tone="success">{notice}</Alert>}
      {errorMsg && <Alert tone="error">{errorMsg}</Alert>}

      {showNewBank && (
        <Card>
          <CardHeader title="Add Bank Account" icon={<Landmark className="w-4 h-4" />} />
          <CardBody className="space-y-4">
            <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-3">
              <Input
                placeholder="Code (e.g. BANK-CHK)"
                value={bankCode}
                onChange={(e) => setBankCode(e.target.value)}
                className="uppercase font-mono"
              />
              <Input
                placeholder="Account Name (Operating Checking)"
                value={bankAccountName}
                onChange={(e) => setBankAccountName(e.target.value)}
              />
              <Input
                placeholder="Bank Name (Mercury / Chase)"
                value={bankInstitution}
                onChange={(e) => setBankInstitution(e.target.value)}
              />
              <Input
                placeholder="Last 4 digits (e.g. 4821)"
                value={bankLast4}
                onChange={(e) => setBankLast4(e.target.value)}
                className="font-mono"
              />
              <Select
                value={bankCurrency || activeOrg?.functional_currency || "USD"}
                onChange={(e) => setBankCurrency(e.target.value)}
              >
                {currencies?.map((c) => (
                  <option key={c.code} value={c.code}>
                    {c.code} — {c.name}
                  </option>
                ))}
              </Select>
              <Select
                value={bankGlAccountId}
                onChange={(e) => setBankGlAccountId(e.target.value)}
              >
                <option value="">Default Cash GL (1010)</option>
                {assetAccounts.map((a) => (
                  <option key={a.id} value={a.id}>
                    {a.code} — {a.name}
                  </option>
                ))}
              </Select>
              <Input
                placeholder="Opening Balance (0.00)"
                value={bankOpeningBal}
                onChange={(e) => setBankOpeningBal(e.target.value)}
                className="font-mono"
              />
            </div>
            <div className="flex justify-end gap-2">
              <Button variant="outline" size="sm" onClick={() => setShowNewBank(false)}>
                Cancel
              </Button>
              <Button
                size="sm"
                loading={createBankMutation.isPending}
                onClick={() => createBankMutation.mutate()}
              >
                Create Bank Account
              </Button>
            </div>
          </CardBody>
        </Card>
      )}

      {showImport && selectedBankId && (
        <Card>
          <CardHeader
            title="Import Bank Statement CSV (Automatic Duplicate Detection)"
            subtitle="Format: date,description,amount,reference or date,description,debit,credit,reference"
            icon={<Upload className="w-4 h-4" />}
          />
          <CardBody className="space-y-3">
            <Textarea
              rows={5}
              value={csvContent}
              onChange={(e) => setCsvContent(e.target.value)}
              className="font-mono text-xs"
            />
            <div className="flex justify-end gap-2">
              <Button variant="outline" size="sm" onClick={() => setShowImport(false)}>
                Cancel
              </Button>
              <Button
                size="sm"
                loading={importMutation.isPending}
                onClick={() => importMutation.mutate()}
              >
                Import Transactions
              </Button>
            </div>
          </CardBody>
        </Card>
      )}

      {showStartRecon && selectedBankId && (
        <Card>
          <CardHeader title="Start Bank Reconciliation" icon={<Landmark className="w-4 h-4" />} />
          <CardBody className="space-y-3">
            <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
              <Field label="Statement Start Date">
                <Input
                  type="date"
                  value={reconStartDate}
                  onChange={(e) => setReconStartDate(e.target.value)}
                />
              </Field>
              <Field label="Statement End Date">
                <Input
                  type="date"
                  value={reconEndDate}
                  onChange={(e) => setReconEndDate(e.target.value)}
                />
              </Field>
              <Field label="Statement Ending Balance">
                <Input
                  placeholder="e.g. 255000.00"
                  value={reconEndingBalance}
                  onChange={(e) => setReconEndingBalance(e.target.value)}
                  className="font-mono"
                />
              </Field>
            </div>
            <div className="flex justify-end gap-2">
              <Button variant="outline" size="sm" onClick={() => setShowStartRecon(false)}>
                Cancel
              </Button>
              <Button
                size="sm"
                loading={startReconMutation.isPending}
                onClick={() => startReconMutation.mutate()}
              >
                Begin Session
              </Button>
            </div>
          </CardBody>
        </Card>
      )}

      <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
        <Card>
          <CardBody className="p-4">
            <Field label="Bank Account">
              <Select
                aria-label="Bank Account"
                value={selectedBankId}
                onChange={(e) => {
                  setSelectedBankId(e.target.value);
                  setSelectedReconId("");
                }}
                className="font-medium"
              >
                <option value="">Select bank account...</option>
                {bankAccounts?.map((ba) => (
                  <option key={ba.id} value={ba.id}>
                    {ba.account_code} — {ba.account_name} ({ba.bank_name} · {ba.currency_code} · GL{" "}
                    {ba.gl_account_code})
                  </option>
                ))}
              </Select>
            </Field>
          </CardBody>
        </Card>

        <Card>
          <CardBody className="p-4">
            <Field label="Reconciliation Session / History">
              <Select
                aria-label="Reconciliation Session"
                value={selectedReconId}
                onChange={(e) => setSelectedReconId(e.target.value)}
                className="font-medium"
              >
                <option value="">Select reconciliation...</option>
                {reconciliations?.map((r) => (
                  <option key={r.id} value={r.id}>
                    {r.statement_start_date} → {r.statement_end_date} · Ending{" "}
                    {r.statement_ending_balance} ({r.status})
                  </option>
                ))}
              </Select>
            </Field>
          </CardBody>
        </Card>
      </div>

      {reconDetail && (
        <div className="space-y-4">
          <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
            <StatCard
              label="Opening Balance"
              value={`${reconDetail.opening_balance} ${reconDetail.bank_account.currency_code}`}
            />
            <StatCard
              label="Statement Ending Balance"
              value={`${reconDetail.statement_ending_balance} ${reconDetail.bank_account.currency_code}`}
            />
            <StatCard
              label="Cleared Balance"
              value={`${reconDetail.cleared_balance} ${reconDetail.bank_account.currency_code}`}
              tone="brand"
            />
            <StatCard
              label={`Difference (${reconDetail.status})`}
              value={`${reconDetail.difference} ${reconDetail.bank_account.currency_code}`}
              tone={Number(reconDetail.difference) === 0 ? "success" : "warning"}
            />
          </div>

          {reconDetail.status === "in_progress" && hasPermission("banking:manage") && (
            <Card>
              <CardBody className="p-4 flex flex-wrap items-center justify-between gap-3">
                <div className="flex flex-wrap items-center gap-2">
                  <Button
                    size="sm"
                    variant="secondary"
                    icon={<Sparkles className="w-3.5 h-3.5" />}
                    onClick={() => autoMatchMutation.mutate()}
                  >
                    Auto-Match Exact Items
                  </Button>
                  <Button
                    size="sm"
                    icon={<Link2 className="w-3.5 h-3.5" />}
                    disabled={!selectedBankTxId || !selectedGlLineId}
                    onClick={() => matchPairMutation.mutate()}
                  >
                    Match Selected Pair
                  </Button>
                  <Input
                    placeholder="Optional partial amt"
                    value={partialMatchAmt}
                    onChange={(e) => setPartialMatchAmt(e.target.value)}
                    className="w-36 py-1.5 text-xs font-mono"
                  />
                  <Button
                    size="sm"
                    variant="outline"
                    icon={<RefreshCw className="w-3.5 h-3.5" />}
                    onClick={() => {
                      if (!adjOffsetId && adjustmentAccounts[0]) {
                        const bankCharge = adjustmentAccounts.find((a) => a.code === "6900");
                        setAdjOffsetId((bankCharge ?? adjustmentAccounts[0]).id);
                      }
                      setShowAdjustment((v) => !v);
                    }}
                  >
                    Post Fee / Interest Adjustment
                  </Button>
                </div>

                <Button
                  size="sm"
                  disabled={Number(reconDetail.difference) !== 0 || completeMutation.isPending}
                  onClick={() => completeMutation.mutate()}
                  icon={<CheckCircle2 className="w-4 h-4" />}
                >
                  Complete Reconciliation
                </Button>
              </CardBody>
            </Card>
          )}

          {showAdjustment && reconDetail.status === "in_progress" && (
            <Card>
              <CardHeader title="Post Double-Entry Reconciliation Adjustment (Audit-Safe)" />
              <CardBody className="space-y-3">
                <div className="grid grid-cols-1 md:grid-cols-4 gap-3">
                  <Input
                    type="date"
                    value={adjDate}
                    onChange={(e) => setAdjDate(e.target.value)}
                  />
                  <Input
                    placeholder="Signed Amount (-25.00 or +15.00)"
                    value={adjAmount}
                    onChange={(e) => setAdjAmount(e.target.value)}
                    className="font-mono"
                  />
                  <Select value={adjOffsetId} onChange={(e) => setAdjOffsetId(e.target.value)}>
                    <option value="">Select offset GL account...</option>
                    {adjustmentAccounts.map((a) => (
                      <option key={a.id} value={a.id}>
                        {a.code} — {a.name}
                      </option>
                    ))}
                  </Select>
                  <Input
                    placeholder="Description"
                    value={adjDescription}
                    onChange={(e) => setAdjDescription(e.target.value)}
                  />
                </div>
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <Input
                    placeholder="Optional reference"
                    value={adjReference}
                    onChange={(e) => setAdjReference(e.target.value)}
                    className="max-w-xs text-xs py-1.5"
                  />
                  <div className="flex gap-2">
                    <Button variant="outline" size="sm" onClick={() => setShowAdjustment(false)}>
                      Cancel
                    </Button>
                    <Button size="sm" onClick={() => adjustmentMutation.mutate()}>
                      Post Adjustment Journal
                    </Button>
                  </div>
                </div>
              </CardBody>
            </Card>
          )}

          <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
            <Card className="overflow-hidden">
              <CardHeader
                title={`Unmatched Bank Statement Lines (${reconDetail.unmatched_bank_transactions.length})`}
              />
              <div className="divide-y divide-[var(--border-subtle)] max-h-80 overflow-y-auto">
                {reconDetail.unmatched_bank_transactions.map((bt) => (
                  <button
                    key={bt.id}
                    type="button"
                    onClick={() => setSelectedBankTxId(bt.id === selectedBankTxId ? "" : bt.id)}
                    className={`w-full text-left px-4 py-3 flex items-center justify-between gap-3 transition-colors ${
                      selectedBankTxId === bt.id
                        ? "bg-brand-50/70 dark:bg-brand-500/15"
                        : "hover:bg-[var(--bg-hover)]"
                    }`}
                  >
                    <div>
                      <div className="text-sm font-medium text-[var(--text-primary)]">
                        {bt.description}
                      </div>
                      <div className="text-xs text-[var(--text-muted)] font-mono">
                        {bt.transaction_date} {bt.reference ? `· ${bt.reference}` : ""}
                      </div>
                    </div>
                    <div
                      className={`font-mono text-sm font-semibold tabular-nums ${
                        Number(bt.amount) >= 0
                          ? "text-emerald-600 dark:text-emerald-400"
                          : "text-rose-600 dark:text-rose-400"
                      }`}
                    >
                      {bt.amount}
                    </div>
                  </button>
                ))}
                {reconDetail.unmatched_bank_transactions.length === 0 && (
                  <div className="p-6 text-center text-xs text-[var(--text-muted)]">
                    All bank statement lines up to {reconDetail.statement_end_date} are matched.
                  </div>
                )}
              </div>
            </Card>

            <Card className="overflow-hidden">
              <CardHeader
                title={`Unreconciled Posted GL Entries (${reconDetail.unreconciled_gl_lines.length})`}
              />
              <div className="divide-y divide-[var(--border-subtle)] max-h-80 overflow-y-auto">
                {reconDetail.unreconciled_gl_lines.map((gl) => (
                  <button
                    key={gl.journal_line_id}
                    type="button"
                    onClick={() =>
                      setSelectedGlLineId(
                        gl.journal_line_id === selectedGlLineId ? "" : gl.journal_line_id
                      )
                    }
                    className={`w-full text-left px-4 py-3 flex items-center justify-between gap-3 transition-colors ${
                      selectedGlLineId === gl.journal_line_id
                        ? "bg-brand-50/70 dark:bg-brand-500/15"
                        : "hover:bg-[var(--bg-hover)]"
                    }`}
                  >
                    <div>
                      <div className="text-sm font-medium text-[var(--text-primary)]">
                        {gl.description}
                      </div>
                      <div className="text-xs text-[var(--text-muted)] font-mono">
                        {gl.journal_number} · {gl.posting_date}
                      </div>
                    </div>
                    <div
                      className={`font-mono text-sm font-semibold tabular-nums ${
                        Number(gl.signed_amount) >= 0
                          ? "text-emerald-600 dark:text-emerald-400"
                          : "text-rose-600 dark:text-rose-400"
                      }`}
                    >
                      {gl.signed_amount}
                    </div>
                  </button>
                ))}
                {reconDetail.unreconciled_gl_lines.length === 0 && (
                  <div className="p-6 text-center text-xs text-[var(--text-muted)]">
                    No unreconciled posted GL lines remain for this bank account.
                  </div>
                )}
              </div>
            </Card>
          </div>

          <TableContainer>
            <div className="px-4 py-3 bg-slate-50/80 dark:bg-white/[0.03] border-b border-[var(--border-subtle)] font-semibold text-sm text-[var(--text-primary)]">
              Matched &amp; Reconciled Items ({reconDetail.matches.length})
            </div>
            {reconDetail.matches.length === 0 ? (
              <EmptyState
                title="No matched items yet"
                description="Run Auto-Match or select a Bank + GL pair above."
              />
            ) : (
              <Table>
                <Thead>
                  <Tr>
                    <Th>Bank Date &amp; Description</Th>
                    <Th>GL Journal</Th>
                    <Th>Match Type</Th>
                    <Th align="right">Amount</Th>
                    <Th align="right">Action</Th>
                  </Tr>
                </Thead>
                <Tbody>
                  {reconDetail.matches.map((m) => (
                    <Tr key={m.id}>
                      <Td>
                        <div className="font-medium text-[var(--text-primary)]">
                          {m.bank_description}
                        </div>
                        <div className="text-xs font-mono text-[var(--text-muted)]">
                          {m.bank_transaction_date}
                        </div>
                      </Td>
                      <Td>
                        <div className="font-mono text-xs">{m.journal_number}</div>
                        <div className="text-xs text-[var(--text-muted)]">
                          {m.journal_description}
                        </div>
                      </Td>
                      <Td>
                        <Badge variant="neutral">{m.match_type}</Badge>
                      </Td>
                      <Td align="right" className="font-mono tabular-nums">
                        {m.matched_amount}
                      </Td>
                      <Td align="right">
                        {reconDetail.status === "in_progress" && hasPermission("banking:manage") && (
                          <Button
                            size="sm"
                            variant="ghost"
                            className="text-rose-600 dark:text-rose-400"
                            icon={<Link2Off className="w-3.5 h-3.5" />}
                            onClick={() => unmatchMutation.mutate(m.id)}
                          >
                            Unmatch
                          </Button>
                        )}
                      </Td>
                    </Tr>
                  ))}
                </Tbody>
              </Table>
            )}
          </TableContainer>
        </div>
      )}

      {selectedBankId && transactions && (
        <TableContainer>
          <div className="px-4 py-3 bg-slate-50/80 dark:bg-white/[0.03] border-b border-[var(--border-subtle)] font-semibold text-sm text-[var(--text-primary)]">
            Bank Statement Ledger Feed ({transactions.total})
          </div>
          {transactions.items.length === 0 ? (
            <EmptyState
              title="No statement transactions imported yet"
              description="Import a CSV bank statement feed above to start matching."
            />
          ) : (
            <Table>
              <Thead>
                <Tr>
                  <Th>Date</Th>
                  <Th>Description</Th>
                  <Th>Reference</Th>
                  <Th align="right">Amount</Th>
                  <Th>Status</Th>
                </Tr>
              </Thead>
              <Tbody>
                {transactions.items.map((tx) => (
                  <Tr key={tx.id} className="hover:bg-[var(--bg-hover)] transition-colors">
                    <Td className="font-mono text-xs">{tx.transaction_date}</Td>
                    <Td>{tx.description}</Td>
                    <Td className="font-mono text-xs text-[var(--text-muted)]">
                      {tx.reference ?? "—"}
                    </Td>
                    <Td
                      align="right"
                      className={`font-mono font-medium tabular-nums ${
                        Number(tx.amount) >= 0
                          ? "text-emerald-600 dark:text-emerald-400"
                          : "text-rose-600 dark:text-rose-400"
                      }`}
                    >
                      {tx.amount} {tx.currency_code}
                    </Td>
                    <Td>
                      <Badge variant={statusBadgeVariant(tx.status)} dot>
                        {tx.status}
                      </Badge>
                    </Td>
                  </Tr>
                ))}
              </Tbody>
            </Table>
          )}
        </TableContainer>
      )}

      <BankRulesPanel orgId={activeOrgId} selectedBankId={selectedBankId} />
    </div>
  );
}
