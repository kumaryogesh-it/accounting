import { FileText, Search, Users } from "lucide-react";
import type { AgingReport, PartyStatement } from "../types/api";

interface AgingReportViewProps {
  aging?: AgingReport;
  asOfDate: string;
  onAsOfDateChange: (val: string) => void;
  partyLabel: "Customer" | "Supplier";
  documentLabel: "Invoice" | "Bill";
}

export function AgingReportView({
  aging,
  asOfDate,
  onAsOfDateChange,
  partyLabel,
  documentLabel,
}: AgingReportViewProps) {
  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div className="flex items-center gap-2">
          <label className="text-xs font-medium text-slate-600">Aging As Of Date:</label>
          <input
            type="date"
            value={asOfDate}
            onChange={(e) => onAsOfDateChange(e.target.value)}
            className="px-3 py-1.5 bg-white border border-slate-300 rounded-lg text-sm"
          />
        </div>
        {aging && (
          <div className="text-xs text-slate-500">
            Reporting Currency: <strong>{aging.functional_currency}</strong> · Open Documents:{" "}
            <strong>{aging.documents.length}</strong>
          </div>
        )}
      </div>

      <div className="bg-white rounded-xl border border-slate-200 overflow-hidden">
        <div className="px-5 py-3 bg-slate-50 border-b border-slate-200 text-sm font-semibold text-slate-800">
          {partyLabel} Aging Summary ({aging?.functional_currency})
        </div>
        <table className="w-full text-sm text-left">
          <thead className="bg-slate-50 border-b border-slate-200 text-slate-600 text-xs">
            <tr>
              <th className="px-4 py-3 font-medium">{partyLabel}</th>
              <th className="px-4 py-3 font-medium text-right">Open Docs</th>
              <th className="px-4 py-3 font-medium text-right">Current</th>
              <th className="px-4 py-3 font-medium text-right">1–30 Days</th>
              <th className="px-4 py-3 font-medium text-right">31–60 Days</th>
              <th className="px-4 py-3 font-medium text-right">61–90 Days</th>
              <th className="px-4 py-3 font-medium text-right">90+ Days</th>
              <th className="px-4 py-3 font-medium text-right">Total Balance</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-100">
            {aging?.parties.map((p) => (
              <tr key={p.party_id} className="hover:bg-slate-50">
                <td className="px-4 py-3">
                  <div className="font-medium text-slate-900">{p.party_name}</div>
                  <div className="text-xs font-mono text-slate-500">{p.party_code}</div>
                </td>
                <td className="px-4 py-3 text-right">{p.document_count}</td>
                <td className="px-4 py-3 font-mono text-right">{p.buckets.current}</td>
                <td className="px-4 py-3 font-mono text-right text-amber-700">
                  {p.buckets.days_1_30}
                </td>
                <td className="px-4 py-3 font-mono text-right text-amber-700">
                  {p.buckets.days_31_60}
                </td>
                <td className="px-4 py-3 font-mono text-right text-red-700">
                  {p.buckets.days_61_90}
                </td>
                <td className="px-4 py-3 font-mono text-right text-red-700 font-semibold">
                  {p.buckets.days_90_plus}
                </td>
                <td className="px-4 py-3 font-mono text-right font-bold text-slate-900">
                  {p.buckets.total}
                </td>
              </tr>
            ))}
            {(!aging || aging.parties.length === 0) && (
              <tr>
                <td colSpan={8} className="px-4 py-8 text-center text-sm text-slate-500">
                  No open {documentLabel.toLowerCase()} balances as of {asOfDate || "today"}.
                </td>
              </tr>
            )}
          </tbody>
        </table>
      </div>

      <div className="bg-white rounded-xl border border-slate-200 overflow-hidden">
        <div className="px-5 py-3 bg-slate-50 border-b border-slate-200 text-sm font-semibold text-slate-800">
          Open {documentLabel}s Detail
        </div>
        <table className="w-full text-sm text-left">
          <thead className="bg-slate-50 border-b border-slate-200 text-slate-600 text-xs">
            <tr>
              <th className="px-4 py-3 font-medium">{documentLabel} #</th>
              <th className="px-4 py-3 font-medium">{partyLabel}</th>
              <th className="px-4 py-3 font-medium">Due Date</th>
              <th className="px-4 py-3 font-medium">Overdue</th>
              <th className="px-4 py-3 font-medium text-right">Doc Outstanding</th>
              <th className="px-4 py-3 font-medium text-right">
                Functional ({aging?.functional_currency})
              </th>
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-100">
            {aging?.documents.map((d) => (
              <tr key={d.document_id}>
                <td className="px-4 py-3 font-mono text-xs font-semibold">{d.document_number}</td>
                <td className="px-4 py-3">{d.party_name}</td>
                <td className="px-4 py-3 text-xs font-mono">{d.due_date}</td>
                <td className="px-4 py-3">
                  <span
                    className={`px-2 py-0.5 rounded-full text-xs font-medium ${
                      d.days_overdue > 0
                        ? "bg-amber-50 text-amber-800"
                        : "bg-emerald-50 text-emerald-700"
                    }`}
                  >
                    {d.days_overdue > 0 ? `${d.days_overdue}d overdue` : "Current"}
                  </span>
                </td>
                <td className="px-4 py-3 font-mono text-right">
                  {d.outstanding_amount} {d.currency_code}
                </td>
                <td className="px-4 py-3 font-mono text-right font-semibold">
                  {d.functional_outstanding}
                </td>
              </tr>
            ))}
            {(!aging || aging.documents.length === 0) && (
              <tr>
                <td colSpan={6} className="px-4 py-8 text-center text-sm text-slate-500">
                  All {documentLabel.toLowerCase()}s are settled or settled before {asOfDate || "today"}.
                </td>
              </tr>
            )}
          </tbody>
        </table>
      </div>
    </div>
  );
}

