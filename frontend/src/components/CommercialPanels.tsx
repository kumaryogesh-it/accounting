import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  ArrowRightCircle,
  CheckCircle2,
  FilePlus2,
  Plus,
  Send,
  Trash2,
  XCircle,
} from "lucide-react";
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
  statusBadgeVariant,
} from "./ui";
import type { CreditNote, DebitNote, PurchaseOrder, Quote } from "../types/api";

interface DraftDocLine {
  description: string;
  quantity: string;
  unit_price: string;
  tax_rate: string;
  tax_code_id: string;
  account_id: string;
}

export function QuotesPanel({
  orgId,
  onConvertedToInvoice,
}: {
  orgId: string;
  onConvertedToInvoice?: () => void;
}) {
  const { hasPermission } = useAuth();
  const queryClient = useQueryClient();
  const [statusFilter, setStatusFilter] = useState("");
  const [showCreate, setShowCreate] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const [customerId, setCustomerId] = useState("");
  const [issueDate, setIssueDate] = useState("2026-12-26");
  const [expiryDate, setExpiryDate] = useState("2027-01-25");
  const [referenceNumber, setReferenceNumber] = useState("");
  const [notes, setNotes] = useState("");
  const [lines, setLines] = useState<DraftDocLine[]>([
    { description: "", quantity: "1", unit_price: "0.00", tax_rate: "0", tax_code_id: "", account_id: "" },
  ]);

  const { data: quotes, isLoading } = useQuery({
    queryKey: ["quotes", orgId, statusFilter],
    queryFn: () => api.listQuotes(orgId, { status: statusFilter || undefined }),
    enabled: Boolean(orgId) && hasPermission("quote:read"),
  });

  const { data: customers } = useQuery({
    queryKey: ["customers", orgId],
    queryFn: () => api.listCustomers(orgId, { is_active: true }),
    enabled: Boolean(orgId) && hasPermission("customer:read"),
  });

  const { data: accounts } = useQuery({
    queryKey: ["accounts", orgId],
    queryFn: () => api.listAccounts(orgId, { per_page: 200 }),
    enabled: Boolean(orgId),
  });

  const { data: taxCodes } = useQuery({
    queryKey: ["tax-codes", orgId],
    queryFn: () => api.listTaxCodes(orgId, { active_only: true }),
    enabled: Boolean(orgId) && hasPermission("tax:read"),
  });

  const revenueAccounts = (accounts?.items ?? []).filter(
    (a) => a.is_active && (a.account_type === "revenue" || a.account_type === "other_income")
  );
  const defaultRevId = revenueAccounts[0]?.id ?? "";

  const invalidate = () => {
    queryClient.invalidateQueries({ queryKey: ["quotes", orgId] });
    queryClient.invalidateQueries({ queryKey: ["invoices", orgId] });
  };

  const createMut = useMutation({
    mutationFn: () =>
      api.createQuote(orgId, {
        customer_id: customerId,
        reference_number: referenceNumber.trim() || undefined,
        issue_date: issueDate,
        expiry_date: expiryDate || undefined,
        notes: notes.trim() || undefined,
        lines: lines.map((l) => ({
          description: l.description.trim(),
          quantity: l.quantity,
          unit_price: l.unit_price,
          tax_rate: l.tax_rate || "0",
          tax_code_id: l.tax_code_id || undefined,
          revenue_account_id: l.account_id || defaultRevId,
        })),
      }),
    onSuccess: (res) => {
      invalidate();
      setShowCreate(false);
      setNotice(`Quote ${res.quote.quote_number} created.`);
      setErrorMsg(null);
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Failed to create quote"),
  });

  const transitionMut = useMutation({
    mutationFn: ({ id, op }: { id: string; op: "send" | "accept" | "decline" }) => {
      if (op === "send") return api.sendQuote(orgId, id);
      if (op === "accept") return api.acceptQuote(orgId, id);
      return api.declineQuote(orgId, id);
    },
    onSuccess: () => {
      invalidate();
      setNotice("Quote updated successfully.");
      setErrorMsg(null);
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Action failed"),
  });

  const convertMut = useMutation({
    mutationFn: (id: string) => api.convertQuoteToInvoice(orgId, id),
    onSuccess: (res) => {
      invalidate();
      setNotice(`Converted quote to Draft Invoice ${res.invoice_number}.`);
      setErrorMsg(null);
      onConvertedToInvoice?.();
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Conversion failed"),
  });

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
          title="Sales Quotes & Estimates"
          subtitle="Send proposals to customers and convert accepted quotes into invoices in one click"
          action={
            <div className="flex items-center gap-2">
              <Select value={statusFilter} onChange={(e) => setStatusFilter(e.target.value)}>
                <option value="">All Statuses</option>
                <option value="draft">Draft</option>
                <option value="sent">Sent</option>
                <option value="accepted">Accepted</option>
                <option value="converted">Converted</option>
                <option value="declined">Declined</option>
              </Select>
              {hasPermission("quote:manage") && (
                <Button
                  size="sm"
                  icon={<FilePlus2 className="w-3.5 h-3.5" />}
                  onClick={() => {
                    if (!customerId && customers?.items?.[0]) setCustomerId(customers.items[0].id);
                    setShowCreate(true);
                  }}
                >
                  New Quote
                </Button>
              )}
            </div>
          }
        />
        <CardBody>
          <DataTable<Quote>
            loading={isLoading}
            data={quotes?.items ?? []}
            rowKey={(q) => q.id}
            emptyTitle="No sales quotes yet"
            emptyDescription="Create an estimate or proposal and convert it directly into an invoice when approved."
            columns={[
              { key: "number", header: "Quote #", render: (q) => <span className="font-mono font-semibold">{q.quote_number}</span> },
              { key: "customer", header: "Customer", render: (q) => q.customer_name },
              { key: "issue", header: "Issue Date", render: (q) => q.issue_date },
              { key: "expiry", header: "Expiry Date", render: (q) => q.expiry_date },
              {
                key: "total",
                header: "Total",
                align: "right",
                render: (q) => <span className="font-mono font-semibold">{q.total_amount} {q.currency_code}</span>,
              },
              {
                key: "status",
                header: "Status",
                render: (q) => <Badge variant={statusBadgeVariant(q.status)}>{q.status}</Badge>,
              },
              {
                key: "actions",
                header: "Workflow",
                align: "right",
                render: (q) =>
                  hasPermission("quote:manage") ? (
                    <div className="flex justify-end gap-1.5">
                      {q.status === "draft" && (
                        <Button size="sm" variant="outline" icon={<Send className="w-3 h-3" />} onClick={() => transitionMut.mutate({ id: q.id, op: "send" })}>
                          Send
                        </Button>
                      )}
                      {(q.status === "draft" || q.status === "sent") && (
                        <Button size="sm" variant="outline" icon={<CheckCircle2 className="w-3 h-3" />} onClick={() => transitionMut.mutate({ id: q.id, op: "accept" })}>
                          Accept
                        </Button>
                      )}
                      {(q.status === "draft" || q.status === "sent" || q.status === "accepted") && (
                        <Button size="sm" variant="primary" icon={<ArrowRightCircle className="w-3 h-3" />} onClick={() => convertMut.mutate(q.id)}>
                          Convert to Invoice
                        </Button>
                      )}
                    </div>
                  ) : null,
              },
            ]}
          />
        </CardBody>
      </Card>

      <Modal open={showCreate} onClose={() => setShowCreate(false)} title="New Sales Quote" maxWidth="max-w-4xl">
        <div className="space-y-4">
          <div className="grid grid-cols-1 md:grid-cols-4 gap-3">
            <Field label="Customer" className="md:col-span-2">
              <Select value={customerId} onChange={(e) => setCustomerId(e.target.value)}>
                <option value="">Select customer...</option>
                {(customers?.items ?? []).map((c) => (
                  <option key={c.id} value={c.id}>{c.name} ({c.code})</option>
                ))}
              </Select>
            </Field>
            <Field label="Issue Date">
              <Input type="date" value={issueDate} onChange={(e) => setIssueDate(e.target.value)} />
            </Field>
            <Field label="Expiry Date">
              <Input type="date" value={expiryDate} onChange={(e) => setExpiryDate(e.target.value)} />
            </Field>
          </div>
          <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
            <Field label="Reference #">
              <Input value={referenceNumber} onChange={(e) => setReferenceNumber(e.target.value)} placeholder="RFP / Deal reference" />
            </Field>
            <Field label="Notes">
              <Input value={notes} onChange={(e) => setNotes(e.target.value)} placeholder="Scope or validity terms" />
            </Field>
          </div>
          <div className="space-y-2">
            <div className="flex items-center justify-between">
              <span className="text-xs font-semibold uppercase tracking-wide text-[var(--text-muted)]">Quote Lines</span>
              <Button
                size="sm"
                variant="outline"
                icon={<Plus className="w-3 h-3" />}
                onClick={() =>
                  setLines([...lines, { description: "", quantity: "1", unit_price: "0.00", tax_rate: "0", tax_code_id: "", account_id: defaultRevId }])
                }
              >
                Add Line
              </Button>
            </div>
            {lines.map((line, i) => (
              <div key={i} className="grid grid-cols-12 gap-2 items-center">
                <Input className="col-span-4" placeholder="Description" value={line.description} onChange={(e) => setLines(lines.map((x, idx) => (idx === i ? { ...x, description: e.target.value } : x)))} />
                <Input className="col-span-1" type="number" step="0.01" value={line.quantity} onChange={(e) => setLines(lines.map((x, idx) => (idx === i ? { ...x, quantity: e.target.value } : x)))} />
                <Input className="col-span-2" type="number" step="0.01" value={line.unit_price} onChange={(e) => setLines(lines.map((x, idx) => (idx === i ? { ...x, unit_price: e.target.value } : x)))} />
                <Select
                  className="col-span-2"
                  value={line.tax_code_id}
                  onChange={(e) => {
                    const tc = (taxCodes ?? []).find((t) => t.id === e.target.value);
                    setLines(lines.map((x, idx) => (idx === i ? { ...x, tax_code_id: e.target.value, tax_rate: tc?.current_rate ?? x.tax_rate } : x)));
                  }}
                >
                  <option value="">Tax {line.tax_rate}%</option>
                  {(taxCodes ?? []).map((t) => (
                    <option key={t.id} value={t.id}>{t.code} ({t.current_rate ?? "0"}%)</option>
                  ))}
                </Select>
                <Select className="col-span-2" value={line.account_id || defaultRevId} onChange={(e) => setLines(lines.map((x, idx) => (idx === i ? { ...x, account_id: e.target.value } : x)))}>
                  {revenueAccounts.map((a) => (
                    <option key={a.id} value={a.id}>{a.code} {a.name}</option>
                  ))}
                </Select>
                {lines.length > 1 && (
                  <button type="button" className="col-span-1 text-rose-500 flex justify-center" onClick={() => setLines(lines.filter((_, idx) => idx !== i))}>
                    <Trash2 className="w-4 h-4" />
                  </button>
                )}
              </div>
            ))}
          </div>
          <div className="flex justify-end gap-2 pt-2 border-t border-[var(--border-subtle)]">
            <Button variant="ghost" onClick={() => setShowCreate(false)}>Cancel</Button>
            <Button onClick={() => createMut.mutate()} loading={createMut.isPending} disabled={!customerId || lines.some((l) => !l.description.trim())}>
              Create Quote
            </Button>
          </div>
        </div>
      </Modal>
    </div>
  );
}

export function PurchaseOrdersPanel({
  orgId,
  onConvertedToBill,
}: {
  orgId: string;
  onConvertedToBill?: () => void;
}) {
  const { hasPermission } = useAuth();
  const queryClient = useQueryClient();
  const [statusFilter, setStatusFilter] = useState("");
  const [showCreate, setShowCreate] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const [supplierId, setSupplierId] = useState("");
  const [issueDate, setIssueDate] = useState("2026-12-26");
  const [expectedDate, setExpectedDate] = useState("2027-01-10");
  const [referenceNumber, setReferenceNumber] = useState("");
  const [notes, setNotes] = useState("");
  const [lines, setLines] = useState<DraftDocLine[]>([
    { description: "", quantity: "1", unit_price: "0.00", tax_rate: "0", tax_code_id: "", account_id: "" },
  ]);

  const { data: pos, isLoading } = useQuery({
    queryKey: ["purchase-orders", orgId, statusFilter],
    queryFn: () => api.listPurchaseOrders(orgId, { status: statusFilter || undefined }),
    enabled: Boolean(orgId) && hasPermission("purchase_order:read"),
  });

  const { data: suppliers } = useQuery({
    queryKey: ["suppliers", orgId],
    queryFn: () => api.listSuppliers(orgId, { is_active: true }),
    enabled: Boolean(orgId) && hasPermission("supplier:read"),
  });

  const { data: accounts } = useQuery({
    queryKey: ["accounts", orgId],
    queryFn: () => api.listAccounts(orgId, { per_page: 200 }),
    enabled: Boolean(orgId),
  });

  const { data: taxCodes } = useQuery({
    queryKey: ["tax-codes", orgId],
    queryFn: () => api.listTaxCodes(orgId, { active_only: true }),
    enabled: Boolean(orgId) && hasPermission("tax:read"),
  });

  const expenseAccounts = (accounts?.items ?? []).filter(
    (a) =>
      a.is_active &&
      (a.account_type === "expenses" ||
        a.account_type === "cost_of_goods_sold" ||
        a.account_type === "other_expenses" ||
        a.account_type === "assets")
  );
  const defaultExpId = expenseAccounts[0]?.id ?? "";

  const invalidate = () => {
    queryClient.invalidateQueries({ queryKey: ["purchase-orders", orgId] });
    queryClient.invalidateQueries({ queryKey: ["bills", orgId] });
  };

  const createMut = useMutation({
    mutationFn: () =>
      api.createPurchaseOrder(orgId, {
        supplier_id: supplierId,
        reference_number: referenceNumber.trim() || undefined,
        issue_date: issueDate,
        expected_date: expectedDate || undefined,
        notes: notes.trim() || undefined,
        lines: lines.map((l) => ({
          description: l.description.trim(),
          quantity: l.quantity,
          unit_price: l.unit_price,
          tax_rate: l.tax_rate || "0",
          tax_code_id: l.tax_code_id || undefined,
          expense_account_id: l.account_id || defaultExpId,
        })),
      }),
    onSuccess: (res) => {
      invalidate();
      setShowCreate(false);
      setNotice(`Purchase Order ${res.purchase_order.po_number} created.`);
      setErrorMsg(null);
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Failed to create PO"),
  });

  const transitionMut = useMutation({
    mutationFn: ({ id, op }: { id: string; op: "approve" | "cancel" }) =>
      op === "approve" ? api.approvePurchaseOrder(orgId, id) : api.cancelPurchaseOrder(orgId, id),
    onSuccess: () => {
      invalidate();
      setNotice("Purchase order updated.");
      setErrorMsg(null);
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Action failed"),
  });

  const convertMut = useMutation({
    mutationFn: (id: string) => api.convertPoToBill(orgId, id),
    onSuccess: (res) => {
      invalidate();
      setNotice(`Converted PO to Draft Bill ${res.bill_number}.`);
      setErrorMsg(null);
      onConvertedToBill?.();
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Conversion failed"),
  });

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
          title="Purchase Orders"
          subtitle="Authorize vendor spend before receipt and convert approved POs to Supplier Bills"
          action={
            <div className="flex items-center gap-2">
              <Select value={statusFilter} onChange={(e) => setStatusFilter(e.target.value)}>
                <option value="">All Statuses</option>
                <option value="draft">Draft</option>
                <option value="approved">Approved</option>
                <option value="converted">Converted</option>
                <option value="cancelled">Cancelled</option>
              </Select>
              {hasPermission("purchase_order:manage") && (
                <Button
                  size="sm"
                  icon={<FilePlus2 className="w-3.5 h-3.5" />}
                  onClick={() => {
                    if (!supplierId && suppliers?.items?.[0]) setSupplierId(suppliers.items[0].id);
                    setShowCreate(true);
                  }}
                >
                  New PO
                </Button>
              )}
            </div>
          }
        />
        <CardBody>
          <DataTable<PurchaseOrder>
            loading={isLoading}
            data={pos?.items ?? []}
            rowKey={(po) => po.id}
            emptyTitle="No purchase orders yet"
            emptyDescription="Issue a purchase order to approve planned supplier spending."
            columns={[
              { key: "number", header: "PO #", render: (po) => <span className="font-mono font-semibold">{po.po_number}</span> },
              { key: "supplier", header: "Supplier", render: (po) => po.supplier_name },
              { key: "issue", header: "Order Date", render: (po) => po.issue_date },
              { key: "expected", header: "Expected Date", render: (po) => po.expected_date },
              {
                key: "total",
                header: "Total",
                align: "right",
                render: (po) => <span className="font-mono font-semibold">{po.total_amount} {po.currency_code}</span>,
              },
              {
                key: "status",
                header: "Status",
                render: (po) => <Badge variant={statusBadgeVariant(po.status)}>{po.status}</Badge>,
              },
              {
                key: "actions",
                header: "Workflow",
                align: "right",
                render: (po) => (
                  <div className="flex justify-end gap-1.5">
                    {(po.status === "draft" || po.status === "sent") && hasPermission("purchase_order:approve") && (
                      <Button size="sm" variant="outline" icon={<CheckCircle2 className="w-3 h-3" />} onClick={() => transitionMut.mutate({ id: po.id, op: "approve" })}>
                        Approve
                      </Button>
                    )}
                    {(po.status === "draft" || po.status === "approved") && hasPermission("purchase_order:manage") && (
                      <Button size="sm" variant="primary" icon={<ArrowRightCircle className="w-3 h-3" />} onClick={() => convertMut.mutate(po.id)}>
                        Convert to Bill
                      </Button>
                    )}
                    {po.status === "draft" && hasPermission("purchase_order:manage") && (
                      <Button size="sm" variant="ghost" icon={<XCircle className="w-3 h-3" />} onClick={() => transitionMut.mutate({ id: po.id, op: "cancel" })}>
                        Cancel
                      </Button>
                    )}
                  </div>
                ),
              },
            ]}
          />
        </CardBody>
      </Card>

      <Modal open={showCreate} onClose={() => setShowCreate(false)} title="New Purchase Order" maxWidth="max-w-4xl">
        <div className="space-y-4">
          <div className="grid grid-cols-1 md:grid-cols-4 gap-3">
            <Field label="Supplier" className="md:col-span-2">
              <Select value={supplierId} onChange={(e) => setSupplierId(e.target.value)}>
                <option value="">Select supplier...</option>
                {(suppliers?.items ?? []).map((s) => (
                  <option key={s.id} value={s.id}>{s.name} ({s.code})</option>
                ))}
              </Select>
            </Field>
            <Field label="Order Date">
              <Input type="date" value={issueDate} onChange={(e) => setIssueDate(e.target.value)} />
            </Field>
            <Field label="Expected Date">
              <Input type="date" value={expectedDate} onChange={(e) => setExpectedDate(e.target.value)} />
            </Field>
          </div>
          <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
            <Field label="Reference #">
              <Input value={referenceNumber} onChange={(e) => setReferenceNumber(e.target.value)} placeholder="Internal requisition #" />
            </Field>
            <Field label="Notes">
              <Input value={notes} onChange={(e) => setNotes(e.target.value)} placeholder="Delivery instructions" />
            </Field>
          </div>
          <div className="space-y-2">
            <div className="flex items-center justify-between">
              <span className="text-xs font-semibold uppercase tracking-wide text-[var(--text-muted)]">Order Lines</span>
              <Button
                size="sm"
                variant="outline"
                icon={<Plus className="w-3 h-3" />}
                onClick={() =>
                  setLines([...lines, { description: "", quantity: "1", unit_price: "0.00", tax_rate: "0", tax_code_id: "", account_id: defaultExpId }])
                }
              >
                Add Line
              </Button>
            </div>
            {lines.map((line, i) => (
              <div key={i} className="grid grid-cols-12 gap-2 items-center">
                <Input className="col-span-4" placeholder="Description" value={line.description} onChange={(e) => setLines(lines.map((x, idx) => (idx === i ? { ...x, description: e.target.value } : x)))} />
                <Input className="col-span-1" type="number" step="0.01" value={line.quantity} onChange={(e) => setLines(lines.map((x, idx) => (idx === i ? { ...x, quantity: e.target.value } : x)))} />
                <Input className="col-span-2" type="number" step="0.01" value={line.unit_price} onChange={(e) => setLines(lines.map((x, idx) => (idx === i ? { ...x, unit_price: e.target.value } : x)))} />
                <Select
                  className="col-span-2"
                  value={line.tax_code_id}
                  onChange={(e) => {
                    const tc = (taxCodes ?? []).find((t) => t.id === e.target.value);
                    setLines(lines.map((x, idx) => (idx === i ? { ...x, tax_code_id: e.target.value, tax_rate: tc?.current_rate ?? x.tax_rate } : x)));
                  }}
                >
                  <option value="">Tax {line.tax_rate}%</option>
                  {(taxCodes ?? []).map((t) => (
                    <option key={t.id} value={t.id}>{t.code} ({t.current_rate ?? "0"}%)</option>
                  ))}
                </Select>
                <Select className="col-span-2" value={line.account_id || defaultExpId} onChange={(e) => setLines(lines.map((x, idx) => (idx === i ? { ...x, account_id: e.target.value } : x)))}>
                  {expenseAccounts.map((a) => (
                    <option key={a.id} value={a.id}>{a.code} {a.name}</option>
                  ))}
                </Select>
                {lines.length > 1 && (
                  <button type="button" className="col-span-1 text-rose-500 flex justify-center" onClick={() => setLines(lines.filter((_, idx) => idx !== i))}>
                    <Trash2 className="w-4 h-4" />
                  </button>
                )}
              </div>
            ))}
          </div>
          <div className="flex justify-end gap-2 pt-2 border-t border-[var(--border-subtle)]">
            <Button variant="ghost" onClick={() => setShowCreate(false)}>Cancel</Button>
            <Button onClick={() => createMut.mutate()} loading={createMut.isPending} disabled={!supplierId || lines.some((l) => !l.description.trim())}>
              Create Purchase Order
            </Button>
          </div>
        </div>
      </Modal>
    </div>
  );
}

export function CreditNotesPanel({
  orgId,
  creditType,
}: {
  orgId: string;
  creditType: "sales_credit" | "vendor_credit";
}) {
  const { hasPermission } = useAuth();
  const queryClient = useQueryClient();
  const isSales = creditType === "sales_credit";
  const [showCreate, setShowCreate] = useState(false);
  const [applyTargetCn, setApplyTargetCn] = useState<CreditNote | null>(null);
  const [targetDocId, setTargetDocId] = useState("");
  const [applyAmount, setApplyAmount] = useState("");
  const [applyDate, setApplyDate] = useState("2026-12-26");
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const [partyId, setPartyId] = useState("");
  const [issueDate, setIssueDate] = useState("2026-12-26");
  const [reason, setReason] = useState("");
  const [lines, setLines] = useState<DraftDocLine[]>([
    { description: "", quantity: "1", unit_price: "0.00", tax_rate: "0", tax_code_id: "", account_id: "" },
  ]);

  const { data: creditNotes, isLoading } = useQuery({
    queryKey: ["credit-notes", orgId, creditType],
    queryFn: () => api.listCreditNotes(orgId, { credit_type: creditType }),
    enabled: Boolean(orgId) && hasPermission("credit_note:read"),
  });

  const { data: customers } = useQuery({
    queryKey: ["customers", orgId],
    queryFn: () => api.listCustomers(orgId, { is_active: true }),
    enabled: Boolean(orgId) && isSales && hasPermission("customer:read"),
  });

  const { data: suppliers } = useQuery({
    queryKey: ["suppliers", orgId],
    queryFn: () => api.listSuppliers(orgId, { is_active: true }),
    enabled: Boolean(orgId) && !isSales && hasPermission("supplier:read"),
  });

  const { data: invoices } = useQuery({
    queryKey: ["invoices", orgId],
    queryFn: () => api.listInvoices(orgId),
    enabled: Boolean(orgId) && isSales && hasPermission("invoice:read"),
  });

  const { data: bills } = useQuery({
    queryKey: ["bills", orgId],
    queryFn: () => api.listBills(orgId),
    enabled: Boolean(orgId) && !isSales && hasPermission("bill:read"),
  });

  const { data: accounts } = useQuery({
    queryKey: ["accounts", orgId],
    queryFn: () => api.listAccounts(orgId, { per_page: 200 }),
    enabled: Boolean(orgId),
  });

  const eligibleAccounts = (accounts?.items ?? []).filter((a) =>
    isSales
      ? a.is_active && (a.account_type === "revenue" || a.account_type === "other_income")
      : a.is_active && (a.account_type === "expenses" || a.account_type === "cost_of_goods_sold")
  );
  const defaultAcctId = eligibleAccounts[0]?.id ?? "";

  const invalidate = () => {
    queryClient.invalidateQueries({ queryKey: ["credit-notes", orgId] });
    queryClient.invalidateQueries({ queryKey: ["invoices", orgId] });
    queryClient.invalidateQueries({ queryKey: ["bills", orgId] });
    queryClient.invalidateQueries({ queryKey: ["ar-aging", orgId] });
    queryClient.invalidateQueries({ queryKey: ["ap-aging", orgId] });
  };

  const createMut = useMutation({
    mutationFn: () =>
      api.createCreditNote(orgId, {
        credit_type: creditType,
        customer_id: isSales ? partyId : undefined,
        supplier_id: !isSales ? partyId : undefined,
        issue_date: issueDate,
        reason: reason.trim() || undefined,
        lines: lines.map((l) => ({
          description: l.description.trim(),
          quantity: l.quantity,
          unit_price: l.unit_price,
          tax_rate: l.tax_rate || "0",
          account_id: l.account_id || defaultAcctId,
        })),
      }),
    onSuccess: (res) => {
      invalidate();
      setShowCreate(false);
      setNotice(`${res.credit_note.credit_note_number} created as draft.`);
      setErrorMsg(null);
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Failed to create credit note"),
  });

  const approveMut = useMutation({
    mutationFn: (cnId: string) => api.approveCreditNote(orgId, cnId),
    onSuccess: (res) => {
      invalidate();
      setNotice(`${res.credit_note.credit_note_number} approved and posted to GL.`);
      setErrorMsg(null);
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Approval failed"),
  });

  const applyMut = useMutation({
    mutationFn: () =>
      api.applyCreditNote(orgId, applyTargetCn!.id, {
        target_id: targetDocId,
        amount: applyAmount,
        applied_date: applyDate,
      }),
    onSuccess: (res) => {
      invalidate();
      setApplyTargetCn(null);
      setNotice(`Applied credit to ${isSales ? "invoice" : "bill"} (${res.credit_note.status}).`);
      setErrorMsg(null);
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Apply credit failed"),
  });

  const openTargets = isSales
    ? (invoices?.items ?? []).filter(
        (inv) =>
          inv.customer_id === applyTargetCn?.customer_id &&
          (inv.status === "approved" || inv.status === "sent" || inv.status === "partially_paid") &&
          Number(inv.total_amount) - Number(inv.amount_paid) > 0
      )
    : (bills?.items ?? []).filter(
        (b) =>
          b.supplier_id === applyTargetCn?.supplier_id &&
          (b.status === "approved" || b.status === "partially_paid") &&
          Number(b.total_amount) - Number(b.amount_paid) > 0
      );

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
          title={isSales ? "Sales Credit Notes" : "Vendor Credits"}
          subtitle={
            isSales
              ? "Issue customer credits/refunds, post balanced AR reversal journals, and offset open invoices"
              : "Record supplier credit memos, post balanced AP credit journals, and reduce open bills"
          }
          action={
            hasPermission("credit_note:manage") && (
              <Button
                size="sm"
                icon={<FilePlus2 className="w-3.5 h-3.5" />}
                onClick={() => {
                  const first = isSales ? customers?.items?.[0]?.id : suppliers?.items?.[0]?.id;
                  if (!partyId && first) setPartyId(first);
                  setShowCreate(true);
                }}
              >
                New {isSales ? "Credit Note" : "Vendor Credit"}
              </Button>
            )
          }
        />
        <CardBody>
          <DataTable<CreditNote>
            loading={isLoading}
            data={creditNotes?.items ?? []}
            rowKey={(cn) => cn.id}
            emptyTitle={isSales ? "No sales credit notes" : "No vendor credits"}
            emptyDescription="Create a credit note to adjust billing amounts while keeping the General Ledger auditable."
            columns={[
              { key: "number", header: "Credit #", render: (cn) => <span className="font-mono font-semibold">{cn.credit_note_number}</span> },
              { key: "party", header: isSales ? "Customer" : "Supplier", render: (cn) => cn.party_name },
              { key: "date", header: "Date", render: (cn) => cn.issue_date },
              { key: "total", header: "Total Credit", align: "right", render: (cn) => <span className="font-mono font-semibold">{cn.total_amount} {cn.currency_code}</span> },
              { key: "applied", header: "Applied", align: "right", render: (cn) => <span className="font-mono">{cn.amount_applied}</span> },
              { key: "status", header: "Status", render: (cn) => <Badge variant={statusBadgeVariant(cn.status)}>{cn.status}</Badge> },
              {
                key: "actions",
                header: "Actions",
                align: "right",
                render: (cn) => (
                  <div className="flex justify-end gap-1.5">
                    {cn.status === "draft" && hasPermission("credit_note:approve") && (
                      <Button size="sm" variant="outline" icon={<CheckCircle2 className="w-3 h-3" />} onClick={() => approveMut.mutate(cn.id)}>
                        Approve & Post GL
                      </Button>
                    )}
                    {(cn.status === "approved" || cn.status === "partially_applied") && hasPermission("credit_note:manage") && (
                      <Button
                        size="sm"
                        variant="primary"
                        onClick={() => {
                          setApplyTargetCn(cn);
                          setApplyAmount((Number(cn.total_amount) - Number(cn.amount_applied)).toFixed(2));
                          setTargetDocId("");
                        }}
                      >
                        Apply to {isSales ? "Invoice" : "Bill"}
                      </Button>
                    )}
                  </div>
                ),
              },
            ]}
          />
        </CardBody>
      </Card>

      <Modal open={showCreate} onClose={() => setShowCreate(false)} title={isSales ? "New Sales Credit Note" : "New Vendor Credit"} maxWidth="max-w-3xl">
        <div className="space-y-4">
          <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
            <Field label={isSales ? "Customer" : "Supplier"} className="md:col-span-2">
              <Select value={partyId} onChange={(e) => setPartyId(e.target.value)}>
                <option value="">Select {isSales ? "customer" : "supplier"}...</option>
                {(isSales ? customers?.items ?? [] : suppliers?.items ?? []).map((p) => (
                  <option key={p.id} value={p.id}>{p.name} ({p.code})</option>
                ))}
              </Select>
            </Field>
            <Field label="Credit Date">
              <Input type="date" value={issueDate} onChange={(e) => setIssueDate(e.target.value)} />
            </Field>
          </div>
          <Field label="Reason">
            <Input value={reason} onChange={(e) => setReason(e.target.value)} placeholder="Return, SLA credit, billing adjustment" />
          </Field>
          <div className="space-y-2">
            {lines.map((line, i) => (
              <div key={i} className="grid grid-cols-12 gap-2 items-center">
                <Input className="col-span-5" placeholder="Description" value={line.description} onChange={(e) => setLines(lines.map((x, idx) => (idx === i ? { ...x, description: e.target.value } : x)))} />
                <Input className="col-span-2" type="number" step="0.01" value={line.quantity} onChange={(e) => setLines(lines.map((x, idx) => (idx === i ? { ...x, quantity: e.target.value } : x)))} />
                <Input className="col-span-2" type="number" step="0.01" value={line.unit_price} onChange={(e) => setLines(lines.map((x, idx) => (idx === i ? { ...x, unit_price: e.target.value } : x)))} />
                <Select className="col-span-3" value={line.account_id || defaultAcctId} onChange={(e) => setLines(lines.map((x, idx) => (idx === i ? { ...x, account_id: e.target.value } : x)))}>
                  {eligibleAccounts.map((a) => (
                    <option key={a.id} value={a.id}>{a.code} {a.name}</option>
                  ))}
                </Select>
              </div>
            ))}
          </div>
          <div className="flex justify-end gap-2 pt-2 border-t border-[var(--border-subtle)]">
            <Button variant="ghost" onClick={() => setShowCreate(false)}>Cancel</Button>
            <Button onClick={() => createMut.mutate()} loading={createMut.isPending} disabled={!partyId || lines.some((l) => !l.description.trim())}>
              Create Credit Note
            </Button>
          </div>
        </div>
      </Modal>

      <Modal
        open={Boolean(applyTargetCn)}
        onClose={() => setApplyTargetCn(null)}
        title={`Apply ${applyTargetCn?.credit_note_number ?? ""} to Open ${isSales ? "Invoice" : "Bill"}`}
      >
        <div className="space-y-4">
          <Field label={isSales ? "Open Invoice" : "Open Bill"}>
            <Select value={targetDocId} onChange={(e) => setTargetDocId(e.target.value)}>
              <option value="">Select open document...</option>
              {openTargets.map((doc: any) => (
                <option key={doc.id} value={doc.id}>
                  {"invoice_number" in doc ? doc.invoice_number : doc.bill_number} — Balance:{" "}
                  {(Number(doc.total_amount) - Number(doc.amount_paid)).toFixed(2)} {doc.currency_code}
                </option>
              ))}
            </Select>
          </Field>
          <div className="grid grid-cols-2 gap-3">
            <Field label="Amount to Apply">
              <Input type="number" step="0.01" value={applyAmount} onChange={(e) => setApplyAmount(e.target.value)} />
            </Field>
            <Field label="Application Date">
              <Input type="date" value={applyDate} onChange={(e) => setApplyDate(e.target.value)} />
            </Field>
          </div>
          <div className="flex justify-end gap-2">
            <Button variant="ghost" onClick={() => setApplyTargetCn(null)}>Cancel</Button>
            <Button onClick={() => applyMut.mutate()} loading={applyMut.isPending} disabled={!targetDocId || !applyAmount}>
              Apply Credit
            </Button>
          </div>
        </div>
      </Modal>
    </div>
  );
}

export function DebitNotesPanel({
  orgId,
  debitType,
}: {
  orgId: string;
  debitType: "vendor_debit" | "sales_debit";
}) {
  const { hasPermission } = useAuth();
  const queryClient = useQueryClient();
  const isVendorDebit = debitType === "vendor_debit";
  const [showCreate, setShowCreate] = useState(false);
  const [applyTargetDn, setApplyTargetDn] = useState<DebitNote | null>(null);
  const [targetBillId, setTargetBillId] = useState("");
  const [applyAmount, setApplyAmount] = useState("");
  const [applyDate, setApplyDate] = useState("2026-12-26");
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const [partyId, setPartyId] = useState("");
  const [issueDate, setIssueDate] = useState("2026-12-26");
  const [reason, setReason] = useState("");
  const [lines, setLines] = useState<DraftDocLine[]>([
    { description: "", quantity: "1", unit_price: "0.00", tax_rate: "0", tax_code_id: "", account_id: "" },
  ]);

  const { data: debitNotes, isLoading } = useQuery({
    queryKey: ["debit-notes", orgId, debitType],
    queryFn: () => api.listDebitNotes(orgId, { debit_type: debitType }),
    enabled: Boolean(orgId) && hasPermission("debit_note:read"),
  });

  const { data: suppliers } = useQuery({
    queryKey: ["suppliers", orgId],
    queryFn: () => api.listSuppliers(orgId, { is_active: true }),
    enabled: Boolean(orgId) && isVendorDebit && hasPermission("supplier:read"),
  });

  const { data: customers } = useQuery({
    queryKey: ["customers", orgId],
    queryFn: () => api.listCustomers(orgId, { is_active: true }),
    enabled: Boolean(orgId) && !isVendorDebit && hasPermission("customer:read"),
  });

  const { data: bills } = useQuery({
    queryKey: ["bills", orgId],
    queryFn: () => api.listBills(orgId, {}),
    enabled: Boolean(orgId) && isVendorDebit && hasPermission("bill:read"),
  });

  const { data: accounts } = useQuery({
    queryKey: ["accounts", orgId],
    queryFn: () => api.listAccounts(orgId, { per_page: 200 }),
    enabled: Boolean(orgId),
  });

  const eligibleAccounts = (accounts?.items ?? []).filter((a) =>
    isVendorDebit
      ? a.is_active && (a.account_type === "expenses" || a.account_type === "cost_of_goods_sold")
      : a.is_active && (a.account_type === "revenue" || a.account_type === "other_income")
  );
  const defaultAcctId = eligibleAccounts[0]?.id ?? "";

  const invalidate = () => {
    queryClient.invalidateQueries({ queryKey: ["debit-notes", orgId] });
    queryClient.invalidateQueries({ queryKey: ["bills", orgId] });
    queryClient.invalidateQueries({ queryKey: ["invoices", orgId] });
    queryClient.invalidateQueries({ queryKey: ["ap-aging", orgId] });
    queryClient.invalidateQueries({ queryKey: ["ar-aging", orgId] });
  };

  const createMut = useMutation({
    mutationFn: () =>
      api.createDebitNote(orgId, {
        debit_type: debitType,
        supplier_id: isVendorDebit ? partyId : undefined,
        customer_id: !isVendorDebit ? partyId : undefined,
        issue_date: issueDate,
        reason: reason.trim() || undefined,
        lines: lines.map((l) => ({
          description: l.description.trim(),
          quantity: l.quantity,
          unit_price: l.unit_price,
          tax_rate: l.tax_rate || "0",
          account_id: l.account_id || defaultAcctId,
        })),
      }),
    onSuccess: (res) => {
      invalidate();
      setShowCreate(false);
      setReason("");
      setLines([{ description: "", quantity: "1", unit_price: "0.00", tax_rate: "0", tax_code_id: "", account_id: "" }]);
      setNotice(`${res.debit_note.debit_note_number} created as draft.`);
      setErrorMsg(null);
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Failed to create debit note"),
  });

  const approveMut = useMutation({
    mutationFn: (dnId: string) => api.approveDebitNote(orgId, dnId),
    onSuccess: (res) => {
      invalidate();
      setNotice(`${res.debit_note.debit_note_number} approved and posted to GL.`);
      setErrorMsg(null);
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Approval failed"),
  });

  const applyMut = useMutation({
    mutationFn: () =>
      api.applyDebitNote(orgId, applyTargetDn!.id, {
        target_id: targetBillId,
        amount: applyAmount,
        applied_date: applyDate,
      }),
    onSuccess: (res) => {
      invalidate();
      setApplyTargetDn(null);
      setNotice(`Applied debit note to supplier bill (${res.debit_note.status}).`);
      setErrorMsg(null);
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Apply debit note failed"),
  });

  const openBills = (bills?.items ?? []).filter(
    (b) =>
      b.supplier_id === applyTargetDn?.supplier_id &&
      (b.status === "approved" || b.status === "partially_paid") &&
      Number(b.total_amount) - Number(b.amount_paid) > 0
  );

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
          title={isVendorDebit ? "Purchase Debit Notes" : "Sales Debit Notes"}
          subtitle={
            isVendorDebit
              ? "Issue debit notes to suppliers for purchase returns or overcharges and offset open AP bills"
              : "Issue supplementary debit notes to customers for price revisions or additional charges"
          }
          action={
            hasPermission("debit_note:manage") && (
              <Button
                size="sm"
                icon={<FilePlus2 className="w-3.5 h-3.5" />}
                onClick={() => {
                  const first = isVendorDebit ? suppliers?.items?.[0]?.id : customers?.items?.[0]?.id;
                  if (!partyId && first) setPartyId(first);
                  setShowCreate(true);
                }}
              >
                New Debit Note
              </Button>
            )
          }
        />
        <CardBody>
          <DataTable<DebitNote>
            loading={isLoading}
            data={debitNotes?.items ?? []}
            rowKey={(dn) => dn.id}
            emptyTitle={isVendorDebit ? "No purchase debit notes" : "No sales debit notes"}
            emptyDescription="Create a debit note for returns, supplementary billing, or vendor adjustments."
            columns={[
              { key: "number", header: "Debit #", render: (dn) => <span className="font-mono font-semibold">{dn.debit_note_number}</span> },
              { key: "party", header: isVendorDebit ? "Supplier" : "Customer", render: (dn) => dn.party_name },
              { key: "date", header: "Date", render: (dn) => dn.issue_date },
              { key: "total", header: "Total Debit", align: "right", render: (dn) => <span className="font-mono font-semibold">{dn.total_amount} {dn.currency_code}</span> },
              { key: "applied", header: "Applied", align: "right", render: (dn) => <span className="font-mono">{dn.amount_applied}</span> },
              { key: "status", header: "Status", render: (dn) => <Badge variant={statusBadgeVariant(dn.status)}>{dn.status}</Badge> },
              {
                key: "actions",
                header: "Actions",
                align: "right",
                render: (dn) => (
                  <div className="flex justify-end gap-1.5">
                    {dn.status === "draft" && hasPermission("debit_note:approve") && (
                      <Button size="sm" variant="outline" icon={<CheckCircle2 className="w-3 h-3" />} onClick={() => approveMut.mutate(dn.id)}>
                        Approve & Post GL
                      </Button>
                    )}
                    {isVendorDebit && (dn.status === "approved" || dn.status === "partially_applied") && hasPermission("debit_note:manage") && (
                      <Button
                        size="sm"
                        variant="primary"
                        onClick={() => {
                          setApplyTargetDn(dn);
                          setApplyAmount((Number(dn.total_amount) - Number(dn.amount_applied)).toFixed(2));
                          setTargetBillId("");
                        }}
                      >
                        Apply to Bill
                      </Button>
                    )}
                  </div>
                ),
              },
            ]}
          />
        </CardBody>
      </Card>

      <Modal open={showCreate} onClose={() => setShowCreate(false)} title={isVendorDebit ? "New Purchase Debit Note" : "New Sales Debit Note"} maxWidth="max-w-3xl">
        <div className="space-y-4">
          <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
            <Field label={isVendorDebit ? "Supplier" : "Customer"} className="md:col-span-2">
              <Select value={partyId} onChange={(e) => setPartyId(e.target.value)}>
                <option value="">Select {isVendorDebit ? "supplier" : "customer"}...</option>
                {(isVendorDebit ? suppliers?.items ?? [] : customers?.items ?? []).map((p) => (
                  <option key={p.id} value={p.id}>{p.name} ({p.code})</option>
                ))}
              </Select>
            </Field>
            <Field label="Debit Date">
              <Input type="date" value={issueDate} onChange={(e) => setIssueDate(e.target.value)} />
            </Field>
          </div>
          <Field label="Reason">
            <Input value={reason} onChange={(e) => setReason(e.target.value)} placeholder="Goods returned, freight surcharge, rate adjustment" />
          </Field>
          <div className="space-y-2">
            {lines.map((line, i) => (
              <div key={i} className="grid grid-cols-12 gap-2 items-center">
                <Input className="col-span-5" placeholder="Description" value={line.description} onChange={(e) => setLines(lines.map((x, idx) => (idx === i ? { ...x, description: e.target.value } : x)))} />
                <Input className="col-span-2" type="number" step="0.01" value={line.quantity} onChange={(e) => setLines(lines.map((x, idx) => (idx === i ? { ...x, quantity: e.target.value } : x)))} />
                <Input className="col-span-2" type="number" step="0.01" value={line.unit_price} onChange={(e) => setLines(lines.map((x, idx) => (idx === i ? { ...x, unit_price: e.target.value } : x)))} />
                <Select className="col-span-3" value={line.account_id || defaultAcctId} onChange={(e) => setLines(lines.map((x, idx) => (idx === i ? { ...x, account_id: e.target.value } : x)))}>
                  {eligibleAccounts.map((a) => (
                    <option key={a.id} value={a.id}>{a.code} {a.name}</option>
                  ))}
                </Select>
              </div>
            ))}
          </div>
          <div className="flex justify-end gap-2 pt-2 border-t border-[var(--border-subtle)]">
            <Button variant="ghost" onClick={() => setShowCreate(false)}>Cancel</Button>
            <Button onClick={() => createMut.mutate()} loading={createMut.isPending} disabled={!partyId || lines.some((l) => !l.description.trim())}>
              Create Debit Note
            </Button>
          </div>
        </div>
      </Modal>

      <Modal
        open={Boolean(applyTargetDn)}
        onClose={() => setApplyTargetDn(null)}
        title={`Apply ${applyTargetDn?.debit_note_number ?? ""} to Open Bill`}
      >
        <div className="space-y-4">
          <Field label="Open Supplier Bill">
            <Select value={targetBillId} onChange={(e) => setTargetBillId(e.target.value)}>
              <option value="">Select open bill...</option>
              {openBills.map((doc) => (
                <option key={doc.id} value={doc.id}>
                  {doc.bill_number} — Balance: {(Number(doc.total_amount) - Number(doc.amount_paid)).toFixed(2)} {doc.currency_code}
                </option>
              ))}
            </Select>
          </Field>
          <div className="grid grid-cols-2 gap-3">
            <Field label="Amount to Apply">
              <Input type="number" step="0.01" value={applyAmount} onChange={(e) => setApplyAmount(e.target.value)} />
            </Field>
            <Field label="Application Date">
              <Input type="date" value={applyDate} onChange={(e) => setApplyDate(e.target.value)} />
            </Field>
          </div>
          <div className="flex justify-end gap-2">
            <Button variant="ghost" onClick={() => setApplyTargetDn(null)}>Cancel</Button>
            <Button onClick={() => applyMut.mutate()} loading={applyMut.isPending} disabled={!targetBillId || !applyAmount}>
              Apply Debit Note
            </Button>
          </div>
        </div>
      </Modal>
    </div>
  );
}
