import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Clock, Truck, Users } from "lucide-react";
import { api } from "../services/api";
import { useOptionalActiveOrg } from "../hooks/useActiveOrg";
import { useAuth } from "../hooks/useAuth";
import { BillsPage } from "./BillsPage";
import { AgingReportView, PartyDirectoryAndStatement } from "../components/SubledgerViews";

export function AccountsPayablePage() {
  const activeOrgCtx = useOptionalActiveOrg();
  const activeOrg = activeOrgCtx?.activeOrg ?? null;
  const activeOrgId = activeOrgCtx?.activeOrgId ?? null;
  const { hasPermission } = useAuth();

  const [tab, setTab] = useState<"bills" | "suppliers" | "aging">("bills");
  const [asOfDate, setAsOfDate] = useState("2026-12-31");
  const [supplierSearch, setSupplierSearch] = useState("");
  const [selectedSupplierId, setSelectedSupplierId] = useState<string | null>(null);

  const { data: aging } = useQuery({
    queryKey: ["ap-aging", activeOrgId, asOfDate],
    queryFn: () => api.getApAging(activeOrgId!, asOfDate || undefined),
    enabled: Boolean(activeOrgId) && hasPermission("bill:read"),
  });

  const { data: suppliers } = useQuery({
    queryKey: ["suppliers", activeOrgId, { search: supplierSearch }],
    queryFn: () =>
      api.listSuppliers(activeOrgId!, { search: supplierSearch || undefined }),
    enabled: Boolean(activeOrgId) && tab === "suppliers" && hasPermission("supplier:read"),
  });

  const { data: statement } = useQuery({
    queryKey: ["supplier-statement", activeOrgId, selectedSupplierId],
    queryFn: () => api.getSupplierStatement(activeOrgId!, selectedSupplierId!),
    enabled:
      Boolean(activeOrgId && selectedSupplierId) &&
      tab === "suppliers" &&
      hasPermission("supplier:read"),
  });

  if (!activeOrgId) {
    return (
      <div className="p-8 bg-white rounded-xl border border-slate-200 text-sm text-slate-500">
        Select or create an active company to open Accounts Payable.
      </div>
    );
  }

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-2xl font-bold text-slate-900">Accounts Payable (AP)</h1>
          <p className="text-sm text-slate-500 mt-1">
            {activeOrg?.name} ({activeOrg?.functional_currency}) — Supplier bills, vendor
            payments, statements, and payable aging
          </p>
        </div>

        <div className="flex rounded-lg bg-slate-200/70 p-1">
          <button
            type="button"
            onClick={() => setTab("bills")}
            className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md text-sm font-medium ${
              tab === "bills" ? "bg-white shadow text-slate-900" : "text-slate-600"
            }`}
          >
            <Truck className="w-4 h-4" />
            Bills & Payments
          </button>
          <button
            type="button"
            onClick={() => setTab("suppliers")}
            className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md text-sm font-medium ${
              tab === "suppliers" ? "bg-white shadow text-slate-900" : "text-slate-600"
            }`}
          >
            <Users className="w-4 h-4" />
            Suppliers & Statements
          </button>
          <button
            type="button"
            onClick={() => setTab("aging")}
            className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-md text-sm font-medium ${
              tab === "aging" ? "bg-white shadow text-slate-900" : "text-slate-600"
            }`}
          >
            <Clock className="w-4 h-4" />
            AP Aging Report
          </button>
        </div>
      </div>

      {aging && (
        <div className="grid grid-cols-2 md:grid-cols-5 gap-3">
          <div className="bg-white rounded-xl border border-slate-200 p-4">
            <div className="text-xs text-slate-500">Total Payable</div>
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

      {tab === "bills" && <BillsPage embedded />}
      {tab === "suppliers" && (
        <PartyDirectoryAndStatement
          partyLabel="Supplier"
          parties={suppliers?.items ?? []}
          search={supplierSearch}
          onSearchChange={setSupplierSearch}
          selectedPartyId={selectedSupplierId}
          onSelectParty={setSelectedSupplierId}
          statement={statement}
        />
      )}
      {tab === "aging" && (
        <AgingReportView
          aging={aging}
          asOfDate={asOfDate}
          onAsOfDateChange={setAsOfDate}
          partyLabel="Supplier"
          documentLabel="Bill"
        />
      )}
    </div>
  );
}
export default AccountsPayablePage;