export interface PartyRowItem {
  id: string;
  code: string;
  name: string;
  email: string | null;
  payment_terms_days: number;
  currency_code: string | null;
  is_active: boolean;
}

interface PartyDirectoryStatementProps {
  partyLabel: "Customer" | "Supplier";
  parties: PartyRowItem[];
  search: string;
  onSearchChange: (val: string) => void;
  selectedPartyId: string | null;
  onSelectParty: (id: string) => void;
  statement?: PartyStatement;
}

export function PartyDirectoryAndStatement({
  partyLabel,
  parties,
  search,
  onSearchChange,
  selectedPartyId,
  onSelectParty,
  statement,
}: PartyDirectoryStatementProps) {
  return (
    <div className="space-y-4">
      <div className="relative max-w-sm">
        <Search className="w-4 h-4 text-slate-400 absolute left-3 top-2.5" />
        <input
          type="text"
          value={search}
          onChange={(e) => onSearchChange(e.target.value)}
          placeholder={`Search ${partyLabel.toLowerCase()}s by name or code...`}
          className="w-full pl-9 pr-3 py-2 bg-white border border-slate-300 rounded-lg text-sm"
        />
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
        <div className="bg-white rounded-xl border border-slate-200 overflow-hidden">
          <div className="px-4 py-3 bg-slate-50 border-b border-slate-200 text-sm font-semibold text-slate-800 flex items-center gap-2">
            <Users className="w-4 h-4 text-brand-600" />
            {partyLabel} Directory ({parties.length})
          </div>
          <div className="divide-y divide-slate-100">
            {parties.map((p) => (
              <div
                key={p.id}
                className={`px-4 py-3 flex items-center justify-between gap-3 ${
                  selectedPartyId === p.id ? "bg-brand-50" : "hover:bg-slate-50"
                }`}
              >
                <div>
                  <div className="font-medium text-slate-900">{p.name}</div>
                  <div className="text-xs text-slate-500">
                    <span className="font-mono">{p.code}</span> · Net {p.payment_terms_days}d
                    {p.email ? ` · ${p.email}` : ""}
                  </div>
                </div>
                <button
                  type="button"
                  onClick={() => onSelectParty(p.id)}
                  className="inline-flex items-center gap-1 px-2.5 py-1.5 rounded-lg border border-slate-300 bg-white hover:bg-slate-50 text-xs font-medium text-slate-700"
                >
                  <FileText className="w-3.5 h-3.5" />
                  Statement
                </button>
              </div>
            ))}
            {parties.length === 0 && (
              <div className="p-8 text-center text-sm text-slate-500">
                No {partyLabel.toLowerCase()}s found.
              </div>
            )}
          </div>
        </div>

        <div className="bg-white rounded-xl border border-slate-200 p-5 space-y-4">
          <div className="flex items-center gap-2">
            <FileText className="w-4 h-4 text-brand-600" />
            <h3 className="font-semibold text-slate-900">{partyLabel} Account Statement</h3>
          </div>

          {statement ? (
            <div className="space-y-4">
              <div className="grid grid-cols-3 gap-2 bg-slate-50 p-3 rounded-lg text-xs">
                <div>
                  <div className="text-slate-500">Total Billed</div>
                  <div className="font-mono font-semibold">
                    {statement.total_invoiced} {statement.currency_code}
                  </div>
                </div>
                <div>
                  <div className="text-slate-500">Total Paid</div>
                  <div className="font-mono font-semibold text-emerald-700">
                    {statement.total_paid} {statement.currency_code}
                  </div>
                </div>
                <div>
                  <div className="text-slate-500">Closing Balance</div>
                  <div className="font-mono font-bold text-slate-900">
                    {statement.closing_balance} {statement.currency_code}
                  </div>
                </div>
              </div>

              <div className="divide-y divide-slate-100 max-h-80 overflow-y-auto">
                {statement.entries.map((e, i) => (
                  <div key={i} className="py-2.5 flex items-center justify-between text-xs gap-2">
                    <div>
                      <div className="font-medium text-slate-900">
                        {e.reference} · {e.entry_type}
                      </div>
                      <div className="text-slate-500">
                        {e.entry_date} — {e.description}
                      </div>
                    </div>
                    <div className="text-right font-mono shrink-0">
                      <div className="text-slate-800">
                        {Number(e.debit_amount) > 0
                          ? `Dr ${e.debit_amount}`
                          : `Cr ${e.credit_amount}`}
                      </div>
                      <div className="text-[11px] text-slate-500">Bal {e.running_balance}</div>
                    </div>
                  </div>
                ))}
                {statement.entries.length === 0 && (
                  <div className="py-6 text-center text-xs text-slate-500">
                    No posted transactions on this statement yet.
                  </div>
                )}
              </div>
            </div>
          ) : (
            <p className="text-xs text-slate-500">
              Select any {partyLabel.toLowerCase()} from the directory to view their posted
              ledger statement and running balance.
            </p>
          )}
        </div>
      </div>
    </div>
  );
}
