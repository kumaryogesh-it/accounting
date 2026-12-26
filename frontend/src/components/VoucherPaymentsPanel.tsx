import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { ArrowDownLeft, ArrowUpRight, Plus } from "lucide-react";
import { api, ApiError } from "../services/api";
import { useAuth } from "../hooks/useAuth";
import {
  Alert,
  Badge,
  Button,
  Card,
  CardBody,
  CardHeader,
  DataTable,
  Field,
  Input,
  Modal,
  Select,
} from "./ui";
import type { PaymentVoucher } from "../types/api";

type EntryMode = "document" | "party" | "direct";

export function VoucherPaymentsPanel({
  orgId,
  mode,
}: {
  orgId: string;
  mode: "supplier_payment" | "customer_receipt";
}) {
  const isReceipt = mode === "customer_receipt";
  const { hasPermission } = useAuth();
  const queryClient = useQueryClient();

  const [showCreate, setShowCreate] = useState(false);
  const [entryMode, setEntryMode] = useState<EntryMode>("document");
  const [paymentDate, setPaymentDate] = useState("2026-12-26");
  const [amount, setAmount] = useState("");
  const [documentId, setDocumentId] = useState("");
  const [partyId, setPartyId] = useState("");
  const [cashAccountId, setCashAccountId] = useState("");
  const [offsetAccountId, setOffsetAccountId] = useState("");
  const [paymentMethod, setPaymentMethod] = useState("bank_transfer");
  const [reference, setReference] = useState("");
  const [notes, setNotes] = useState("");
  const [notice, setNotice] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const { data: vouchers, isLoading } = useQuery({
    queryKey: ["payment-vouchers", orgId, mode],
    queryFn: () => api.listPaymentVouchers(orgId, { payment_type: mode }),
    enabled: Boolean(orgId) && hasPermission("payment:read"),
  });

  const { data: accounts } = useQuery({
    queryKey: ["accounts", orgId],
    queryFn: () => api.listAccounts(orgId, { per_page: 200 }),
    enabled: Boolean(orgId),
  });

  const { data: customers } = useQuery({
    queryKey: ["customers", orgId],
    queryFn: () => api.listCustomers(orgId, { is_active: true }),
    enabled: Boolean(orgId) && isReceipt && hasPermission("customer:read"),
  });

  const { data: suppliers } = useQuery({
    queryKey: ["suppliers", orgId],
    queryFn: () => api.listSuppliers(orgId, { is_active: true }),
    enabled: Boolean(orgId) && !isReceipt && hasPermission("supplier:read"),
  });

  const { data: invoices } = useQuery({
    queryKey: ["invoices", orgId],
    queryFn: () => api.listInvoices(orgId, {}),
    enabled: Boolean(orgId) && isReceipt && hasPermission("invoice:read"),
  });

  const { data: bills } = useQuery({
    queryKey: ["bills", orgId],
    queryFn: () => api.listBills(orgId, {}),
    enabled: Boolean(orgId) && !isReceipt && hasPermission("bill:read"),
  });

  const activeAccounts = (accounts?.items ?? []).filter((a) => a.is_active);
  const cashAccounts = activeAccounts.filter(
    (a) => a.account_type === "assets" && (a.code.startsWith("10") || a.name.toLowerCase().includes("cash") || a.name.toLowerCase().includes("bank"))
  );
  const defaultCashId = cashAccounts[0]?.id ?? activeAccounts[0]?.id ?? "";

  const offsetCandidates = activeAccounts.filter((a) =>
    isReceipt
      ? a.account_type === "revenue" || a.account_type === "other_income" || a.account_type === "liabilities"
      : a.account_type === "expenses" || a.account_type === "cost_of_goods_sold" || a.account_type === "other_expenses"
  );
  const defaultOffsetId = offsetCandidates[0]?.id ?? activeAccounts[0]?.id ?? "";

  const openDocs = isReceipt
    ? (invoices?.items ?? []).filter(
        (i) =>
          ["approved", "sent", "partially_paid"].includes(i.status) &&
          Number(i.total_amount) - Number(i.amount_paid) > 0
      )
    : (bills?.items ?? []).filter(
        (b) =>
          ["approved", "partially_paid"].includes(b.status) &&
          Number(b.total_amount) - Number(b.amount_paid) > 0
      );

  const createMut = useMutation({
    mutationFn: () =>
      api.createPaymentVoucher(orgId, {
        payment_type: mode,
        payment_date: paymentDate,
        amount,
        cash_account_id: cashAccountId || defaultCashId || undefined,
        invoice_id: isReceipt && entryMode === "document" ? documentId || undefined : undefined,
        bill_id: !isReceipt && entryMode === "document" ? documentId || undefined : undefined,
        customer_id: isReceipt && entryMode === "party" ? partyId || undefined : undefined,
        supplier_id: !isReceipt && entryMode === "party" ? partyId || undefined : undefined,
        offset_account_id: entryMode === "direct" ? offsetAccountId || defaultOffsetId : undefined,
        payment_method: paymentMethod,
        reference: reference.trim() || undefined,
        notes: notes.trim() || undefined,
      }),
    onSuccess: (created) => {
      queryClient.invalidateQueries({ queryKey: ["payment-vouchers", orgId] });
      queryClient.invalidateQueries({ queryKey: ["invoices", orgId] });
      queryClient.invalidateQueries({ queryKey: ["bills", orgId] });
      queryClient.invalidateQueries({ queryKey: ["journals", orgId] });
      queryClient.invalidateQueries({ queryKey: ["trial-balance", orgId] });
      queryClient.invalidateQueries({ queryKey: ["ar-aging", orgId] });
      queryClient.invalidateQueries({ queryKey: ["ap-aging", orgId] });
      setShowCreate(false);
      setAmount("");
      setReference("");
      setNotes("");
      setNotice(`${isReceipt ? "Receipt" : "Payment"} ${created.payment_number} posted cleanly to General Ledger.`);
      setErrorMsg(null);
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Failed to post voucher"),
  });

  const canSubmit =
    Boolean(amount && Number(amount) > 0) &&
    ((entryMode === "document" && Boolean(documentId)) ||
      (entryMode === "party" && Boolean(partyId)) ||
      (entryMode === "direct" && Boolean(offsetAccountId || defaultOffsetId)));

  return (
    <div className="space-y-4">
      {notice && (
        <Alert
          tone="success"
          action={<Button size="sm" variant="ghost" onClick={() => setNotice(null)}>Dismiss</Button>}
        >
          {notice}
        </Alert>
      )}
      {errorMsg && (
        <Alert
          tone="error"
          action={<Button size="sm" variant="ghost" onClick={() => setErrorMsg(null)}>Dismiss</Button>}
        >
          {errorMsg}
        </Alert>
      )}

      <Card>
        <CardHeader
          title={isReceipt ? "Receipt Vouchers (Money In)" : "Payment Vouchers (Money Out)"}
          subtitle={
            isReceipt
              ? "Record customer invoice collections, advances on account, or direct cash/bank receipts"
              : "Record supplier bill payments, vendor advances, or direct expense disbursements"
          }
          icon={isReceipt ? <ArrowDownLeft className="w-4 h-4 text-emerald-600" /> : <ArrowUpRight className="w-4 h-4 text-amber-600" />}
          action={
            hasPermission("payment:create") && (
              <Button
                size="sm"
                icon={<Plus className="w-3.5 h-3.5" />}
                onClick={() => {
                  if (openDocs.length > 0) {
                    setEntryMode("document");
                    const first = openDocs[0];
                    setDocumentId(first.id);
                    setAmount((Number(first.total_amount) - Number(first.amount_paid)).toFixed(2));
                  } else {
                    setEntryMode("direct");
                  }
                  setShowCreate(true);
                }}
              >
                New {isReceipt ? "Receipt" : "Payment"}
              </Button>
            )
          }
        />
        <CardBody>
          <DataTable<PaymentVoucher>
            loading={isLoading}
            data={vouchers?.items ?? []}
            rowKey={(v) => v.id}
            emptyTitle={isReceipt ? "No receipt vouchers yet" : "No payment vouchers yet"}
            emptyDescription={`Click New ${isReceipt ? "Receipt" : "Payment"} to post a double-entry cash or bank voucher.`}
            columns={[
              {
                key: "number",
                header: "Voucher #",
                render: (v) => <span className="font-mono font-semibold">{v.payment_number}</span>,
              },
              { key: "date", header: "Date", render: (v) => v.payment_date },
              {
                key: "target",
                header: isReceipt ? "Customer / Source" : "Supplier / Account",
                render: (v) =>
                  v.invoice_number
                    ? `${v.customer_name ?? "Customer"} (${v.invoice_number})`
                    : v.bill_number
                      ? `${v.supplier_name ?? "Supplier"} (${v.bill_number})`
                      : v.customer_name || v.supplier_name || `${v.offset_account_code ?? ""} ${v.offset_account_name ?? "Direct GL"}`,
              },
              {
                key: "bank",
                header: "Cash / Bank",
                render: (v) => `${v.cash_account_code} ${v.cash_account_name}`,
              },
              {
                key: "method",
                header: "Method",
                render: (v) => <Badge variant="neutral">{v.payment_method}</Badge>,
              },
              {
                key: "amount",
                header: "Amount",
                align: "right",
                render: (v) => (
                  <span className="font-mono font-semibold">
                    {v.amount} {v.currency_code}
                  </span>
                ),
              },
            ]}
          />
        </CardBody>
      </Card>

      <Modal
        open={showCreate}
        onClose={() => setShowCreate(false)}
        title={isReceipt ? "New Receipt Voucher" : "New Payment Voucher"}
        maxWidth="max-w-2xl"
      >
        <div className="space-y-4">
          <div className="grid grid-cols-3 gap-2">
            <Button
              size="sm"
              variant={entryMode === "document" ? "primary" : "outline"}
              onClick={() => setEntryMode("document")}
            >
              Against {isReceipt ? "Invoice" : "Bill"}
            </Button>
            <Button
              size="sm"
              variant={entryMode === "party" ? "primary" : "outline"}
              onClick={() => setEntryMode("party")}
            >
              {isReceipt ? "Customer Advance" : "Supplier Advance"}
            </Button>
            <Button
              size="sm"
              variant={entryMode === "direct" ? "primary" : "outline"}
              onClick={() => setEntryMode("direct")}
            >
              Direct GL {isReceipt ? "Receipt" : "Payment"}
            </Button>
          </div>

          {entryMode === "document" && (
            <Field label={isReceipt ? "Open Customer Invoice" : "Open Supplier Bill"}>
              <Select
                value={documentId}
                onChange={(e) => {
                  const id = e.target.value;
                  setDocumentId(id);
                  const found = openDocs.find((d) => d.id === id);
                  if (found) {
                    setAmount((Number(found.total_amount) - Number(found.amount_paid)).toFixed(2));
                  }
                }}
              >
                <option value="">Select open {isReceipt ? "invoice" : "bill"}...</option>
                {openDocs.map((d: any) => (
                  <option key={d.id} value={d.id}>
                    {isReceipt ? d.invoice_number : d.bill_number} —{" "}
                    {isReceipt ? d.customer_name : d.supplier_name} (Due:{" "}
                    {(Number(d.total_amount) - Number(d.amount_paid)).toFixed(2)} {d.currency_code})
                  </option>
                ))}
              </Select>
            </Field>
          )}

          {entryMode === "party" && (
            <Field label={isReceipt ? "Customer" : "Supplier"}>
              <Select value={partyId} onChange={(e) => setPartyId(e.target.value)}>
                <option value="">Select {isReceipt ? "customer" : "supplier"}...</option>
                {(isReceipt ? customers?.items ?? [] : suppliers?.items ?? []).map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.name} ({p.code})
                  </option>
                ))}
              </Select>
            </Field>
          )}

          {entryMode === "direct" && (
            <Field label={isReceipt ? "Credit Income / Liability Account" : "Debit Expense / Asset Account"}>
              <Select
                value={offsetAccountId || defaultOffsetId}
                onChange={(e) => setOffsetAccountId(e.target.value)}
              >
                {offsetCandidates.map((a) => (
                  <option key={a.id} value={a.id}>
                    {a.code} — {a.name}
                  </option>
                ))}
              </Select>
            </Field>
          )}

          <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
            <Field label="Cash / Bank Account">
              <Select
                value={cashAccountId || defaultCashId}
                onChange={(e) => setCashAccountId(e.target.value)}
              >
                {(cashAccounts.length > 0 ? cashAccounts : activeAccounts).map((a) => (
                  <option key={a.id} value={a.id}>
                    {a.code} — {a.name}
                  </option>
                ))}
              </Select>
            </Field>
            <Field label="Date">
              <Input type="date" value={paymentDate} onChange={(e) => setPaymentDate(e.target.value)} />
            </Field>
            <Field label="Amount">
              <Input
                type="number"
                step="0.01"
                value={amount}
                onChange={(e) => setAmount(e.target.value)}
                placeholder="0.00"
              />
            </Field>
            <Field label="Payment Method">
              <Select value={paymentMethod} onChange={(e) => setPaymentMethod(e.target.value)}>
                <option value="bank_transfer">Bank Transfer</option>
                <option value="ach">ACH</option>
                <option value="wire">Wire</option>
                <option value="card">Card</option>
                <option value="cash">Cash</option>
                <option value="check">Check</option>
              </Select>
            </Field>
          </div>

          <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
            <Field label="Reference">
              <Input
                value={reference}
                onChange={(e) => setReference(e.target.value)}
                placeholder={isReceipt ? "UTR / Deposit Slip #" : "Check / Wire Ref #"}
              />
            </Field>
            <Field label="Notes">
              <Input
                value={notes}
                onChange={(e) => setNotes(e.target.value)}
                placeholder="Voucher narration"
              />
            </Field>
          </div>

          <div className="flex justify-end gap-2 pt-2 border-t border-[var(--border-subtle)]">
            <Button variant="ghost" onClick={() => setShowCreate(false)}>
              Cancel
            </Button>
            <Button onClick={() => createMut.mutate()} loading={createMut.isPending} disabled={!canSubmit}>
              Post {isReceipt ? "Receipt" : "Payment"}
            </Button>
          </div>
        </div>
      </Modal>
    </div>
  );
}
