import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { ArrowDownLeft, Clock, FileCheck, FileMinus2, FileText, Receipt, Repeat, Users } from "lucide-react";
import { api } from "../services/api";
import { useOptionalActiveOrg } from "../hooks/useActiveOrg";
import { useAuth } from "../hooks/useAuth";
import { InvoicesPage } from "./InvoicesPage";
import { AgingReportView, PartyDirectoryAndStatement } from "../components/SubledgerViews";
import { CreditNotesPanel, DebitNotesPanel, QuotesPanel } from "../components/CommercialPanels";
import { VoucherPaymentsPanel } from "../components/VoucherPaymentsPanel";
import { RecurringTemplatesPanel } from "../components/RecurringAndRulesPanels";
import { Card, CardBody, PageHeader, StatCard, Tabs } from "../components/ui";

export function AccountsReceivablePage() {
  const activeOrgCtx = useOptionalActiveOrg();
  const activeOrg = activeOrgCtx?.activeOrg ?? null;
  const activeOrgId = activeOrgCtx?.activeOrgId ?? null;
  const { hasPermission } = useAuth();

  const [tab, setTab] = useState<
    "invoices" | "quotes" | "receipts" | "credits" | "debits" | "recurring" | "customers" | "aging"
  >("invoices");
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
      <Card>
        <CardBody className="text-sm text-[var(--text-muted)]">
          Select or create an active company to open Accounts Receivable.
        </CardBody>
      </Card>
    );
  }

  return (
    <div className="space-y-6 animate-fade-up">
      <PageHeader
        title="Accounts Receivable (AR)"
        subtitle={`${activeOrg?.name ?? ""} (${
          activeOrg?.functional_currency ?? ""
        }) — Invoices, customer receipts, statements, and receivable aging`}
        actions={
          <Tabs
            variant="pills"
            active={tab}
            onChange={setTab}
            items={[
              {
                id: "invoices",
                label: "Invoices & Receipts",
                icon: <Receipt className="w-3.5 h-3.5" />,
              },
              {
                id: "quotes",
                label: "Quotes & Estimates",
                icon: <FileText className="w-3.5 h-3.5" />,
              },
              {
                id: "receipts",
                label: "Receipts",
                icon: <ArrowDownLeft className="w-3.5 h-3.5" />,
              },
              {
                id: "credits",
                label: "Credit Notes",
                icon: <FileCheck className="w-3.5 h-3.5" />,
              },
              {
                id: "debits",
                label: "Debit Notes",
                icon: <FileMinus2 className="w-3.5 h-3.5" />,
              },
              {
                id: "recurring",
                label: "Recurring",
                icon: <Repeat className="w-3.5 h-3.5" />,
              },
              {
                id: "customers",
                label: "Customers & Statements",
                icon: <Users className="w-3.5 h-3.5" />,
              },
              { id: "aging", label: "AR Aging Report", icon: <Clock className="w-3.5 h-3.5" /> },
            ]}
          />
        }
      />

      {aging && (
        <div className="grid grid-cols-2 md:grid-cols-5 gap-3">
          <StatCard
            label="Total Receivable"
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

      {tab === "invoices" && <InvoicesPage embedded />}
      {tab === "quotes" && (
        <QuotesPanel orgId={activeOrgId} onConvertedToInvoice={() => setTab("invoices")} />
      )}
      {tab === "receipts" && (
        <VoucherPaymentsPanel orgId={activeOrgId} mode="customer_receipt" />
      )}
      {tab === "credits" && <CreditNotesPanel orgId={activeOrgId} creditType="sales_credit" />}
      {tab === "debits" && <DebitNotesPanel orgId={activeOrgId} debitType="sales_debit" />}
      {tab === "recurring" && <RecurringTemplatesPanel orgId={activeOrgId} templateType="invoice" />}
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
