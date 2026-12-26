import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Clock, FileSpreadsheet, Receipt, Users } from "lucide-react";
import { api } from "../services/api";
import { useOptionalActiveOrg } from "../hooks/useActiveOrg";
import { useAuth } from "../hooks/useAuth";
import { InvoicesPage } from "./InvoicesPage";
import { AgingReportView, PartyDirectoryAndStatement } from "../components/SubledgerViews";

export function AccountsReceivablePage() {
  const activeOrgCtx = useOptionalActiveOrg();
  const activeOrg = activeOrgCtx?.activeOrg ?? null;
  const activeOrgId = activeOrgCtx?.activeOrgId ?? null;
  const { hasPermission } = useAuth();

  const [tab, setTab] = useState<"invoices" | "customers" | "aging">("invoices");
  const [asOfDate, setAsOfDate] = useState("2026-12-31");
  const [customerSearch, setCustomerSearch] = useState("");
  const [selectedCustomerId, setSelectedCustomerId] = useState<string | null>(null);

  const { data: aging } = useQuery({
    queryKey: ["ar-aging", activeOrgId, asOfDate],
    queryFn: () => api.getArAging(activeOrgId!, asOfDate || undefined),
    enabled: Boolean(activeOrgId) && hasPermission("invoice:read"),
  });

  const { data: customers } = useQuery({
    queryKey: ["customers", activeOrgId, { search: customerSearch }],
    queryFn: () =>
      api.listCustomers(activeOrgId!, { search: customerSearch || undefined }),
    enabled: Boolean(activeOrgId) && tab === "customers" && hasPermission("customer:read"),
  });

  const { data: statement } = useQuery({
    queryKey: ["customer-statement", activeOrgId, selectedCustomerId],
    queryFn: () => api.getCustomerStatement(activeOrgId!, selectedCustomerId!),
    enabled:
      Boolean(activeOrgId && selectedCustomerId) &&
      tab === "customers" &&
      hasPermission("customer:read"),
  });

  if (!activeOrgId) {
    return (
      <div className="p-8 bg-white rounded-xl border border-slate-200 text-sm text-slate-500">
        Select or create an active company to open Accounts Receivable.
      </div>
    );
  }

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-2xl font-bold text-slate-900">Accounts Receivable (AR)</h1>
          <p className="text-sm text-slate-500 mt-1">
            {activeOrg?.name} ({activeOrg?.functional_currency}) — Invoices, customer receipts,
            statements, and receivable aging
          </p>
        </div>

        <div className="flex rounded-lg bg-slate-200/70 p-1">
          <button
            type="button"
            onClick={() => setTab("invoices")}
            className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md text-sm font-medium ${
              tab === "invoices" ? "bg-white shadow text-slate-900" : "text-slate-600"
            }`}
          >
            <Receipt className="w-4 h-4" />
            Invoices & Receipts
          </button>
          <button
            type="button"
            onClick={() => setTab("customers")}
            className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md text-sm font-medium ${
              tab === "customers" ? "bg-white shadow text-slate-900" : "text-slate-600"
            }`}
          >
            <Users className="w-4 h-4" />
            Customers & Statements
          </button>
          <button
            type="button"
            onClick={() => setTab("aging")}
            className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md text-sm font-medium ${
              tab === "aging" ? "bg-white shadow text-slate-900" : "text-slate-600"
            }`}
          >
            <Clock className="w-4 h-4" />
            AR Aging Report
          </button>
        </div>
      </div>

      {aging && (
        <div className="grid grid-cols-2 md:grid-cols-5 gap-3">
          <div className="bg-white rounded-xl border border-slate-200 p-4">
            <div className="text-xs text-slate-500">Total Receivable</div>
            <div className="mt-1 text-lg font-bold font-mono text-slate-900">
              {aging.summary.total} {aging.functional_currency}
            </div>
          </div>
          <div className="bg-white rounded-xl border border-slate-200 p-4">
            <div className="text-xs text-slate-500">Current</div>
            <div className="mt-1 text-lg font-bold font-mono text-emerald-700">
              {aging.summary.current}
            </div>
          </div>
          <div className="bg-white rounded-xl border border-slate-200 p-4">
            <div className="text-xs text-slate-500">1–30 Days</div>
            <div className="mt-1 text-lg font-bold font-mono text-amber-700">
              {aging.summary.days_1_30}
            </div>
          </div>
          <div className="bg-white rounded-xl border border-slate-200 p-4">
            <div className="text-xs text-slate-500">31–60 Days</div>
            <div className="mt-1 text-lg font-bold font-mono text-amber-700">
              {aging.summary.days_31_60}
            </div>
          </div>
          <div className="bg-white rounded-xl border border-slate-200 p-4">
            <div className="text-xs text-slate-500">61+ Days Overdue</div>
            <div className="mt-1 text-lg font-bold font-mono text-red-700">
              {(Number(aging.summary.days_61_90) + Number(aging.summary.days_90_plus)).toFixed(2)}
            </div>
          </div>
        </div>
      )}

      {tab === "invoices" && <InvoicesPage embedded />}
      {tab === "customers" && (
        <PartyDirectoryAndStatement
          partyLabel="Customer"
          parties={customers?.items ?? []}
          search={customerSearch}
          onSearchChange={setCustomerSearch}
          selectedPartyId={selectedCustomerId}
          onSelectParty={setSelectedCustomerId}
          statement={statement}
        />
      )}
      {tab === "aging" && (
        <AgingReportView
          aging={aging}
          asOfDate={asOfDate}
          onAsOfDateChange={setAsOfDate}
          partyLabel="Customer"
          documentLabel="Invoice"
        />
      )}
    </div>
  );
}
export default AccountsReceivablePage;
// Keep unused icon import clean if needed
void FileSpreadsheet;
