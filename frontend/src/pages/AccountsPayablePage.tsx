import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { ArrowUpRight, ClipboardList, Clock, FileCheck, FileMinus2, Repeat, Truck, Users } from "lucide-react";
import { api } from "../services/api";
import { useOptionalActiveOrg } from "../hooks/useActiveOrg";
import { useAuth } from "../hooks/useAuth";
import { BillsPage } from "./BillsPage";
import { AgingReportView, PartyDirectoryAndStatement } from "../components/SubledgerViews";
import { CreditNotesPanel, DebitNotesPanel, PurchaseOrdersPanel } from "../components/CommercialPanels";
import { VoucherPaymentsPanel } from "../components/VoucherPaymentsPanel";
import { RecurringTemplatesPanel } from "../components/RecurringAndRulesPanels";
import { Card, CardBody, PageHeader, StatCard, Tabs } from "../components/ui";

export function AccountsPayablePage() {
  const activeOrgCtx = useOptionalActiveOrg();
  const activeOrg = activeOrgCtx?.activeOrg ?? null;
  const activeOrgId = activeOrgCtx?.activeOrgId ?? null;
  const { hasPermission } = useAuth();

  const [tab, setTab] = useState<
    "bills" | "purchase_orders" | "payments" | "debits" | "credits" | "recurring" | "suppliers" | "aging"
  >("bills");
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
      <Card>
        <CardBody className="text-sm text-[var(--text-muted)]">
          Select or create an active company to open Accounts Payable.
        </CardBody>
      </Card>
    );
  }

  return (
    <div className="space-y-6 animate-fade-up">
      <PageHeader
        title="Accounts Payable (AP)"
        subtitle={`${activeOrg?.name ?? ""} (${
          activeOrg?.functional_currency ?? ""
        }) — Supplier bills, outgoing payments, vendor statements, and payable aging`}
        actions={
          <Tabs
            variant="pills"
            active={tab}
            onChange={setTab}
            items={[
              { id: "bills", label: "Bills & Payments", icon: <Truck className="w-3.5 h-3.5" /> },
              {
                id: "purchase_orders",
                label: "Purchase Orders",
                icon: <ClipboardList className="w-3.5 h-3.5" />,
              },
              {
                id: "payments",
                label: "Payments",
                icon: <ArrowUpRight className="w-3.5 h-3.5" />,
              },
              {
                id: "debits",
                label: "Debit Notes",
                icon: <FileMinus2 className="w-3.5 h-3.5" />,
              },
              {
                id: "credits",
                label: "Vendor Credits",
                icon: <FileCheck className="w-3.5 h-3.5" />,
              },
              {
                id: "recurring",
                label: "Recurring",
                icon: <Repeat className="w-3.5 h-3.5" />,
              },
              {
                id: "suppliers",
                label: "Suppliers & Statements",
                icon: <Users className="w-3.5 h-3.5" />,
              },
              { id: "aging", label: "AP Aging Report", icon: <Clock className="w-3.5 h-3.5" /> },
            ]}
          />
        }
      />

      {aging && (
        <div className="grid grid-cols-2 md:grid-cols-5 gap-3">
          <StatCard
            label="Total Payable"
            value={`${aging.summary.total} ${aging.functional_currency}`}
          />
          <StatCard label="Current" value={aging.summary.current} tone="success" />
          <StatCard label="1–30 Days" value={aging.summary.days_1_30} tone="warning" />
          <StatCard label="31–60 Days" value={aging.summary.days_31_60} tone="warning" />
          <StatCard
            label="61+ Days Overdue"
            tone="danger"
            value={(Number(aging.summary.days_61_90) + Number(aging.summary.days_90_plus)).toFixed(
              2
            )}
          />
        </div>
      )}

      {tab === "bills" && <BillsPage embedded />}
      {tab === "purchase_orders" && (
        <PurchaseOrdersPanel orgId={activeOrgId} onConvertedToBill={() => setTab("bills")} />
      )}
      {tab === "payments" && (
        <VoucherPaymentsPanel orgId={activeOrgId} mode="supplier_payment" />
      )}
      {tab === "debits" && <DebitNotesPanel orgId={activeOrgId} debitType="vendor_debit" />}
      {tab === "credits" && <CreditNotesPanel orgId={activeOrgId} creditType="vendor_credit" />}
      {tab === "recurring" && <RecurringTemplatesPanel orgId={activeOrgId} templateType="bill" />}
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
