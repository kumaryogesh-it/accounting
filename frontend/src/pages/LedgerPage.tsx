import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { CheckCircle2, Search } from "lucide-react";
import { api } from "../services/api";
import { useActiveOrg } from "../hooks/useActiveOrg";

export function LedgerPage() {
  const { activeOrg, activeOrgId } = useActiveOrg();
  const [tab, setTab] = useState<"trial_balance" | "general_ledger">("trial_balance");
  const [asOfDate, setAsOfDate] = useState("");
  const [search, setSearch] = useState("");
  const [accountId, setAccountId] = useState("");

  const { data: tb } = useQuery({
    queryKey: ["trial-balance", activeOrgId, asOfDate],
    queryFn: () => api.getTrialBalance(activeOrgId!, asOfDate || undefined),
    enabled: Boolean(activeOrgId) && tab === "trial_balance",
  });

  const { data: ledger } = useQuery({
    queryKey: ["ledger", activeOrgId, { search, accountId }],
    queryFn: () =>
      api.listLedgerEntries(activeOrgId!, {
        search: search || undefined,
        account_id: accountId || undefined,
      }),
    enabled: Boolean(activeOrgId) && tab === "general_ledger",
  });

  const { data: accounts } = useQuery({
    queryKey: ["accounts", activeOrgId],
    queryFn: () => api.listAccounts(activeOrgId!),
    enabled: Boolean(activeOrgId),
  });

  if (!activeOrgId) {
    return (
      <div className="p-8 bg-white rounded-xl border border-slate-200 text-sm text-slate-500">
        Select an active organization to inspect the General Ledger and Trial Balance.
      </div>
    );
  }

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-2xl font-bold text-slate-900">General Ledger & Trial Balance</h1>
          <p className="text-sm text-slate-500 mt-1">
            {activeOrg?.name} ({activeOrg?.functional_currency}) — Generated strictly from posted accounting entries
          </p>
        </div>

        <div className="flex rounded-lg bg-slate-200/70 p-1">
          <button
            type="button"
            onClick={() => setTab("trial_balance")}
            className={`px-3 py-1.5 rounded-md text-sm font-medium ${
              tab === "trial_balance" ? "bg-white shadow text-slate-900" : "text-slate-600"
            }`}
          >
            Trial Balance
          </button>
          <button
            type="button"
            onClick={() => setTab("general_ledger")}
            className={`px-3 py-1.5 rounded-md text-sm font-medium ${
              tab === "general_ledger" ? "bg-white shadow text-slate-900" : "text-slate-600"
            }`}
          >
            General Ledger
          </button>
        </div>
      </div>

      {tab === "trial_balance" ? (
        <div className="space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-4">
            <div className="flex items-center gap-2">
              <label className="text-xs font-medium text-slate-600">As of Date:</label>
              <input
                type="date"
                value={asOfDate}
                onChange={(e) => setAsOfDate(e.target.value)}
                className="px-3 py-1.5 bg-white border border-slate-300 rounded-lg text-sm"
              />
            </div>

            {tb && (
              <span
                className={`inline-flex items-center gap-1.5 px-3 py-1 rounded-full text-xs font-semibold ${
                  tb.is_balanced
                    ? "bg-emerald-50 text-emerald-700 border border-emerald-200"
                    : "bg-red-50 text-red-700 border border-red-200"
                }`}
              >
                <CheckCircle2 className="w-3.5 h-3.5" />
                {tb.is_balanced ? "Debits = Credits (Balanced)" : "Out of Balance"}
              </span>
            )}
          </div>

          <div className="bg-white rounded-xl border border-slate-200 overflow-hidden">
            <table className="w-full text-sm text-left">
              <thead className="bg-slate-50 border-b border-slate-200 text-slate-600">
                <tr>
                  <th className="px-5 py-3 font-medium">Code</th>
                  <th className="px-5 py-3 font-medium">Account</th>
                  <th className="px-5 py-3 font-medium">Category</th>
                  <th className="px-5 py-3 font-medium text-right">Period Debits</th>
                  <th className="px-5 py-3 font-medium text-right">Period Credits</th>
                  <th className="px-5 py-3 font-medium text-right">Ending Debit</th>
                  <th className="px-5 py-3 font-medium text-right">Ending Credit</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100">
                {tb?.lines.map((line) => (
                  <tr key={line.account_id}>
                    <td className="px-5 py-3 font-mono text-xs">{line.code}</td>
                    <td className="px-5 py-3 font-medium text-slate-900">{line.name}</td>
                    <td className="px-5 py-3 text-xs capitalize text-slate-600">
                      {line.account_type.replace(/_/g, " ")}
                    </td>
                    <td className="px-5 py-3 font-mono text-right">{line.debit_total}</td>
                    <td className="px-5 py-3 font-mono text-right">{line.credit_total}</td>
                    <td className="px-5 py-3 font-mono text-right font-medium">{line.ending_debit}</td>
                    <td className="px-5 py-3 font-mono text-right font-medium">{line.ending_credit}</td>
                  </tr>
                ))}
              </tbody>
              {tb && (
                <tfoot className="bg-slate-50 border-t-2 border-slate-200 font-bold text-slate-900">
                  <tr>
                    <td colSpan={3} className="px-5 py-3 text-right">
                      Totals ({activeOrg?.functional_currency})
                    </td>
                    <td className="px-5 py-3 font-mono text-right">{tb.total_debits}</td>
                    <td className="px-5 py-3 font-mono text-right">{tb.total_credits}</td>
                    <td className="px-5 py-3 font-mono text-right">{tb.total_ending_debits}</td>
                    <td className="px-5 py-3 font-mono text-right">{tb.total_ending_credits}</td>
                  </tr>
                </tfoot>
              )}
            </table>
          </div>
        </div>
      ) : (
        <div className="space-y-4">
          <div className="flex flex-wrap gap-3">
            <div className="relative flex-1 min-w-[220px]">
              <Search className="w-4 h-4 text-slate-400 absolute left-3 top-3" />
              <input
                type="text"
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder="Search by journal #, account, or description..."
                className="w-full pl-9 pr-3 py-2 bg-white border border-slate-300 rounded-lg text-sm"
              />
            </div>
            <select
              value={accountId}
              onChange={(e) => setAccountId(e.target.value)}
              className="px-3 py-2 bg-white border border-slate-300 rounded-lg text-sm"
            >
              <option value="">All Accounts</option>
              {accounts?.items.map((a) => (
                <option key={a.id} value={a.id}>
                  {a.code} — {a.name}
                </option>
              ))}
            </select>
          </div>

          <div className="bg-white rounded-xl border border-slate-200 overflow-hidden">
            <table className="w-full text-sm text-left">
              <thead className="bg-slate-50 border-b border-slate-200 text-slate-600">
                <tr>
                  <th className="px-5 py-3 font-medium">Date</th>
                  <th className="px-5 py-3 font-medium">Journal #</th>
                  <th className="px-5 py-3 font-medium">Account</th>
                  <th className="px-5 py-3 font-medium">Description</th>
                  <th className="px-5 py-3 font-medium text-right">Debit</th>
                  <th className="px-5 py-3 font-medium text-right">Credit</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100">
                {ledger?.items.map((entry) => (
                  <tr key={entry.line_id}>
                    <td className="px-5 py-3 text-xs text-slate-500">{entry.posting_date}</td>
                    <td className="px-5 py-3 font-mono text-xs font-semibold text-brand-600">
                      {entry.journal_number}
                    </td>
                    <td className="px-5 py-3">
                      <span className="font-mono text-xs text-slate-500 mr-1.5">
                        {entry.account_code}
                      </span>
                      <span className="font-medium">{entry.account_name}</span>
                    </td>
                    <td className="px-5 py-3 text-slate-600">
                      {entry.line_description || entry.journal_description}
                    </td>
                    <td className="px-5 py-3 font-mono text-right">{entry.functional_debit}</td>
                    <td className="px-5 py-3 font-mono text-right">{entry.functional_credit}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}
    </div>
  );
}
