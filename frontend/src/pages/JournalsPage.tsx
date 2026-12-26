import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { CheckCircle2, Plus, RotateCcw, Send, Trash2 } from "lucide-react";
import { api, ApiError } from "../services/api";
import { useActiveOrg } from "../hooks/useActiveOrg";
import { useAuth } from "../hooks/useAuth";
import type { JournalEntryDetail } from "../types/api";

interface DraftLine {
  account_id: string;
  description: string;
  debit_amount: string;
  credit_amount: string;
}

export function JournalsPage({ embedded = false }: { embedded?: boolean }) {
  const { activeOrg, activeOrgId } = useActiveOrg();
  const { hasPermission } = useAuth();
  const queryClient = useQueryClient();

  const [statusFilter, setStatusFilter] = useState("");
  const [showCreate, setShowCreate] = useState(false);
  const [selectedDetail, setSelectedDetail] = useState<JournalEntryDetail | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const [txDate, setTxDate] = useState("2026-12-26");
  const [currencyCode, setCurrencyCode] = useState("");
  const [exchangeRate, setExchangeRate] = useState("");
  const [reference, setReference] = useState("");
  const [description, setDescription] = useState("");
  const [lines, setLines] = useState<DraftLine[]>([
    { account_id: "", description: "", debit_amount: "0.00", credit_amount: "0.00" },
    { account_id: "", description: "", debit_amount: "0.00", credit_amount: "0.00" },
  ]);

  const { data: currencies } = useQuery({
    queryKey: ["currencies"],
    queryFn: api.listCurrencies,
  });

  const { data: journals } = useQuery({
    queryKey: ["journals", activeOrgId, { statusFilter }],
    queryFn: () =>
      api.listJournals(activeOrgId!, { status: statusFilter || undefined }),
    enabled: Boolean(activeOrgId),
  });

  const { data: accounts } = useQuery({
    queryKey: ["accounts", activeOrgId, { is_active: true }],
    queryFn: () => api.listAccounts(activeOrgId!, { is_active: true }),
    enabled: Boolean(activeOrgId),
  });

  const invalidateAll = () => {
    queryClient.invalidateQueries({ queryKey: ["journals", activeOrgId] });
    queryClient.invalidateQueries({ queryKey: ["ledger", activeOrgId] });
    queryClient.invalidateQueries({ queryKey: ["trial-balance", activeOrgId] });
    queryClient.invalidateQueries({ queryKey: ["accounting-summary", activeOrgId] });
  };

  const createMutation = useMutation({
    mutationFn: () =>
      api.createJournal(activeOrgId!, {
        transaction_date: txDate,
        posting_date: txDate,
        currency_code: currencyCode || activeOrg?.functional_currency,
        exchange_rate: exchangeRate.trim() || undefined,
        reference_number: reference || undefined,
        description,
        lines,
      }),
    onSuccess: (created) => {
      setErrorMsg(null);
      setShowCreate(false);
      setDescription("");
      setReference("");
      setSelectedDetail(created);
      invalidateAll();
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Failed to create journal"),
  });

  const actionMutation = useMutation({
    mutationFn: async ({
      id,
      action,
    }: {
      id: string;
      action: "submit" | "approve" | "post" | "reverse" | "delete";
    }) => {
      if (action === "submit") return api.submitJournal(activeOrgId!, id);
      if (action === "approve") return api.approveJournal(activeOrgId!, id);
      if (action === "post") return api.postJournal(activeOrgId!, id);
      if (action === "reverse") return api.reverseJournal(activeOrgId!, id, {});
      return api.deleteDraftJournal(activeOrgId!, id);
    },
    onSuccess: () => {
      setErrorMsg(null);
      setSelectedDetail(null);
      invalidateAll();
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Journal action failed"),
  });

  const inspectJournal = async (id: string) => {
    if (!activeOrgId) return;
    const detail = await api.getJournal(activeOrgId, id);
    setSelectedDetail(detail);
  };

  const updateLine = (idx: number, patch: Partial<DraftLine>) => {
    setLines((prev) => prev.map((l, i) => (i === idx ? { ...l, ...patch } : l)));
  };

  if (!activeOrgId) {
    return (
      <div className="p-8 bg-white rounded-xl border border-slate-200 text-sm text-slate-500">
        Select an active organization to manage double-entry journals.
      </div>
    );
  }

  return (
    <div className="space-y-6">
      {!embedded && (
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div>
            <h1 className="text-2xl font-bold text-slate-900">Double-Entry Journal Entries</h1>
            <p className="text-sm text-slate-500 mt-1">
              {activeOrg?.name} ({activeOrg?.functional_currency}) — Every posted journal enforces Total Debits = Total Credits
            </p>
          </div>

          <div className="flex gap-2">
            <select
              value={statusFilter}
              onChange={(e) => setStatusFilter(e.target.value)}
              className="px-3 py-2 bg-white border border-slate-300 rounded-lg text-sm"
            >
              <option value="">All Statuses</option>
              <option value="draft">Draft</option>
              <option value="pending_approval">Pending Approval</option>
              <option value="approved">Approved</option>
              <option value="posted">Posted</option>
              <option value="reversed">Reversed</option>
            </select>

            {hasPermission("journal:create") && (
              <button
                type="button"
                onClick={() => {
                  setErrorMsg(null);
                  setShowCreate((v) => !v);
                }}
                className="inline-flex items-center gap-2 px-4 py-2 rounded-lg bg-brand-600 hover:bg-brand-700 text-white text-sm font-medium"
              >
                <Plus className="w-4 h-4" />
                New Journal Entry
              </button>
            )}
          </div>
        </div>
      )}
      {embedded && (
        <div className="flex flex-wrap items-center justify-between gap-2">
          <select
            value={statusFilter}
            onChange={(e) => setStatusFilter(e.target.value)}
            className="px-3 py-2 bg-white border border-slate-300 rounded-lg text-sm"
          >
            <option value="">All Statuses</option>
            <option value="draft">Draft</option>
            <option value="pending_approval">Pending Approval</option>
            <option value="approved">Approved</option>
            <option value="posted">Posted</option>
            <option value="reversed">Reversed</option>
          </select>

          {hasPermission("journal:create") && (
            <button
              type="button"
              onClick={() => {
                setErrorMsg(null);
                setShowCreate((v) => !v);
              }}
              className="inline-flex items-center gap-2 px-4 py-2 rounded-lg bg-brand-600 hover:bg-brand-700 text-white text-sm font-medium"
            >
              <Plus className="w-4 h-4" />
              New Journal Entry
            </button>
          )}
        </div>
      )}

      {errorMsg && (
        <div className="p-3 rounded-lg bg-red-50 border border-red-200 text-sm text-red-700">
          {errorMsg}
        </div>
      )}

      {showCreate && (
        <div className="bg-white rounded-xl border border-slate-200 p-6 space-y-4">
          <h2 className="text-base font-semibold text-slate-900">Create Double-Entry Journal</h2>
          <div className="grid grid-cols-1 md:grid-cols-5 gap-4">
            <div>
              <label className="block text-xs font-medium text-slate-700 mb-1">Posting Date</label>
              <input
                type="date"
                value={txDate}
                onChange={(e) => setTxDate(e.target.value)}
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700 mb-1">Currency</label>
              <select
                value={currencyCode || activeOrg?.functional_currency || "USD"}
                onChange={async (e) => {
                  const next = e.target.value;
                  setCurrencyCode(next);
                  if (activeOrg && next !== activeOrg.functional_currency) {
                    const resolved = await api
                      .lookupExchangeRate(activeOrg.id, next, activeOrg.functional_currency, txDate)
                      .catch(() => null);
                    if (resolved) setExchangeRate(resolved.rate);
                  } else {
                    setExchangeRate("1");
                  }
                }}
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm bg-white"
              >
                {currencies?.map((c) => (
                  <option key={c.code} value={c.code}>
                    {c.code}
                  </option>
                ))}
              </select>
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700 mb-1">
                FX Rate (to {activeOrg?.functional_currency})
              </label>
              <input
                type="text"
                value={exchangeRate}
                onChange={(e) => setExchangeRate(e.target.value)}
                placeholder="Auto"
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm font-mono"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700 mb-1">Reference</label>
              <input
                value={reference}
                onChange={(e) => setReference(e.target.value)}
                placeholder="INV-2026-201"
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700 mb-1">Description</label>
              <input
                value={description}
                onChange={(e) => setDescription(e.target.value)}
                placeholder="Record revenue / expense accrual"
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm"
              />
            </div>
          </div>

          <div className="space-y-2">
            <div className="text-xs font-medium text-slate-700">
              Journal Lines (strictly one positive Debit or Credit per line)
            </div>
            {lines.map((line, idx) => (
              <div key={idx} className="grid grid-cols-1 md:grid-cols-12 gap-2 items-center">
                <select
                  value={line.account_id}
                  onChange={(e) => updateLine(idx, { account_id: e.target.value })}
                  className="md:col-span-4 px-3 py-2 border border-slate-300 rounded-lg text-sm bg-white"
                >
                  <option value="">Select Account...</option>
                  {accounts?.items.map((a) => (
                    <option key={a.id} value={a.id}>
                      {a.code} — {a.name}
                    </option>
                  ))}
                </select>
                <input
                  value={line.description}
                  onChange={(e) => updateLine(idx, { description: e.target.value })}
                  placeholder="Line memo"
                  className="md:col-span-4 px-3 py-2 border border-slate-300 rounded-lg text-sm"
                />
                <input
                  type="text"
                  value={line.debit_amount}
                  onChange={(e) => updateLine(idx, { debit_amount: e.target.value })}
                  placeholder="Debit"
                  className="md:col-span-2 px-3 py-2 border border-slate-300 rounded-lg text-sm font-mono text-right"
                />
                <input
                  type="text"
                  value={line.credit_amount}
                  onChange={(e) => updateLine(idx, { credit_amount: e.target.value })}
                  placeholder="Credit"
                  className="md:col-span-2 px-3 py-2 border border-slate-300 rounded-lg text-sm font-mono text-right"
                />
              </div>
            ))}
          </div>

          <div className="flex items-center justify-between pt-2">
            <button
              type="button"
              onClick={() =>
                setLines((prev) => [
                  ...prev,
                  { account_id: "", description: "", debit_amount: "0.00", credit_amount: "0.00" },
                ])
              }
              className="text-xs text-brand-600 hover:underline font-medium"
            >
              + Add Journal Line
            </button>

            <div className="flex gap-2">
              <button
                type="button"
                onClick={() => setShowCreate(false)}
                className="px-3 py-2 rounded-lg border border-slate-300 text-sm"
              >
                Cancel
              </button>
              <button
                type="button"
                disabled={createMutation.isPending}
                onClick={() => createMutation.mutate()}
                className="px-4 py-2 rounded-lg bg-brand-600 text-white text-sm font-medium"
              >
                Save Draft Journal
              </button>
            </div>
          </div>
        </div>
      )}

      {selectedDetail && (
        <div className="bg-white rounded-xl border-2 border-brand-500 p-6 space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <div className="font-mono text-xs text-slate-500">
                {selectedDetail.journal_number} · {selectedDetail.posting_date} · {selectedDetail.status.toUpperCase()}
              </div>
              <h3 className="text-lg font-semibold text-slate-900">{selectedDetail.description}</h3>
            </div>
            <button
              type="button"
              onClick={() => setSelectedDetail(null)}
              className="text-xs text-slate-500 hover:underline"
            >
              Close
            </button>
          </div>
          <table className="w-full text-sm text-left">
            <thead className="bg-slate-50 border-y border-slate-200 text-slate-600">
              <tr>
                <th className="px-4 py-2">#</th>
                <th className="px-4 py-2">Account</th>
                <th className="px-4 py-2">Memo</th>
                <th className="px-4 py-2 text-right">Debit</th>
                <th className="px-4 py-2 text-right">Credit</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100">
              {selectedDetail.lines.map((l) => (
                <tr key={l.id}>
                  <td className="px-4 py-2 text-xs text-slate-400">{l.line_number}</td>
                  <td className="px-4 py-2 font-medium">
                    <span className="font-mono text-xs text-slate-500 mr-2">{l.account_code}</span>
                    {l.account_name}
                  </td>
                  <td className="px-4 py-2 text-slate-600">{l.description}</td>
                  <td className="px-4 py-2 font-mono text-right">{l.functional_debit}</td>
                  <td className="px-4 py-2 font-mono text-right">{l.functional_credit}</td>
                </tr>
              ))}
            </tbody>
            <tfoot className="bg-slate-50 font-semibold border-t border-slate-200">
              <tr>
                <td colSpan={3} className="px-4 py-2 text-right">
                  Total ({selectedDetail.currency_code})
                </td>
                <td className="px-4 py-2 font-mono text-right">{selectedDetail.total_debit}</td>
                <td className="px-4 py-2 font-mono text-right">{selectedDetail.total_credit}</td>
              </tr>
            </tfoot>
          </table>
        </div>
      )}

      <div className="bg-white rounded-xl border border-slate-200 overflow-hidden">
        <table className="w-full text-sm text-left">
          <thead className="bg-slate-50 border-b border-slate-200 text-slate-600">
            <tr>
              <th className="px-5 py-3 font-medium">Journal #</th>
              <th className="px-5 py-3 font-medium">Date</th>
              <th className="px-5 py-3 font-medium">Description</th>
              <th className="px-5 py-3 font-medium text-right">Total Debit / Credit</th>
              <th className="px-5 py-3 font-medium">Status</th>
              <th className="px-5 py-3 font-medium text-right">Workflow</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-100">
            {journals?.items.map((j) => (
              <tr key={j.id} className="hover:bg-slate-50">
                <td className="px-5 py-3.5 font-mono text-xs font-semibold">
                  <button
                    type="button"
                    onClick={() => inspectJournal(j.id)}
                    className="text-brand-600 hover:underline"
                  >
                    {j.journal_number}
                  </button>
                </td>
                <td className="px-5 py-3.5 text-xs text-slate-600">{j.posting_date}</td>
                <td className="px-5 py-3.5 text-slate-900">{j.description}</td>
                <td className="px-5 py-3.5 font-mono text-right">
                  {j.total_debit} {j.currency_code}
                </td>
                <td className="px-5 py-3.5">
                  <span
                    className={`px-2 py-0.5 rounded-full text-xs font-medium ${
                      j.status === "posted"
                        ? "bg-emerald-50 text-emerald-700"
                        : j.status === "reversed"
                        ? "bg-slate-100 text-slate-600"
                        : j.status === "approved"
                        ? "bg-blue-50 text-blue-700"
                        : "bg-amber-50 text-amber-700"
                    }`}
                  >
                    {j.status}
                  </span>
                </td>
                <td className="px-5 py-3.5 text-right space-x-2 whitespace-nowrap">
                  {j.status === "draft" && hasPermission("journal:submit") && (
                    <button
                      type="button"
                      onClick={() => actionMutation.mutate({ id: j.id, action: "submit" })}
                      className="inline-flex items-center gap-1 text-xs text-slate-700 hover:underline"
                    >
                      <Send className="w-3 h-3" />
                      Submit
                    </button>
                  )}
                  {(j.status === "draft" || j.status === "pending_approval") &&
                    hasPermission("journal:approve") && (
                      <button
                        type="button"
                        onClick={() => actionMutation.mutate({ id: j.id, action: "approve" })}
                        className="inline-flex items-center gap-1 text-xs text-blue-700 hover:underline"
                      >
                        <CheckCircle2 className="w-3 h-3" />
                        Approve
                      </button>
                    )}
                  {(j.status === "approved" || j.status === "draft") &&
                    hasPermission("journal:post") && (
                      <button
                        type="button"
                        onClick={() => actionMutation.mutate({ id: j.id, action: "post" })}
                        className="text-xs font-semibold text-emerald-700 hover:underline"
                      >
                        Post
                      </button>
                    )}
                  {j.status === "posted" && hasPermission("journal:reverse") && (
                    <button
                      type="button"
                      onClick={() => actionMutation.mutate({ id: j.id, action: "reverse" })}
                      className="inline-flex items-center gap-1 text-xs text-amber-700 hover:underline"
                    >
                      <RotateCcw className="w-3 h-3" />
                      Reverse
                    </button>
                  )}
                  {j.status === "draft" && hasPermission("journal:delete_draft") && (
                    <button
                      type="button"
                      onClick={() => actionMutation.mutate({ id: j.id, action: "delete" })}
                      className="inline-flex items-center gap-1 text-xs text-red-600 hover:underline"
                    >
                      <Trash2 className="w-3 h-3" />
                      Delete
                    </button>
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
}
