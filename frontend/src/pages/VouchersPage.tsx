import { useEffect, useState } from "react";
import { useSearchParams } from "react-router-dom";
import {
  ArrowDownLeft,
  ArrowUpRight,
  FileCheck,
  FileMinus2,
  FileSpreadsheet,
  FileText,
  Receipt,
  Truck,
} from "lucide-react";
import { useOptionalActiveOrg } from "../hooks/useActiveOrg";
import { InvoicesPage } from "./InvoicesPage";
import { BillsPage } from "./BillsPage";
import { JournalsPage } from "./JournalsPage";
import {
  CreditNotesPanel,
  DebitNotesPanel,
  PurchaseOrdersPanel,
  QuotesPanel,
} from "../components/CommercialPanels";
import { VoucherPaymentsPanel } from "../components/VoucherPaymentsPanel";
import { Button, Card, CardBody, PageHeader, Tabs } from "../components/ui";

export type VoucherKind =
  | "quotation"
  | "sales"
  | "purchase"
  | "payment"
  | "receipt"
  | "credit_note"
  | "debit_note"
  | "journal";

const VALID_TABS: VoucherKind[] = [
  "quotation",
  "sales",
  "purchase",
  "payment",
  "receipt",
  "credit_note",
  "debit_note",
  "journal",
];

export function VouchersPage() {
  const activeOrgCtx = useOptionalActiveOrg();
  const activeOrg = activeOrgCtx?.activeOrg ?? null;
  const activeOrgId = activeOrgCtx?.activeOrgId ?? null;
  const [searchParams, setSearchParams] = useSearchParams();

  const paramTab = searchParams.get("tab") as VoucherKind | null;
  const [tab, setTab] = useState<VoucherKind>(
    paramTab && VALID_TABS.includes(paramTab) ? paramTab : "quotation"
  );
  const [purchaseMode, setPurchaseMode] = useState<"bills" | "orders">("bills");
  const [creditType, setCreditType] = useState<"sales_credit" | "vendor_credit">("sales_credit");
  const [debitType, setDebitType] = useState<"vendor_debit" | "sales_debit">("vendor_debit");

  useEffect(() => {
    if (paramTab && VALID_TABS.includes(paramTab) && paramTab !== tab) {
      setTab(paramTab);
    }
  }, [paramTab, tab]);

  const selectTab = (next: VoucherKind) => {
    setTab(next);
    setSearchParams({ tab: next }, { replace: true });
  };

  if (!activeOrgId) {
    return (
      <Card>
        <CardBody className="text-sm text-[var(--text-muted)]">
          Select or create an active company to enter vouchers and accounting entries.
        </CardBody>
      </Card>
    );
  }

  return (
    <div className="space-y-6 animate-fade-up">
      <PageHeader
        title="Vouchers & Accounting Entries"
        subtitle={`${activeOrg?.name ?? ""} (${activeOrg?.functional_currency ?? ""}) — Create Quotations, Sales, Purchases, Payments, Receipts, Credit Notes, Debit Notes, and Journal Entries`}
        actions={
          <Tabs
            variant="pills"
            active={tab}
            onChange={selectTab}
            items={[
              { id: "quotation", label: "Quotation", icon: <FileText className="w-3.5 h-3.5" /> },
              { id: "sales", label: "Sales", icon: <Receipt className="w-3.5 h-3.5" /> },
              { id: "purchase", label: "Purchase", icon: <Truck className="w-3.5 h-3.5" /> },
              { id: "payment", label: "Payment", icon: <ArrowUpRight className="w-3.5 h-3.5" /> },
              { id: "receipt", label: "Receipt", icon: <ArrowDownLeft className="w-3.5 h-3.5" /> },
              { id: "credit_note", label: "Credit Note", icon: <FileCheck className="w-3.5 h-3.5" /> },
              { id: "debit_note", label: "Debit Note", icon: <FileMinus2 className="w-3.5 h-3.5" /> },
              { id: "journal", label: "Journal Entry", icon: <FileSpreadsheet className="w-3.5 h-3.5" /> },
            ]}
          />
        }
      />

      {tab === "quotation" && (
        <QuotesPanel orgId={activeOrgId} onConvertedToInvoice={() => selectTab("sales")} />
      )}

      {tab === "sales" && <InvoicesPage embedded />}

      {tab === "purchase" && (
        <div className="space-y-4">
          <div className="flex items-center gap-2">
            <Button
              size="sm"
              variant={purchaseMode === "bills" ? "primary" : "outline"}
              onClick={() => setPurchaseMode("bills")}
            >
              Purchase Bills (AP)
            </Button>
            <Button
              size="sm"
              variant={purchaseMode === "orders" ? "primary" : "outline"}
              onClick={() => setPurchaseMode("orders")}
            >
              Purchase Orders
            </Button>
          </div>
          {purchaseMode === "bills" ? (
            <BillsPage embedded />
          ) : (
            <PurchaseOrdersPanel
              orgId={activeOrgId}
              onConvertedToBill={() => setPurchaseMode("bills")}
            />
          )}
        </div>
      )}

      {tab === "payment" && (
        <VoucherPaymentsPanel orgId={activeOrgId} mode="supplier_payment" />
      )}

      {tab === "receipt" && (
        <VoucherPaymentsPanel orgId={activeOrgId} mode="customer_receipt" />
      )}

      {tab === "credit_note" && (
        <div className="space-y-4">
          <div className="flex items-center gap-2">
            <Button
              size="sm"
              variant={creditType === "sales_credit" ? "primary" : "outline"}
              onClick={() => setCreditType("sales_credit")}
            >
              Sales Credit Notes (Customer)
            </Button>
            <Button
              size="sm"
              variant={creditType === "vendor_credit" ? "primary" : "outline"}
              onClick={() => setCreditType("vendor_credit")}
            >
              Vendor Credits (Supplier)
            </Button>
          </div>
          <CreditNotesPanel orgId={activeOrgId} creditType={creditType} />
        </div>
      )}

      {tab === "debit_note" && (
        <div className="space-y-4">
          <div className="flex items-center gap-2">
            <Button
              size="sm"
              variant={debitType === "vendor_debit" ? "primary" : "outline"}
              onClick={() => setDebitType("vendor_debit")}
            >
              Purchase Debit Notes (Supplier)
            </Button>
            <Button
              size="sm"
              variant={debitType === "sales_debit" ? "primary" : "outline"}
              onClick={() => setDebitType("sales_debit")}
            >
              Sales Debit Notes (Customer)
            </Button>
          </div>
          <DebitNotesPanel orgId={activeOrgId} debitType={debitType} />
        </div>
      )}

      {tab === "journal" && <JournalsPage embedded />}
    </div>
  );
}

export default VouchersPage;
