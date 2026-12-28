import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { CheckCircle2, CreditCard, Download, Plus, Receipt, Send, Trash2, UserPlus, XCircle } from "lucide-react";
import { api, ApiError } from "../services/api";
import { useOptionalActiveOrg } from "../hooks/useActiveOrg";
import { useAuth } from "../hooks/useAuth";
import type { InvoiceDetail } from "../types/api";
import {
  Alert,
  Badge,
  Button,
  Card,
  CardBody,
  CardHeader,
  EmptyState,
  Field,
  Input,
  NoActiveOrgCard,
  PageHeader,
  Select,
  Table,
  TableContainer,
  TableSkeleton,
  Tbody,
  Td,
  Th,
  Thead,
  Tr,
  statusBadgeVariant,
} from "../components/ui";

interface DraftInvoiceLine {
  description: string;
  quantity: string;
  unit_price: string;
  tax_rate: string;
  tax_code_id: string;
  inventory_item_id: string;
  revenue_account_id: string;
}

export function InvoicesPage({ embedded = false }: { embedded?: boolean }) {
  const activeOrgCtx = useOptionalActiveOrg();
  const activeOrg = activeOrgCtx?.activeOrg ?? null;
  const activeOrgId = activeOrgCtx?.activeOrgId ?? null;
  const { hasPermission } = useAuth();
  const queryClient = useQueryClient();

  const [statusFilter, setStatusFilter] = useState("");
  const [showNewCustomer, setShowNewCustomer] = useState(false);
  const [showCreateInvoice, setShowCreateInvoice] = useState(false);
  const [selectedDetail, setSelectedDetail] = useState<InvoiceDetail | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  // Customer form
  const [custCode, setCustCode] = useState("");
  const [custName, setCustName] = useState("");
  const [custEmail, setCustEmail] = useState("");
  const [custTerms, setCustTerms] = useState("30");

  // Invoice form
  const [customerId, setCustomerId] = useState("");
  const [issueDate, setIssueDate] = useState("2026-12-26");
  const [dueDate, setDueDate] = useState("2027-01-25");
  const [currencyCode, setCurrencyCode] = useState("");
  const [exchangeRate, setExchangeRate] = useState("");
  const [referenceNumber, setReferenceNumber] = useState("");
  const [notes, setNotes] = useState("");
  const [lines, setLines] = useState<DraftInvoiceLine[]>([
    {
      description: "",
      quantity: "1",
      unit_price: "0.00",
      tax_rate: "0",
      tax_code_id: "",
      inventory_item_id: "",
      revenue_account_id: "",
    },
  ]);

  // Payment form
  const [payDate, setPayDate] = useState("2026-12-26");
  const [payAmount, setPayAmount] = useState("");
  const [payAccountId, setPayAccountId] = useState("");
  const [payMethod, setPayMethod] = useState("bank_transfer");
  const [payRef, setPayRef] = useState("");

  const { data: customers } = useQuery({
    queryKey: ["customers", activeOrgId],
    queryFn: () => api.listCustomers(activeOrgId!, { is_active: true }),
    enabled: Boolean(activeOrgId) && hasPermission("customer:read"),
  });

  const { data: invoices, isLoading } = useQuery({
    queryKey: ["invoices", activeOrgId, { statusFilter }],
    queryFn: () => api.listInvoices(activeOrgId!, { status: statusFilter || undefined }),
    enabled: Boolean(activeOrgId),
  });

  const { data: accounts } = useQuery({
    queryKey: ["accounts", activeOrgId, { is_active: true }],
    queryFn: () => api.listAccounts(activeOrgId!, { is_active: true }),
    enabled: Boolean(activeOrgId),
  });

  const { data: currencies } = useQuery({
    queryKey: ["currencies"],
    queryFn: api.listCurrencies,
  });

  const { data: taxCodes } = useQuery({
    queryKey: ["tax-codes", activeOrgId],
    queryFn: () => api.listTaxCodes(activeOrgId!, { active_only: true }),
    enabled: Boolean(activeOrgId) && hasPermission("tax:read"),
  });

  const { data: inventoryItems } = useQuery({
    queryKey: ["inventory-items", activeOrgId],
    queryFn: () => api.listInventoryItems(activeOrgId!, { active_only: true }),
    enabled: Boolean(activeOrgId) && hasPermission("inventory:read"),
  });

  const revenueAccounts = (accounts?.items ?? []).filter(
    (a) => a.account_type === "revenue" || a.account_type === "other_income"
  );
  const cashAccounts = (accounts?.items ?? []).filter((a) => a.account_type === "assets");

  const invalidateAll = () => {
    queryClient.invalidateQueries({ queryKey: ["customers", activeOrgId] });
    queryClient.invalidateQueries({ queryKey: ["invoices", activeOrgId] });
    queryClient.invalidateQueries({ queryKey: ["ar-aging", activeOrgId] });
    queryClient.invalidateQueries({ queryKey: ["customer-statement", activeOrgId] });
    queryClient.invalidateQueries({ queryKey: ["journals", activeOrgId] });
    queryClient.invalidateQueries({ queryKey: ["ledger", activeOrgId] });
    queryClient.invalidateQueries({ queryKey: ["trial-balance", activeOrgId] });
    queryClient.invalidateQueries({ queryKey: ["accounting-summary", activeOrgId] });
  };

  const customerMutation = useMutation({
    mutationFn: () =>
      api.createCustomer(activeOrgId!, {
        code: custCode,
        name: custName,
        email: custEmail || undefined,
        payment_terms_days: Number(custTerms) || 30,
      }),
    onSuccess: (created) => {
      setErrorMsg(null);
      setNotice(`Customer ${created.name} created.`);
      setCustCode("");
      setCustName("");
      setCustEmail("");
      setCustomerId(created.id);
      setShowNewCustomer(false);
      invalidateAll();
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Failed to create customer"),
  });

  const createInvoiceMutation = useMutation({
    mutationFn: () =>
      api.createInvoice(activeOrgId!, {
        customer_id: customerId,
        issue_date: issueDate,
        due_date: dueDate || undefined,
        currency_code: currencyCode || activeOrg?.functional_currency,
        exchange_rate: exchangeRate.trim() || undefined,
        reference_number: referenceNumber || undefined,
        notes: notes || undefined,
        lines: lines.map((l) => ({
          description: l.description,
          quantity: l.quantity,
          unit_price: l.unit_price,
          tax_rate: l.tax_rate,
          tax_code_id: l.tax_code_id || undefined,
          inventory_item_id: l.inventory_item_id || undefined,
          revenue_account_id: l.revenue_account_id,
        })),
      }),
    onSuccess: (created) => {
      setErrorMsg(null);
      setNotice(`Draft invoice ${created.invoice_number} created.`);
      setShowCreateInvoice(false);
      setSelectedDetail(created);
      setPayAmount((Number(created.total_amount) - Number(created.amount_paid)).toFixed(2));
      setLines([
        {
          description: "",
          quantity: "1",
          unit_price: "0.00",
          tax_rate: "0",
          tax_code_id: "",
          inventory_item_id: "",
          revenue_account_id: "",
        },
      ]);
      invalidateAll();
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Failed to create invoice"),
  });

  const lifecycleMutation = useMutation({
    mutationFn: async ({
      id,
      action,
    }: {
      id: string;
      action: "approve" | "send" | "cancel";
    }) => {
      if (action === "approve") return api.approveInvoice(activeOrgId!, id);
      if (action === "send") return api.sendInvoice(activeOrgId!, id);
      return api.cancelInvoice(activeOrgId!, id, "Cancelled from Sales & Invoices workspace");
    },
    onSuccess: (updated) => {
      setErrorMsg(null);
      setNotice(`Invoice ${updated.invoice_number} updated to '${updated.status}'.`);
      setSelectedDetail(updated);
      setPayAmount((Number(updated.total_amount) - Number(updated.amount_paid)).toFixed(2));
      invalidateAll();
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Invoice action failed"),
  });

  const paymentMutation = useMutation({
    mutationFn: () =>
      api.recordInvoicePayment(activeOrgId!, selectedDetail!.id, {
        payment_date: payDate,
        amount: payAmount,
        cash_account_id: payAccountId || undefined,
        payment_method: payMethod,
        reference: payRef || undefined,
      }),
    onSuccess: (updated) => {
      setErrorMsg(null);
      setNotice(`Payment recorded on ${updated.invoice_number} (${updated.status}).`);
      setSelectedDetail(updated);
      const remaining = Math.max(0, Number(updated.total_amount) - Number(updated.amount_paid));
      setPayAmount(remaining > 0 ? remaining.toFixed(2) : "");
      setPayRef("");
      invalidateAll();
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Payment failed"),
  });

  const inspectInvoice = async (invoiceId: string) => {
    if (!activeOrgId) return;
    setErrorMsg(null);
    const detail = await api.getInvoice(activeOrgId, invoiceId);
    setSelectedDetail(detail);
    const remaining = Math.max(0, Number(detail.total_amount) - Number(detail.amount_paid));
    setPayAmount(remaining > 0 ? remaining.toFixed(2) : "");
  };

  if (!activeOrgId) {
    return (
      <NoActiveOrgCard description="Select or create an active company to manage customers and sales invoices." />
    );
  }

  const actions = (
    <div className="flex flex-wrap gap-2">
      {hasPermission("customer:manage") && (
        <Button
          variant="outline"
          icon={<UserPlus className="w-4 h-4" />}
          onClick={() => setShowNewCustomer((v) => !v)}
        >
          New Customer
        </Button>
      )}
      {hasPermission("invoice:create") && (
        <Button
          icon={<Plus className="w-4 h-4" />}
          onClick={() => {
            setCurrencyCode(activeOrg?.functional_currency ?? "USD");
            if (!customerId && customers?.items[0]) {
              setCustomerId(customers.items[0].id);
            }
            if (!lines[0]?.revenue_account_id && revenueAccounts[0]) {
              setLines((prev) =>
                prev.map((l, idx) =>
                  idx === 0 ? { ...l, revenue_account_id: revenueAccounts[0].id } : l
                )
              );
            }
            setShowCreateInvoice((v) => !v);
          }}
        >
          Create Invoice
        </Button>
      )}
    </div>
  );

  return (
    <div className="space-y-6 animate-fade-up">
      {!embedded ? (
        <PageHeader
          title="Sales & Invoices (AR)"
          subtitle={`${activeOrg?.name ?? ""} (${activeOrg?.functional_currency ?? ""}) — Create customer invoices, post double-entry AR/Revenue journals, and record payments`}
          badge={
            <Badge variant="neutral" dot>
              {invoices?.total ?? 0} invoices
            </Badge>
          }
          actions={actions}
        />
      ) : (
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="text-sm font-medium text-[var(--text-secondary)]">
            Customer Invoices &amp; Receipts
          </div>
          {actions}
        </div>
      )}

      {notice && <Alert tone="success">{notice}</Alert>}
      {errorMsg && <Alert tone="error">{errorMsg}</Alert>}

      {showNewCustomer && (
        <Card>
          <CardHeader title="Add Customer" icon={<UserPlus className="w-4 h-4" />} />
          <CardBody className="space-y-4">
            <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-3">
              <Field label="Code">
                <Input
                  placeholder="Code (e.g. CUST-01)"
                  value={custCode}
                  onChange={(e) => setCustCode(e.target.value)}
                  className="uppercase font-mono"
                />
              </Field>
              <Field label="Customer Name">
                <Input
                  placeholder="Customer Name"
                  value={custName}
                  onChange={(e) => setCustName(e.target.value)}
                />
              </Field>
              <Field label="Billing Email">
                <Input
                  type="email"
                  placeholder="Billing Email"
                  value={custEmail}
                  onChange={(e) => setCustEmail(e.target.value)}
                />
              </Field>
              <Field label="Payment Terms (Days)">
                <Input
                  type="number"
                  placeholder="Terms (days)"
                  value={custTerms}
                  onChange={(e) => setCustTerms(e.target.value)}
                />
              </Field>
            </div>
            <div className="flex justify-end gap-2">
              <Button variant="outline" size="sm" onClick={() => setShowNewCustomer(false)}>
                Cancel
              </Button>
              <Button
                size="sm"
                loading={customerMutation.isPending}
                onClick={() => customerMutation.mutate()}
              >
                Save Customer
              </Button>
            </div>
          </CardBody>
        </Card>
      )}

      {showCreateInvoice && (
        <Card>
          <CardHeader
            title="Create Sales Invoice (Draft)"
            subtitle="Draft invoice creates AR / Revenue / Tax GL postings once approved"
            icon={<Receipt className="w-4 h-4" />}
          />
          <CardBody className="space-y-4">
            <div className="grid grid-cols-1 md:grid-cols-5 gap-4">
              <Field label="Customer" className="md:col-span-2">
                <Select
                  aria-label="Customer"
                  value={customerId}
                  onChange={(e) => setCustomerId(e.target.value)}
                >
                  <option value="">Select customer...</option>
                  {customers?.items.map((c) => (
                    <option key={c.id} value={c.id}>
                      {c.code} — {c.name}
                    </option>
                  ))}
                </Select>
              </Field>
              <Field label="Issue Date">
                <Input type="date" value={issueDate} onChange={(e) => setIssueDate(e.target.value)} />
              </Field>
              <Field label="Due Date">
                <Input type="date" value={dueDate} onChange={(e) => setDueDate(e.target.value)} />
              </Field>
              <Field label="Currency">
                <Select
                  aria-label="Invoice Currency"
                  value={currencyCode || activeOrg?.functional_currency || "USD"}
                  onChange={(e) => setCurrencyCode(e.target.value)}
                >
                  {currencies?.map((c) => (
                    <option key={c.code} value={c.code}>
                      {c.code} ({c.symbol})
                    </option>
                  ))}
                </Select>
              </Field>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
              <Input
                placeholder="Exchange Rate (auto if blank)"
                value={exchangeRate}
                onChange={(e) => setExchangeRate(e.target.value)}
                className="font-mono"
              />
              <Input
                placeholder="PO / Reference Number (optional)"
                value={referenceNumber}
                onChange={(e) => setReferenceNumber(e.target.value)}
              />
              <Input
                placeholder="Invoice notes"
                value={notes}
                onChange={(e) => setNotes(e.target.value)}
              />
            </div>

            <div className="space-y-2.5">
              <div className="flex items-center justify-between">
                <span className="text-xs font-semibold text-[var(--text-secondary)]">
                  Invoice Line Items
                </span>
                <Button
                  size="sm"
                  variant="ghost"
                  onClick={() =>
                    setLines((prev) => [
                      ...prev,
                      {
                        description: "",
                        quantity: "1",
                        unit_price: "0.00",
                        tax_rate: "0",
                        tax_code_id: "",
                        inventory_item_id: "",
                        revenue_account_id: revenueAccounts[0]?.id ?? "",
                      },
                    ])
                  }
                >
                  + Add Line Item
                </Button>
              </div>

              {lines.map((line, idx) => (
                <div key={idx} className="grid grid-cols-1 md:grid-cols-12 gap-2 items-center">
                  <div className="md:col-span-2">
                    <Select
                      aria-label="Inventory SKU"
                      value={line.inventory_item_id}
                      onChange={(e) => {
                        const item = (inventoryItems ?? []).find((x) => x.id === e.target.value);
                        setLines((prev) =>
                          prev.map((l, i) =>
                            i === idx
                              ? {
                                  ...l,
                                  inventory_item_id: e.target.value,
                                  description: item ? `${item.sku} — ${item.name}` : l.description,
                                  unit_price:
                                    item && Number(item.sale_price) > 0
                                      ? item.sale_price
                                      : l.unit_price,
                                }
                              : l
                          )
                        );
                      }}
                      className="text-xs px-2"
                    >
                      <option value="">Service / Freeform</option>
                      {(inventoryItems ?? []).map((item) => (
                        <option key={item.id} value={item.id}>
                          {item.sku} ({item.quantity_on_hand} on hand)
                        </option>
                      ))}
                    </Select>
                  </div>
                  <div className="md:col-span-3">
                    <Input
                      placeholder="Item or service description"
                      value={line.description}
                      onChange={(e) =>
                        setLines((prev) =>
                          prev.map((l, i) => (i === idx ? { ...l, description: e.target.value } : l))
                        )
                      }
                    />
                  </div>
                  <div className="md:col-span-2">
                    <Select
                      value={line.revenue_account_id}
                      onChange={(e) =>
                        setLines((prev) =>
                          prev.map((l, i) =>
                            i === idx ? { ...l, revenue_account_id: e.target.value } : l
                          )
                        )
                      }
                      className="text-xs px-2"
                    >
                      <option value="">Revenue account...</option>
                      {revenueAccounts.map((a) => (
                        <option key={a.id} value={a.id}>
                          {a.code} — {a.name}
                        </option>
                      ))}
                    </Select>
                  </div>
                  <div className="md:col-span-1">
                    <Input
                      placeholder="Qty"
                      value={line.quantity}
                      onChange={(e) =>
                        setLines((prev) =>
                          prev.map((l, i) => (i === idx ? { ...l, quantity: e.target.value } : l))
                        )
                      }
                      className="font-mono text-right px-2"
                    />
                  </div>
                  <div className="md:col-span-1">
                    <Input
                      placeholder="Unit Price"
                      value={line.unit_price}
                      onChange={(e) =>
                        setLines((prev) =>
                          prev.map((l, i) => (i === idx ? { ...l, unit_price: e.target.value } : l))
                        )
                      }
                      className="font-mono text-right px-2"
                    />
                  </div>
                  <div className="md:col-span-2">
                    <Select
                      aria-label="Tax Code"
                      value={line.tax_code_id}
                      onChange={(e) => {
                        const tc = (taxCodes ?? []).find((t) => t.id === e.target.value);
                        setLines((prev) =>
                          prev.map((l, i) =>
                            i === idx
                              ? {
                                  ...l,
                                  tax_code_id: e.target.value,
                                  tax_rate: tc?.current_rate ?? l.tax_rate,
                                }
                              : l
                          )
                        );
                      }}
                      className="text-xs px-2"
                    >
                      <option value="">Manual ({line.tax_rate}%)</option>
                      {(taxCodes ?? []).map((t) => (
                        <option key={t.id} value={t.id}>
                          {t.code} ({t.current_rate ?? "0"}%)
                        </option>
                      ))}
                    </Select>
                  </div>
                  <div className="md:col-span-1 flex items-center gap-1">
                    <Input
                      placeholder="Tax %"
                      value={line.tax_rate}
                      onChange={(e) =>
                        setLines((prev) =>
                          prev.map((l, i) => (i === idx ? { ...l, tax_rate: e.target.value } : l))
                        )
                      }
                      className="font-mono text-right px-2"
                    />
                    {lines.length > 1 && (
                      <Button
                        size="sm"
                        variant="ghost"
                        className="text-rose-600 dark:text-rose-400 px-1.5"
                        onClick={() => setLines((prev) => prev.filter((_, i) => i !== idx))}
                        icon={<Trash2 className="w-3.5 h-3.5" />}
                        aria-label="Remove line"
                      />
                    )}
                  </div>
                </div>
              ))}
            </div>

            <div className="flex justify-end gap-2 pt-2">
              <Button variant="outline" onClick={() => setShowCreateInvoice(false)}>
                Cancel
              </Button>
              <Button
                loading={createInvoiceMutation.isPending}
                onClick={() => createInvoiceMutation.mutate()}
              >
                Save Draft Invoice
              </Button>
            </div>
          </CardBody>
        </Card>
      )}

      <div className="flex flex-wrap items-center justify-between gap-3">
        <Select
          aria-label="Filter invoice status"
          className="w-auto min-w-[170px]"
          value={statusFilter}
          onChange={(e) => setStatusFilter(e.target.value)}
        >
          <option value="">All Statuses</option>
          <option value="draft">Draft</option>
          <option value="approved">Approved</option>
          <option value="sent">Sent</option>
          <option value="partially_paid">Partially Paid</option>
          <option value="paid">Paid</option>
          <option value="cancelled">Cancelled</option>
        </Select>

        <div className="text-xs text-[var(--text-muted)] font-mono tabular-nums">
          {customers?.total ?? 0} active customers · {invoices?.total ?? 0} invoices
        </div>
      </div>

      <div className="grid grid-cols-1 2xl:grid-cols-3 gap-6 items-start">
        <TableContainer className="2xl:col-span-2 min-w-0">
          {isLoading ? (
            <TableSkeleton rows={5} columns={7} />
          ) : !invoices || invoices.items.length === 0 ? (
            <EmptyState
              icon={<Receipt className="w-5 h-5" />}
              title="No invoices yet"
              description='Click "Create Invoice" to issue a double-entry sales invoice.'
            />
          ) : (
            <Table>
              <Thead>
                <Tr>
                  <Th>Invoice #</Th>
                  <Th>Customer</Th>
                  <Th>Due</Th>
                  <Th align="right">Total</Th>
                  <Th align="right">Paid</Th>
                  <Th>Status</Th>
                  <Th align="right">Action</Th>
                </Tr>
              </Thead>
              <Tbody>
                {invoices.items.map((inv) => (
                  <Tr
                    key={inv.id}
                    className={`hover:bg-[var(--bg-hover)] transition-colors ${
                      selectedDetail?.id === inv.id ? "bg-brand-50/40 dark:bg-brand-500/10" : ""
                    }`}
                  >
                    <Td className="font-mono text-xs font-semibold text-[var(--text-primary)]">
                      {inv.invoice_number}
                    </Td>
                    <Td>{inv.customer_name}</Td>
                    <Td className="font-mono text-xs text-[var(--text-secondary)]">
                      {inv.due_date}
                    </Td>
                    <Td align="right" className="font-mono tabular-nums">
                      {inv.total_amount} {inv.currency_code}
                    </Td>
                    <Td align="right" className="font-mono tabular-nums text-[var(--text-secondary)]">
                      {inv.amount_paid}
                    </Td>
                    <Td>
                      <Badge variant={statusBadgeVariant(inv.status)} dot>
                        {inv.status}
                      </Badge>
                    </Td>
                    <Td align="right">
                      <Button
                        size="sm"
                        variant="ghost"
                        className="text-brand-600 dark:text-brand-400"
                        onClick={() => inspectInvoice(inv.id)}
                      >
                        Inspect
                      </Button>
                    </Td>
                  </Tr>
                ))}
              </Tbody>
            </Table>
          )}
        </TableContainer>

        <Card>
          <CardHeader title="Invoice & Payment Workflow" icon={<Receipt className="w-4 h-4" />} />
          <CardBody className="space-y-4">
            {selectedDetail ? (
              <div className="space-y-4">
                <div className="flex items-center justify-between gap-2">
                  <div>
                    <div className="font-mono font-semibold text-[var(--text-primary)]">
                      {selectedDetail.invoice_number}
                    </div>
                    <div className="text-xs text-[var(--text-muted)]">
                      {selectedDetail.customer_name}
                    </div>
                  </div>
                  <Badge variant={statusBadgeVariant(selectedDetail.status)} dot>
                    {selectedDetail.status}
                  </Badge>
                </div>

                <div className="grid grid-cols-3 gap-2 text-xs bg-[var(--bg-subtle)] border border-[var(--border-subtle)] p-3 rounded-xl">
                  <div>
                    <div className="text-[var(--text-muted)]">Subtotal</div>
                    <div className="font-mono font-medium tabular-nums mt-0.5">
                      {selectedDetail.subtotal}
                    </div>
                  </div>
                  <div>
                    <div className="text-[var(--text-muted)]">Tax</div>
                    <div className="font-mono font-medium tabular-nums mt-0.5">
                      {selectedDetail.tax_total}
                    </div>
                  </div>
                  <div>
                    <div className="text-[var(--text-muted)]">
                      Total ({selectedDetail.currency_code})
                    </div>
                    <div className="font-mono font-semibold tabular-nums mt-0.5">
                      {selectedDetail.total_amount}
                    </div>
                  </div>
                </div>

                <div className="space-y-2 border-t border-[var(--border-subtle)] pt-3">
                  {selectedDetail.lines.map((l) => (
                    <div key={l.id} className="text-xs flex justify-between gap-2">
                      <div>
                        <span className="font-medium text-[var(--text-primary)]">
                          {l.description}
                        </span>
                        <div className="text-[var(--text-muted)] font-mono">
                          {l.revenue_account_code} {l.revenue_account_name} · {l.quantity} ×{" "}
                          {l.unit_price}
                        </div>
                      </div>
                      <div className="font-mono font-medium text-[var(--text-primary)] shrink-0 tabular-nums">
                        {l.line_total}
                      </div>
                    </div>
                  ))}
                </div>

                {selectedDetail.payments.length > 0 && (
                  <div className="border-t border-[var(--border-subtle)] pt-3 space-y-1.5">
                    <div className="text-xs font-semibold text-[var(--text-secondary)]">
                      Customer Receipts
                    </div>
                    {selectedDetail.payments.map((p) => (
                      <div
                        key={p.id}
                        className="text-xs flex justify-between text-emerald-600 dark:text-emerald-400"
                      >
                        <span className="font-mono">
                          {p.payment_number} · {p.payment_date}
                        </span>
                        <span className="font-mono tabular-nums">
                          {p.amount} {p.currency_code}
                        </span>
                      </div>
                    ))}
                  </div>
                )}

                <div className="flex flex-wrap gap-2 border-t border-[var(--border-subtle)] pt-3">
                  <Button
                    size="sm"
                    variant="outline"
                    icon={<Download className="w-3.5 h-3.5" />}
                    onClick={() =>
                      api.downloadInvoicePdf(
                        activeOrgId,
                        selectedDetail.id,
                        selectedDetail.invoice_number
                      )
                    }
                  >
                    Download PDF
                  </Button>
                  {selectedDetail.status === "draft" && hasPermission("invoice:approve") && (
                    <Button
                      size="sm"
                      icon={<CheckCircle2 className="w-3.5 h-3.5" />}
                      onClick={() =>
                        lifecycleMutation.mutate({ id: selectedDetail.id, action: "approve" })
                      }
                    >
                      Approve &amp; Post Journal
                    </Button>
                  )}
                  {selectedDetail.status === "approved" && hasPermission("invoice:send") && (
                    <Button
                      size="sm"
                      variant="secondary"
                      icon={<Send className="w-3.5 h-3.5" />}
                      onClick={() =>
                        lifecycleMutation.mutate({ id: selectedDetail.id, action: "send" })
                      }
                    >
                      Mark Sent
                    </Button>
                  )}
                  {selectedDetail.status !== "cancelled" &&
                    Number(selectedDetail.amount_paid) === 0 &&
                    hasPermission("invoice:cancel") && (
                      <Button
                        size="sm"
                        variant="outline"
                        className="text-rose-600 dark:text-rose-400 border-rose-200 dark:border-rose-500/30"
                        icon={<XCircle className="w-3.5 h-3.5" />}
                        onClick={() =>
                          lifecycleMutation.mutate({ id: selectedDetail.id, action: "cancel" })
                        }
                      >
                        Cancel
                      </Button>
                    )}
                </div>

                {["approved", "sent", "partially_paid"].includes(selectedDetail.status) &&
                  hasPermission("invoice:pay") && (
                    <div className="border-t border-[var(--border-subtle)] pt-3 space-y-2.5">
                      <div className="text-xs font-semibold text-[var(--text-primary)] flex items-center gap-1.5">
                        <CreditCard className="w-3.5 h-3.5 text-brand-500" />
                        Record Customer Payment
                      </div>
                      <div className="grid grid-cols-2 gap-2">
                        <Input
                          type="date"
                          value={payDate}
                          onChange={(e) => setPayDate(e.target.value)}
                          className="text-xs py-1.5"
                        />
                        <Input
                          placeholder="Amount"
                          value={payAmount}
                          onChange={(e) => setPayAmount(e.target.value)}
                          className="text-xs py-1.5 font-mono"
                        />
                        <Select
                          value={payAccountId}
                          onChange={(e) => setPayAccountId(e.target.value)}
                          className="text-xs py-1.5"
                        >
                          <option value="">Default Cash (1010)</option>
                          {cashAccounts.map((a) => (
                            <option key={a.id} value={a.id}>
                              {a.code} — {a.name}
                            </option>
                          ))}
                        </Select>
                        <Select
                          value={payMethod}
                          onChange={(e) => setPayMethod(e.target.value)}
                          className="text-xs py-1.5"
                        >
                          <option value="bank_transfer">Bank Transfer</option>
                          <option value="card">Card</option>
                          <option value="cash">Cash</option>
                          <option value="check">Check</option>
                        </Select>
                      </div>
                      <Input
                        placeholder="Payment reference (optional)"
                        value={payRef}
                        onChange={(e) => setPayRef(e.target.value)}
                        className="text-xs py-1.5"
                      />
                      <Button
                        size="sm"
                        className="w-full"
                        loading={paymentMutation.isPending}
                        onClick={() => paymentMutation.mutate()}
                      >
                        Post Payment Receipt
                      </Button>
                    </div>
                  )}
              </div>
            ) : (
              <p className="text-xs text-[var(--text-muted)] leading-relaxed">
                Select an invoice from the table to inspect line items, approve (posts AR/Revenue
                journal), send, record payments, or cancel.
              </p>
            )}
          </CardBody>
        </Card>
      </div>
    </div>
  );
}
