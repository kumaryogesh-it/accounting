import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { CheckCircle2, CreditCard, Download, Plus, Receipt, Send, Trash2, UserPlus, XCircle } from "lucide-react";
import { api, ApiError } from "../services/api";
import { useOptionalActiveOrg } from "../hooks/useActiveOrg";
import { useAuth } from "../hooks/useAuth";
import type { InvoiceDetail } from "../types/api";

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

  const { data: invoices } = useQuery({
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
      <div className="p-8 bg-white rounded-xl border border-slate-200 text-sm text-slate-500">
        Select or create an active company to manage customers and sales invoices.
      </div>
    );
  }

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        {!embedded ? (
          <div>
            <h1 className="text-2xl font-bold text-slate-900">Sales & Invoices (AR)</h1>
            <p className="text-sm text-slate-500 mt-1">
              {activeOrg?.name} ({activeOrg?.functional_currency}) — Create customer invoices, post
              double-entry AR/Revenue journals, and record payments
            </p>
          </div>
        ) : (
          <div className="text-sm font-medium text-slate-600">Customer Invoices & Receipts</div>
        )}

        <div className="flex flex-wrap gap-2">
          {hasPermission("customer:manage") && (
            <button
              type="button"
              onClick={() => setShowNewCustomer((v) => !v)}
              className="inline-flex items-center gap-1.5 px-3 py-2 rounded-lg border border-slate-300 bg-white hover:bg-slate-50 text-sm font-medium text-slate-700"
            >
              <UserPlus className="w-4 h-4" />
              New Customer
            </button>
          )}
          {hasPermission("invoice:create") && (
            <button
              type="button"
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
              className="inline-flex items-center gap-2 px-4 py-2 rounded-lg bg-brand-600 hover:bg-brand-700 text-white text-sm font-medium"
            >
              <Plus className="w-4 h-4" />
              Create Invoice
            </button>
          )}
        </div>
      </div>

      {notice && (
        <div className="p-3 rounded-lg bg-emerald-50 border border-emerald-200 text-sm text-emerald-800">
          {notice}
        </div>
      )}
      {errorMsg && (
        <div className="p-3 rounded-lg bg-red-50 border border-red-200 text-sm text-red-700">
          {errorMsg}
        </div>
      )}

      {showNewCustomer && (
        <div className="bg-white rounded-xl border border-slate-200 p-6 space-y-4">
          <h2 className="text-base font-semibold text-slate-900">Add Customer</h2>
          <div className="grid grid-cols-1 md:grid-cols-4 gap-3">
            <input
              placeholder="Code (e.g. CUST-01)"
              value={custCode}
              onChange={(e) => setCustCode(e.target.value)}
              className="px-3 py-2 border border-slate-300 rounded-lg text-sm uppercase"
            />
            <input
              placeholder="Customer Name"
              value={custName}
              onChange={(e) => setCustName(e.target.value)}
              className="px-3 py-2 border border-slate-300 rounded-lg text-sm"
            />
            <input
              type="email"
              placeholder="Billing Email"
              value={custEmail}
              onChange={(e) => setCustEmail(e.target.value)}
              className="px-3 py-2 border border-slate-300 rounded-lg text-sm"
            />
            <input
              type="number"
              placeholder="Terms (days)"
              value={custTerms}
              onChange={(e) => setCustTerms(e.target.value)}
              className="px-3 py-2 border border-slate-300 rounded-lg text-sm"
            />
          </div>
          <div className="flex justify-end gap-2">
            <button
              type="button"
              onClick={() => setShowNewCustomer(false)}
              className="px-3 py-1.5 rounded-lg border border-slate-300 text-sm text-slate-700"
            >
              Cancel
            </button>
            <button
              type="button"
              onClick={() => customerMutation.mutate()}
              disabled={customerMutation.isPending}
              className="px-4 py-1.5 rounded-lg bg-brand-600 text-white text-sm font-medium"
            >
              Save Customer
            </button>
          </div>
        </div>
      )}

      {showCreateInvoice && (
        <div className="bg-white rounded-xl border border-slate-200 p-6 space-y-4">
          <h2 className="text-lg font-semibold text-slate-900">Create Sales Invoice (Draft)</h2>
          <div className="grid grid-cols-1 md:grid-cols-5 gap-4">
            <div className="md:col-span-2">
              <label className="block text-xs font-medium text-slate-700 mb-1">Customer</label>
              <select
                aria-label="Customer"
                value={customerId}
                onChange={(e) => setCustomerId(e.target.value)}
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm bg-white"
              >
                <option value="">Select customer...</option>
                {customers?.items.map((c) => (
                  <option key={c.id} value={c.id}>
                    {c.code} — {c.name}
                  </option>
                ))}
              </select>
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700 mb-1">Issue Date</label>
              <input
                type="date"
                value={issueDate}
                onChange={(e) => setIssueDate(e.target.value)}
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700 mb-1">Due Date</label>
              <input
                type="date"
                value={dueDate}
                onChange={(e) => setDueDate(e.target.value)}
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700 mb-1">Currency</label>
              <select
                aria-label="Invoice Currency"
                value={currencyCode || activeOrg?.functional_currency || "USD"}
                onChange={(e) => setCurrencyCode(e.target.value)}
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm bg-white"
              >
                {currencies?.map((c) => (
                  <option key={c.code} value={c.code}>
                    {c.code} ({c.symbol})
                  </option>
                ))}
              </select>
            </div>
          </div>

          <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
            <input
              placeholder="Exchange Rate (auto if blank)"
              value={exchangeRate}
              onChange={(e) => setExchangeRate(e.target.value)}
              className="px-3 py-2 border border-slate-300 rounded-lg text-sm font-mono"
            />
            <input
              placeholder="PO / Reference Number (optional)"
              value={referenceNumber}
              onChange={(e) => setReferenceNumber(e.target.value)}
              className="px-3 py-2 border border-slate-300 rounded-lg text-sm"
            />
            <input
              placeholder="Invoice notes"
              value={notes}
              onChange={(e) => setNotes(e.target.value)}
              className="px-3 py-2 border border-slate-300 rounded-lg text-sm"
            />
          </div>

          <div className="space-y-2">
            <div className="flex items-center justify-between">
              <span className="text-xs font-semibold text-slate-700">Invoice Line Items</span>
              <button
                type="button"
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
                className="text-xs text-brand-600 hover:underline font-medium"
              >
                + Add Line Item
              </button>
            </div>

            {lines.map((line, idx) => (
              <div key={idx} className="grid grid-cols-1 md:grid-cols-12 gap-2 items-center">
                <select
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
                              unit_price: item && Number(item.sale_price) > 0 ? item.sale_price : l.unit_price,
                            }
                          : l
                      )
                    );
                  }}
                  className="md:col-span-2 px-2 py-2 border border-slate-300 rounded-lg text-xs bg-white"
                >
                  <option value="">Service / Freeform</option>
                  {(inventoryItems ?? []).map((item) => (
                    <option key={item.id} value={item.id}>
                      {item.sku} ({item.quantity_on_hand} on hand)
                    </option>
                  ))}
                </select>
                <input
                  placeholder="Item or service description"
                  value={line.description}
                  onChange={(e) =>
                    setLines((prev) =>
                      prev.map((l, i) => (i === idx ? { ...l, description: e.target.value } : l))
                    )
                  }
                  className="md:col-span-3 px-2.5 py-2 border border-slate-300 rounded-lg text-sm"
                />
                <select
                  value={line.revenue_account_id}
                  onChange={(e) =>
                    setLines((prev) =>
                      prev.map((l, i) =>
                        i === idx ? { ...l, revenue_account_id: e.target.value } : l
                      )
                    )
                  }
                  className="md:col-span-2 px-2 py-2 border border-slate-300 rounded-lg text-xs bg-white"
                >
                  <option value="">Revenue account...</option>
                  {revenueAccounts.map((a) => (
                    <option key={a.id} value={a.id}>
                      {a.code} — {a.name}
                    </option>
                  ))}
                </select>
                <input
                  placeholder="Qty"
                  value={line.quantity}
                  onChange={(e) =>
                    setLines((prev) =>
                      prev.map((l, i) => (i === idx ? { ...l, quantity: e.target.value } : l))
                    )
                  }
                  className="md:col-span-1 px-2 py-2 border border-slate-300 rounded-lg text-sm font-mono text-right"
                />
                <input
                  placeholder="Unit Price"
                  value={line.unit_price}
                  onChange={(e) =>
                    setLines((prev) =>
                      prev.map((l, i) => (i === idx ? { ...l, unit_price: e.target.value } : l))
                    )
                  }
                  className="md:col-span-1 px-2 py-2 border border-slate-300 rounded-lg text-sm font-mono text-right"
                />
                <select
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
                  className="md:col-span-2 px-2 py-2 border border-slate-300 rounded-lg text-xs bg-white"
                >
                  <option value="">Manual ({line.tax_rate}%)</option>
                  {(taxCodes ?? []).map((t) => (
                    <option key={t.id} value={t.id}>
                      {t.code} ({t.current_rate ?? "0"}%)
                    </option>
                  ))}
                </select>
                <input
                  placeholder="Tax %"
                  value={line.tax_rate}
                  onChange={(e) =>
                    setLines((prev) =>
                      prev.map((l, i) => (i === idx ? { ...l, tax_rate: e.target.value } : l))
                    )
                  }
                  className="md:col-span-1 px-2 py-2 border border-slate-300 rounded-lg text-sm font-mono text-right"
                />
                {lines.length > 1 && (
                  <button
                    type="button"
                    onClick={() => setLines((prev) => prev.filter((_, i) => i !== idx))}
                    className="md:col-span-1 p-2 text-red-600 hover:bg-red-50 rounded-lg"
                  >
                    <Trash2 className="w-4 h-4" />
                  </button>
                )}
              </div>
            ))}
          </div>

          <div className="flex justify-end gap-3 pt-2">
            <button
              type="button"
              onClick={() => setShowCreateInvoice(false)}
              className="px-4 py-2 rounded-lg border border-slate-300 text-sm text-slate-700"
            >
              Cancel
            </button>
            <button
              type="button"
              disabled={createInvoiceMutation.isPending}
              onClick={() => createInvoiceMutation.mutate()}
              className="px-4 py-2 rounded-lg bg-brand-600 hover:bg-brand-700 text-white text-sm font-medium"
            >
              Save Draft Invoice
            </button>
          </div>
        </div>
      )}

      <div className="flex flex-wrap items-center justify-between gap-3">
        <select
          value={statusFilter}
          onChange={(e) => setStatusFilter(e.target.value)}
          className="px-3 py-2 bg-white border border-slate-300 rounded-lg text-sm"
        >
          <option value="">All Statuses</option>
          <option value="draft">Draft</option>
          <option value="approved">Approved</option>
          <option value="sent">Sent</option>
          <option value="partially_paid">Partially Paid</option>
          <option value="paid">Paid</option>
          <option value="cancelled">Cancelled</option>
        </select>

        <div className="text-xs text-slate-500">
          {customers?.total ?? 0} active customers · {invoices?.total ?? 0} invoices
        </div>
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
        <div className="lg:col-span-2 bg-white rounded-xl border border-slate-200 overflow-hidden">
          <table className="w-full text-sm text-left">
            <thead className="bg-slate-50 border-b border-slate-200 text-slate-600">
              <tr>
                <th className="px-4 py-3 font-medium">Invoice #</th>
                <th className="px-4 py-3 font-medium">Customer</th>
                <th className="px-4 py-3 font-medium">Due</th>
                <th className="px-4 py-3 font-medium text-right">Total</th>
                <th className="px-4 py-3 font-medium text-right">Paid</th>
                <th className="px-4 py-3 font-medium">Status</th>
                <th className="px-4 py-3 font-medium text-right">Action</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100">
              {invoices?.items.map((inv) => (
                <tr key={inv.id} className="hover:bg-slate-50">
                  <td className="px-4 py-3 font-mono text-xs font-semibold text-slate-900">
                    {inv.invoice_number}
                  </td>
                  <td className="px-4 py-3">{inv.customer_name}</td>
                  <td className="px-4 py-3 text-xs text-slate-600">{inv.due_date}</td>
                  <td className="px-4 py-3 font-mono text-right">
                    {inv.total_amount} {inv.currency_code}
                  </td>
                  <td className="px-4 py-3 font-mono text-right text-slate-600">
                    {inv.amount_paid}
                  </td>
                  <td className="px-4 py-3">
                    <span
                      className={`px-2 py-0.5 rounded-full text-xs font-medium ${
                        inv.status === "paid"
                          ? "bg-emerald-50 text-emerald-700"
                          : inv.status === "partially_paid"
                          ? "bg-amber-50 text-amber-700"
                          : inv.status === "approved" || inv.status === "sent"
                          ? "bg-blue-50 text-blue-700"
                          : inv.status === "cancelled"
                          ? "bg-slate-100 text-slate-500"
                          : "bg-slate-100 text-slate-700"
                      }`}
                    >
                      {inv.status}
                    </span>
                  </td>
                  <td className="px-4 py-3 text-right">
                    <button
                      type="button"
                      onClick={() => inspectInvoice(inv.id)}
                      className="text-brand-600 hover:underline font-medium text-xs"
                    >
                      Inspect
                    </button>
                  </td>
                </tr>
              ))}
              {(!invoices || invoices.items.length === 0) && (
                <tr>
                  <td colSpan={7} className="px-4 py-10 text-center text-sm text-slate-500">
                    No invoices yet. Click "Create Invoice" to issue a double-entry sales invoice.
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>

        <div className="bg-white rounded-xl border border-slate-200 p-5 space-y-4">
          <div className="flex items-center gap-2">
            <Receipt className="w-4 h-4 text-brand-600" />
            <h2 className="font-semibold text-slate-900">Invoice & Payment Workflow</h2>
          </div>

          {selectedDetail ? (
            <div className="space-y-4">
              <div className="flex items-center justify-between">
                <div>
                  <div className="font-mono font-semibold text-slate-900">
                    {selectedDetail.invoice_number}
                  </div>
                  <div className="text-xs text-slate-500">{selectedDetail.customer_name}</div>
                </div>
                <span className="px-2 py-0.5 rounded bg-slate-100 text-xs font-medium">
                  {selectedDetail.status}
                </span>
              </div>

              <div className="grid grid-cols-3 gap-2 text-xs bg-slate-50 p-3 rounded-lg">
                <div>
                  <div className="text-slate-500">Subtotal</div>
                  <div className="font-mono font-medium">{selectedDetail.subtotal}</div>
                </div>
                <div>
                  <div className="text-slate-500">Tax</div>
                  <div className="font-mono font-medium">{selectedDetail.tax_total}</div>
                </div>
                <div>
                  <div className="text-slate-500">Total ({selectedDetail.currency_code})</div>
                  <div className="font-mono font-semibold">{selectedDetail.total_amount}</div>
                </div>
              </div>

              <div className="space-y-1.5 border-t border-slate-200 pt-3">
                {selectedDetail.lines.map((l) => (
                  <div key={l.id} className="text-xs flex justify-between gap-2">
                    <div>
                      <span className="font-medium text-slate-800">{l.description}</span>
                      <div className="text-slate-400">
                        {l.revenue_account_code} {l.revenue_account_name} · {l.quantity} ×{" "}
                        {l.unit_price}
                      </div>
                    </div>
                    <div className="font-mono text-slate-900 shrink-0">{l.line_total}</div>
                  </div>
                ))}
              </div>

              {selectedDetail.payments.length > 0 && (
                <div className="border-t border-slate-200 pt-3 space-y-1">
                  <div className="text-xs font-semibold text-slate-700">Customer Receipts</div>
                  {selectedDetail.payments.map((p) => (
                    <div key={p.id} className="text-xs flex justify-between text-emerald-700">
                      <span>
                        {p.payment_number} · {p.payment_date}
                      </span>
                      <span className="font-mono">
                        {p.amount} {p.currency_code}
                      </span>
                    </div>
                  ))}
                </div>
              )}

              <div className="flex flex-wrap gap-2 border-t border-slate-200 pt-3">
                <button
                  type="button"
                  onClick={() =>
                    api.downloadInvoicePdf(
                      activeOrgId,
                      selectedDetail.id,
                      selectedDetail.invoice_number
                    )
                  }
                  className="inline-flex items-center gap-1 px-3 py-1.5 rounded-lg border border-slate-300 bg-white hover:bg-slate-50 text-slate-700 text-xs font-medium"
                >
                  <Download className="w-3.5 h-3.5" />
                  Download PDF
                </button>
                {selectedDetail.status === "draft" && hasPermission("invoice:approve") && (
                  <button
                    type="button"
                    onClick={() =>
                      lifecycleMutation.mutate({ id: selectedDetail.id, action: "approve" })
                    }
                    className="inline-flex items-center gap-1 px-3 py-1.5 rounded-lg bg-emerald-600 text-white text-xs font-medium"
                  >
                    <CheckCircle2 className="w-3.5 h-3.5" />
                    Approve & Post Journal
                  </button>
                )}
                {selectedDetail.status === "approved" && hasPermission("invoice:send") && (
                  <button
                    type="button"
                    onClick={() =>
                      lifecycleMutation.mutate({ id: selectedDetail.id, action: "send" })
                    }
                    className="inline-flex items-center gap-1 px-3 py-1.5 rounded-lg bg-blue-600 text-white text-xs font-medium"
                  >
                    <Send className="w-3.5 h-3.5" />
                    Mark Sent
                  </button>
                )}
                {selectedDetail.status !== "cancelled" &&
                  Number(selectedDetail.amount_paid) === 0 &&
                  hasPermission("invoice:cancel") && (
                    <button
                      type="button"
                      onClick={() =>
                        lifecycleMutation.mutate({ id: selectedDetail.id, action: "cancel" })
                      }
                      className="inline-flex items-center gap-1 px-3 py-1.5 rounded-lg border border-red-200 text-red-700 text-xs font-medium"
                    >
                      <XCircle className="w-3.5 h-3.5" />
                      Cancel
                    </button>
                  )}
              </div>

              {["approved", "sent", "partially_paid"].includes(selectedDetail.status) &&
                hasPermission("invoice:pay") && (
                  <div className="border-t border-slate-200 pt-3 space-y-2">
                    <div className="text-xs font-semibold text-slate-800 flex items-center gap-1.5">
                      <CreditCard className="w-3.5 h-3.5 text-brand-600" />
                      Record Customer Payment
                    </div>
                    <div className="grid grid-cols-2 gap-2">
                      <input
                        type="date"
                        value={payDate}
                        onChange={(e) => setPayDate(e.target.value)}
                        className="px-2.5 py-1.5 border border-slate-300 rounded text-xs"
                      />
                      <input
                        placeholder="Amount"
                        value={payAmount}
                        onChange={(e) => setPayAmount(e.target.value)}
                        className="px-2.5 py-1.5 border border-slate-300 rounded text-xs font-mono"
                      />
                      <select
                        value={payAccountId}
                        onChange={(e) => setPayAccountId(e.target.value)}
                        className="px-2.5 py-1.5 border border-slate-300 rounded text-xs bg-white"
                      >
                        <option value="">Default Cash (1010)</option>
                        {cashAccounts.map((a) => (
                          <option key={a.id} value={a.id}>
                            {a.code} — {a.name}
                          </option>
                        ))}
                      </select>
                      <select
                        value={payMethod}
                        onChange={(e) => setPayMethod(e.target.value)}
                        className="px-2.5 py-1.5 border border-slate-300 rounded text-xs bg-white"
                      >
                        <option value="bank_transfer">Bank Transfer</option>
                        <option value="card">Card</option>
                        <option value="cash">Cash</option>
                        <option value="check">Check</option>
                      </select>
                    </div>
                    <input
                      placeholder="Payment reference (optional)"
                      value={payRef}
                      onChange={(e) => setPayRef(e.target.value)}
                      className="w-full px-2.5 py-1.5 border border-slate-300 rounded text-xs"
                    />
                    <button
                      type="button"
                      disabled={paymentMutation.isPending}
                      onClick={() => paymentMutation.mutate()}
                      className="w-full py-2 rounded-lg bg-brand-600 hover:bg-brand-700 text-white text-xs font-medium"
                    >
                      Post Payment Receipt
                    </button>
                  </div>
                )}
            </div>
          ) : (
            <p className="text-xs text-slate-500">
              Select an invoice from the table to inspect line items, approve (posts AR/Revenue
              journal), send, record payments, or cancel.
            </p>
          )}
        </div>
      </div>
    </div>
  );
}
