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
      <div className="p-8 bg-white rounded-xl border border-slate-200 text-sm text-slate-500">
        Select or create an active company to manage bank accounts and reconciliations.
      </div>
    );
  }

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-2xl font-bold text-slate-900">Banking & Bank Reconciliation</h1>
          <p className="text-sm text-slate-500 mt-1">
            {activeOrg?.name} ({activeOrg?.functional_currency}) — Import bank statements, match
            posted GL lines, record bank fee/interest journals, and reconcile balances
          </p>
        </div>

        {hasPermission("banking:manage") && (
          <div className="flex flex-wrap gap-2">
            <button
              type="button"
              onClick={() => {
                setBankCurrency(activeOrg?.functional_currency ?? "USD");
                setShowNewBank((v) => !v);
              }}
              className="inline-flex items-center gap-1.5 px-3 py-2 rounded-lg border border-slate-300 bg-white hover:bg-slate-50 text-sm font-medium text-slate-700"
            >
              <Plus className="w-4 h-4" />
              New Bank Account
            </button>
            {selectedBankId && (
              <>
                <button
                  type="button"
                  onClick={() => setShowImport((v) => !v)}
                  className="inline-flex items-center gap-1.5 px-3 py-2 rounded-lg border border-slate-300 bg-white hover:bg-slate-50 text-sm font-medium text-slate-700"
                >
                  <Upload className="w-4 h-4" />
                  Import CSV Statement
                </button>
                <button
                  type="button"
                  onClick={() => setShowStartRecon((v) => !v)}
                  className="inline-flex items-center gap-2 px-4 py-2 rounded-lg bg-brand-600 hover:bg-brand-700 text-white text-sm font-medium"
                >
                  <Landmark className="w-4 h-4" />
                  Start Reconciliation
                </button>
              </>
            )}
          </div>
        )}
      </div>

      {notice && (
        <div className="p-3 rounded-lg bg-emerald-50 border border-emerald-200 text-sm text-emerald-800">
          {notice}
        </div>
      )}
      {errorMsg && (
        <div className="p-3 rounded-lg bg-red-50 border border-red-200 text-sm text-red-700">
          {errorMsg}
        </div>
      )}

      {showNewBank && (
        <div className="bg-white rounded-xl border border-slate-200 p-6 space-y-4">
          <h2 className="text-base font-semibold text-slate-900">Add Bank Account</h2>
          <div className="grid grid-cols-1 md:grid-cols-4 gap-3">
            <input
              placeholder="Code (e.g. BANK-CHK)"
              value={bankCode}
              onChange={(e) => setBankCode(e.target.value)}
              className="px-3 py-2 border border-slate-300 rounded-lg text-sm uppercase"
            />
            <input
              placeholder="Account Name (Operating Checking)"
              value={bankAccountName}
              onChange={(e) => setBankAccountName(e.target.value)}
              className="px-3 py-2 border border-slate-300 rounded-lg text-sm"
            />
            <input
              placeholder="Bank Name (Mercury / Chase)"
              value={bankInstitution}
              onChange={(e) => setBankInstitution(e.target.value)}
              className="px-3 py-2 border border-slate-300 rounded-lg text-sm"
            />
            <input
              placeholder="Last 4 digits (e.g. 4821)"
              value={bankLast4}
              onChange={(e) => setBankLast4(e.target.value)}
              className="px-3 py-2 border border-slate-300 rounded-lg text-sm font-mono"
            />
            <select
              value={bankCurrency || activeOrg?.functional_currency || "USD"}
              onChange={(e) => setBankCurrency(e.target.value)}
              className="px-3 py-2 border border-slate-300 rounded-lg text-sm bg-white"
            >
              {currencies?.map((c) => (
                <option key={c.code} value={c.code}>
                  {c.code} — {c.name}
                </option>
              ))}
            </select>
            <select
              value={bankGlAccountId}
              onChange={(e) => setBankGlAccountId(e.target.value)}
              className="px-3 py-2 border border-slate-300 rounded-lg text-sm bg-white"
            >
              <option value="">Default Cash GL (1010)</option>
              {assetAccounts.map((a) => (
                <option key={a.id} value={a.id}>
                  {a.code} — {a.name}
                </option>
              ))}
            </select>
            <input
              placeholder="Opening Balance (0.00)"
              value={bankOpeningBal}
              onChange={(e) => setBankOpeningBal(e.target.value)}
              className="px-3 py-2 border border-slate-300 rounded-lg text-sm font-mono"
            />
          </div>
          <div className="flex justify-end gap-2">
            <button
              type="button"
              onClick={() => setShowNewBank(false)}
              className="px-3 py-1.5 rounded-lg border border-slate-300 text-sm"
            >
              Cancel
            </button>
            <button
              type="button"
              disabled={createBankMutation.isPending}
              onClick={() => createBankMutation.mutate()}
              className="px-4 py-1.5 rounded-lg bg-brand-600 text-white text-sm font-medium"
            >
              Create Bank Account
            </button>
          </div>
        </div>
      )}

      {showImport && selectedBankId && (
        <div className="bg-white rounded-xl border border-slate-200 p-6 space-y-3">
          <h2 className="text-base font-semibold text-slate-900">
            Import Bank Statement CSV (Automatic Duplicate Detection)
          </h2>
          <p className="text-xs text-slate-500">
            Format: <code>date,description,amount,reference</code> (positive = deposit, negative =
            withdrawal) or <code>date,description,debit,credit,reference</code>.
          </p>
          <textarea
            rows={5}
            value={csvContent}
            onChange={(e) => setCsvContent(e.target.value)}
            className="w-full p-3 border border-slate-300 rounded-lg font-mono text-xs"
          />
          <div className="flex justify-end gap-2">
            <button
              type="button"
              onClick={() => setShowImport(false)}
              className="px-3 py-1.5 rounded-lg border border-slate-300 text-sm"
            >
              Cancel
            </button>
            <button
              type="button"
              disabled={importMutation.isPending}
              onClick={() => importMutation.mutate()}
              className="px-4 py-1.5 rounded-lg bg-brand-600 text-white text-sm font-medium"
            >
              Import Transactions
            </button>
          </div>
        </div>
      )}

      {showStartRecon && selectedBankId && (
        <div className="bg-white rounded-xl border border-slate-200 p-6 space-y-3">
          <h2 className="text-base font-semibold text-slate-900">Start Bank Reconciliation</h2>
          <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
            <div>
              <label className="block text-xs font-medium text-slate-700 mb-1">
                Statement Start Date
              </label>
              <input
                type="date"
                value={reconStartDate}
                onChange={(e) => setReconStartDate(e.target.value)}
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700 mb-1">
                Statement End Date
              </label>
              <input
                type="date"
                value={reconEndDate}
                onChange={(e) => setReconEndDate(e.target.value)}
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700 mb-1">
                Statement Ending Balance
              </label>
              <input
                placeholder="e.g. 255000.00"
                value={reconEndingBalance}
                onChange={(e) => setReconEndingBalance(e.target.value)}
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm font-mono"
              />
            </div>
          </div>
          <div className="flex justify-end gap-2">
            <button
              type="button"
              onClick={() => setShowStartRecon(false)}
              className="px-3 py-1.5 rounded-lg border border-slate-300 text-sm"
            >
              Cancel
            </button>
            <button
              type="button"
              disabled={startReconMutation.isPending}
              onClick={() => startReconMutation.mutate()}
              className="px-4 py-1.5 rounded-lg bg-brand-600 text-white text-sm font-medium"
            >
              Begin Session
            </button>
          </div>
        </div>
      )}

      <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
        <div className="bg-white rounded-xl border border-slate-200 p-4 flex items-center justify-between gap-3">
          <div className="min-w-0 flex-1">
            <label className="block text-xs font-medium text-slate-500 mb-1">Bank Account</label>
            <select
              aria-label="Bank Account"
              value={selectedBankId}
              onChange={(e) => {
                setSelectedBankId(e.target.value);
                setSelectedReconId("");
              }}
              className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm bg-white font-medium"
            >
              <option value="">Select bank account...</option>
              {bankAccounts?.map((ba) => (
                <option key={ba.id} value={ba.id}>
                  {ba.account_code} — {ba.account_name} ({ba.bank_name} · {ba.currency_code} · GL{" "}
                  {ba.gl_account_code})
                </option>
              ))}
            </select>
          </div>
        </div>

        <div className="bg-white rounded-xl border border-slate-200 p-4 flex items-center justify-between gap-3">
          <div className="min-w-0 flex-1">
            <label className="block text-xs font-medium text-slate-500 mb-1">
              Reconciliation Session / History
            </label>
            <select
              aria-label="Reconciliation Session"
              value={selectedReconId}
              onChange={(e) => setSelectedReconId(e.target.value)}
              className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm bg-white font-medium"
            >
              <option value="">Select reconciliation...</option>
              {reconciliations?.map((r) => (
                <option key={r.id} value={r.id}>
                  {r.statement_start_date} → {r.statement_end_date} · Ending {r.statement_ending_balance}{" "}
                  ({r.status})
                </option>
              ))}
            </select>
          </div>
        </div>
      </div>

      {reconDetail && (
        <div className="space-y-4">
          <div className="grid grid-cols-1 md:grid-cols-4 gap-4">
            <div className="bg-white rounded-xl border border-slate-200 p-4">
              <div className="text-xs text-slate-500">Opening Balance</div>
              <div className="mt-1 text-lg font-bold font-mono">
                {reconDetail.opening_balance} {reconDetail.bank_account.currency_code}
              </div>
            </div>
            <div className="bg-white rounded-xl border border-slate-200 p-4">
              <div className="text-xs text-slate-500">Statement Ending Balance</div>
              <div className="mt-1 text-lg font-bold font-mono">
                {reconDetail.statement_ending_balance} {reconDetail.bank_account.currency_code}
              </div>
            </div>
            <div className="bg-white rounded-xl border border-slate-200 p-4">
              <div className="text-xs text-slate-500">Cleared Balance</div>
              <div className="mt-1 text-lg font-bold font-mono text-brand-700">
                {reconDetail.cleared_balance} {reconDetail.bank_account.currency_code}
              </div>
            </div>
            <div className="bg-white rounded-xl border border-slate-200 p-4">
              <div className="text-xs text-slate-500">Difference ({reconDetail.status})</div>
              <div
                className={`mt-1 text-lg font-bold font-mono ${
                  Number(reconDetail.difference) === 0 ? "text-emerald-700" : "text-amber-700"
                }`}
              >
                {reconDetail.difference} {reconDetail.bank_account.currency_code}
              </div>
            </div>
          </div>

          {reconDetail.status === "in_progress" && hasPermission("banking:manage") && (
            <div className="flex flex-wrap items-center justify-between gap-3 bg-white rounded-xl border border-slate-200 p-4">
              <div className="flex flex-wrap gap-2">
                <button
                  type="button"
                  onClick={() => autoMatchMutation.mutate()}
                  className="inline-flex items-center gap-1.5 px-3 py-2 rounded-lg bg-slate-900 text-white text-xs font-medium"
                >
                  <Sparkles className="w-3.5 h-3.5" />
                  Auto-Match Exact Items
                </button>
                <button
                  type="button"
                  disabled={!selectedBankTxId || !selectedGlLineId}
                  onClick={() => matchPairMutation.mutate()}
                  className="inline-flex items-center gap-1.5 px-3 py-2 rounded-lg bg-brand-600 text-white text-xs font-medium disabled:opacity-50"
                >
                  <Link2 className="w-3.5 h-3.5" />
                  Match Selected Pair
                </button>
                <input
                  placeholder="Optional partial amt"
                  value={partialMatchAmt}
                  onChange={(e) => setPartialMatchAmt(e.target.value)}
                  className="w-36 px-2.5 py-1.5 border border-slate-300 rounded-lg text-xs font-mono"
                />
                <button
                  type="button"
                  onClick={() => {
                    if (!adjOffsetId && adjustmentAccounts[0]) {
                      const bankCharge = adjustmentAccounts.find((a) => a.code === "6900");
                      setAdjOffsetId((bankCharge ?? adjustmentAccounts[0]).id);
                    }
                    setShowAdjustment((v) => !v);
                  }}
                  className="inline-flex items-center gap-1.5 px-3 py-2 rounded-lg border border-slate-300 text-slate-700 text-xs font-medium"
                >
                  <RefreshCw className="w-3.5 h-3.5" />
                  Post Fee / Interest Adjustment
                </button>
              </div>

              <button
                type="button"
                disabled={Number(reconDetail.difference) !== 0 || completeMutation.isPending}
                onClick={() => completeMutation.mutate()}
                className="inline-flex items-center gap-1.5 px-4 py-2 rounded-lg bg-emerald-600 hover:bg-emerald-700 text-white text-xs font-semibold disabled:opacity-50"
              >
                <CheckCircle2 className="w-4 h-4" />
                Complete Reconciliation
              </button>
            </div>
          )}

          {showAdjustment && reconDetail.status === "in_progress" && (
            <div className="bg-white rounded-xl border border-slate-200 p-5 space-y-3">
              <h3 className="text-sm font-semibold text-slate-900">
                Post Double-Entry Reconciliation Adjustment (Audit-Safe)
              </h3>
              <div className="grid grid-cols-1 md:grid-cols-4 gap-3">
                <input
                  type="date"
                  value={adjDate}
                  onChange={(e) => setAdjDate(e.target.value)}
                  className="px-3 py-2 border border-slate-300 rounded-lg text-sm"
                />
                <input
                  placeholder="Signed Amount (-25.00 or +15.00)"
                  value={adjAmount}
                  onChange={(e) => setAdjAmount(e.target.value)}
                  className="px-3 py-2 border border-slate-300 rounded-lg text-sm font-mono"
                />
                <select
                  value={adjOffsetId}
                  onChange={(e) => setAdjOffsetId(e.target.value)}
                  className="px-3 py-2 border border-slate-300 rounded-lg text-sm bg-white"
                >
                  <option value="">Select offset GL account...</option>
                  {adjustmentAccounts.map((a) => (
                    <option key={a.id} value={a.id}>
                      {a.code} — {a.name}
                    </option>
                  ))}
                </select>
                <input
                  placeholder="Description"
                  value={adjDescription}
                  onChange={(e) => setAdjDescription(e.target.value)}
                  className="px-3 py-2 border border-slate-300 rounded-lg text-sm"
                />
              </div>
              <div className="flex items-center justify-between gap-2">
                <input
                  placeholder="Optional reference"
                  value={adjReference}
                  onChange={(e) => setAdjReference(e.target.value)}
                  className="px-3 py-1.5 border border-slate-300 rounded-lg text-xs"
                />
                <div className="flex gap-2">
                  <button
                    type="button"
                    onClick={() => setShowAdjustment(false)}
                    className="px-3 py-1.5 rounded-lg border border-slate-300 text-xs"
                  >
                    Cancel
                  </button>
                  <button
                    type="button"
                    onClick={() => adjustmentMutation.mutate()}
                    className="px-4 py-1.5 rounded-lg bg-brand-600 text-white text-xs font-medium"
                  >
                    Post Adjustment Journal
                  </button>
                </div>
              </div>
            </div>
          )}

          <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
            <div className="bg-white rounded-xl border border-slate-200 overflow-hidden">
              <div className="px-4 py-3 bg-slate-50 border-b border-slate-200 font-semibold text-sm text-slate-800">
                Unmatched Bank Statement Lines ({reconDetail.unmatched_bank_transactions.length})
              </div>
              <div className="divide-y divide-slate-100 max-h-80 overflow-y-auto">
                {reconDetail.unmatched_bank_transactions.map((bt) => (
                  <button
                    key={bt.id}
                    type="button"
                    onClick={() => setSelectedBankTxId(bt.id === selectedBankTxId ? "" : bt.id)}
                    className={`w-full text-left px-4 py-3 flex items-center justify-between gap-3 hover:bg-slate-50 ${
                      selectedBankTxId === bt.id ? "bg-brand-50" : ""
                    }`}
                  >
                    <div>
                      <div className="text-sm font-medium text-slate-900">{bt.description}</div>
                      <div className="text-xs text-slate-500">
                        {bt.transaction_date} {bt.reference ? `· ${bt.reference}` : ""}
                      </div>
                    </div>
                    <div
                      className={`font-mono text-sm font-semibold ${
                        Number(bt.amount) >= 0 ? "text-emerald-700" : "text-red-700"
                      }`}
                    >
                      {bt.amount}
                    </div>
                  </button>
                ))}
                {reconDetail.unmatched_bank_transactions.length === 0 && (
                  <div className="p-6 text-center text-xs text-slate-500">
                    All bank statement lines up to {reconDetail.statement_end_date} are matched.
                  </div>
                )}
              </div>
            </div>

            <div className="bg-white rounded-xl border border-slate-200 overflow-hidden">
              <div className="px-4 py-3 bg-slate-50 border-b border-slate-200 font-semibold text-sm text-slate-800">
                Unreconciled Posted GL Entries ({reconDetail.unreconciled_gl_lines.length})
              </div>
              <div className="divide-y divide-slate-100 max-h-80 overflow-y-auto">
                {reconDetail.unreconciled_gl_lines.map((gl) => (
                  <button
                    key={gl.journal_line_id}
                    type="button"
                    onClick={() =>
                      setSelectedGlLineId(
                        gl.journal_line_id === selectedGlLineId ? "" : gl.journal_line_id
                      )
                    }
                    className={`w-full text-left px-4 py-3 flex items-center justify-between gap-3 hover:bg-slate-50 ${
                      selectedGlLineId === gl.journal_line_id ? "bg-brand-50" : ""
                    }`}
                  >
                    <div>
                      <div className="text-sm font-medium text-slate-900">{gl.description}</div>
                      <div className="text-xs text-slate-500">
                        {gl.journal_number} · {gl.posting_date}
                      </div>
                    </div>
                    <div
                      className={`font-mono text-sm font-semibold ${
                        Number(gl.signed_amount) >= 0 ? "text-emerald-700" : "text-red-700"
                      }`}
                    >
                      {gl.signed_amount}
                    </div>
                  </button>
                ))}
                {reconDetail.unreconciled_gl_lines.length === 0 && (
                  <div className="p-6 text-center text-xs text-slate-500">
                    No unreconciled posted GL lines remain for this bank account.
                  </div>
                )}
              </div>
            </div>
          </div>

          <div className="bg-white rounded-xl border border-slate-200 overflow-hidden">
            <div className="px-4 py-3 bg-slate-50 border-b border-slate-200 font-semibold text-sm text-slate-800">
              Matched & Reconciled Items ({reconDetail.matches.length})
            </div>
            <table className="w-full text-sm text-left">
              <thead className="bg-slate-50 border-b border-slate-200 text-slate-600">
                <tr>
                  <th className="px-4 py-2.5 font-medium">Bank Date & Description</th>
                  <th className="px-4 py-2.5 font-medium">GL Journal</th>
                  <th className="px-4 py-2.5 font-medium">Match Type</th>
                  <th className="px-4 py-2.5 font-medium text-right">Amount</th>
                  <th className="px-4 py-2.5 font-medium text-right">Action</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100">
                {reconDetail.matches.map((m) => (
                  <tr key={m.id}>
                    <td className="px-4 py-2.5">
                      <div className="font-medium text-slate-900">{m.bank_description}</div>
                      <div className="text-xs text-slate-500">{m.bank_transaction_date}</div>
                    </td>
                    <td className="px-4 py-2.5">
                      <div className="font-mono text-xs">{m.journal_number}</div>
                      <div className="text-xs text-slate-500">{m.journal_description}</div>
                    </td>
                    <td className="px-4 py-2.5">
                      <span className="px-2 py-0.5 rounded bg-slate-100 text-xs">{m.match_type}</span>
                    </td>
                    <td className="px-4 py-2.5 font-mono text-right">{m.matched_amount}</td>
                    <td className="px-4 py-2.5 text-right">
                      {reconDetail.status === "in_progress" && hasPermission("banking:manage") && (
                        <button
                          type="button"
                          onClick={() => unmatchMutation.mutate(m.id)}
                          className="inline-flex items-center gap-1 text-xs text-red-600 hover:underline"
                        >
                          <Link2Off className="w-3.5 h-3.5" />
                          Unmatch
                        </button>
                      )}
                    </td>
                  </tr>
                ))}
                {reconDetail.matches.length === 0 && (
                  <tr>
                    <td colSpan={5} className="px-4 py-6 text-center text-xs text-slate-500">
                      No matched items yet. Run Auto-Match or select a Bank + GL pair above.
                    </td>
                  </tr>
                )}
              </tbody>
            </table>
          </div>
        </div>
      )}

      {selectedBankId && transactions && (
        <div className="bg-white rounded-xl border border-slate-200 overflow-hidden">
          <div className="px-4 py-3 bg-slate-50 border-b border-slate-200 font-semibold text-sm text-slate-800">
            Bank Statement Ledger Feed ({transactions.total})
          </div>
          <table className="w-full text-sm text-left">
            <thead className="bg-slate-50 border-b border-slate-200 text-slate-600">
              <tr>
                <th className="px-4 py-2.5 font-medium">Date</th>
                <th className="px-4 py-2.5 font-medium">Description</th>
                <th className="px-4 py-2.5 font-medium">Reference</th>
                <th className="px-4 py-2.5 font-medium text-right">Amount</th>
                <th className="px-4 py-2.5 font-medium">Status</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100">
              {transactions.items.map((tx) => (
                <tr key={tx.id}>
                  <td className="px-4 py-2.5 font-mono text-xs">{tx.transaction_date}</td>
                  <td className="px-4 py-2.5">{tx.description}</td>
                  <td className="px-4 py-2.5 font-mono text-xs text-slate-500">
                    {tx.reference ?? "—"}
                  </td>
                  <td
                    className={`px-4 py-2.5 font-mono text-right font-medium ${
                      Number(tx.amount) >= 0 ? "text-emerald-700" : "text-red-700"
                    }`}
                  >
                    {tx.amount} {tx.currency_code}
                  </td>
                  <td className="px-4 py-2.5">
                    <span
                      className={`px-2 py-0.5 rounded-full text-xs font-medium ${
                        tx.status === "reconciled"
                          ? "bg-emerald-50 text-emerald-700"
                          : tx.status === "matched"
                          ? "bg-blue-50 text-blue-700"
                          : "bg-slate-100 text-slate-700"
                      }`}
                    >
                      {tx.status}
                    </span>
                  </td>
                </tr>
              ))}
              {transactions.items.length === 0 && (
                <tr>
                  <td colSpan={5} className="px-4 py-8 text-center text-xs text-slate-500">
                    No statement transactions imported yet.
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
      )}

      <BankRulesPanel orgId={activeOrgId} selectedBankId={selectedBankId} />
    </div>
  );
}
