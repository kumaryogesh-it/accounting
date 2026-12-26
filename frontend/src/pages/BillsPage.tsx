import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { CheckCircle2, CreditCard, Plus, Trash2, Truck, UserPlus, XCircle } from "lucide-react";
import { api, ApiError } from "../services/api";
import { useOptionalActiveOrg } from "../hooks/useActiveOrg";
import { useAuth } from "../hooks/useAuth";
import type { BillDetail } from "../types/api";

interface DraftBillLine {
  description: string;
  quantity: string;
  unit_price: string;
  tax_rate: string;
  tax_code_id: string;
  inventory_item_id: string;
  expense_account_id: string;
}

export function BillsPage({ embedded = false }: { embedded?: boolean }) {
  const activeOrgCtx = useOptionalActiveOrg();
  const activeOrg = activeOrgCtx?.activeOrg ?? null;
  const activeOrgId = activeOrgCtx?.activeOrgId ?? null;
  const { hasPermission } = useAuth();
  const queryClient = useQueryClient();

  const [statusFilter, setStatusFilter] = useState("");
  const [showNewSupplier, setShowNewSupplier] = useState(false);
  const [showCreateBill, setShowCreateBill] = useState(false);
  const [selectedDetail, setSelectedDetail] = useState<BillDetail | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  // Supplier form
  const [supCode, setSupCode] = useState("");
  const [supName, setSupName] = useState("");
  const [supEmail, setSupEmail] = useState("");
  const [supTerms, setSupTerms] = useState("30");

  // Bill form
  const [supplierId, setSupplierId] = useState("");
  const [supplierInvNo, setSupplierInvNo] = useState("");
  const [issueDate, setIssueDate] = useState("2026-12-26");
  const [dueDate, setDueDate] = useState("2027-01-25");
  const [currencyCode, setCurrencyCode] = useState("");
  const [exchangeRate, setExchangeRate] = useState("");
  const [notes, setNotes] = useState("");
  const [lines, setLines] = useState<DraftBillLine[]>([
    {
      description: "",
      quantity: "1",
      unit_price: "0.00",
      tax_rate: "0",
      tax_code_id: "",
      inventory_item_id: "",
      expense_account_id: "",
    },
  ]);

  // Payment form
  const [payDate, setPayDate] = useState("2026-12-26");
  const [payAmount, setPayAmount] = useState("");
  const [payAccountId, setPayAccountId] = useState("");
  const [payMethod, setPayMethod] = useState("bank_transfer");
  const [payRef, setPayRef] = useState("");

  const { data: suppliers } = useQuery({
    queryKey: ["suppliers", activeOrgId],
    queryFn: () => api.listSuppliers(activeOrgId!, { is_active: true }),
    enabled: Boolean(activeOrgId) && hasPermission("supplier:read"),
  });

  const { data: bills } = useQuery({
    queryKey: ["bills", activeOrgId, { statusFilter }],
    queryFn: () => api.listBills(activeOrgId!, { status: statusFilter || undefined }),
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

  const expenseAccounts = (accounts?.items ?? []).filter((a) =>
    ["expenses", "cost_of_goods_sold", "other_expenses", "assets"].includes(a.account_type)
  );
  const cashAccounts = (accounts?.items ?? []).filter((a) => a.account_type === "assets");

  const invalidateAll = () => {
    queryClient.invalidateQueries({ queryKey: ["suppliers", activeOrgId] });
    queryClient.invalidateQueries({ queryKey: ["bills", activeOrgId] });
    queryClient.invalidateQueries({ queryKey: ["ap-aging", activeOrgId] });
    queryClient.invalidateQueries({ queryKey: ["supplier-statement", activeOrgId] });
    queryClient.invalidateQueries({ queryKey: ["journals", activeOrgId] });
    queryClient.invalidateQueries({ queryKey: ["ledger", activeOrgId] });
    queryClient.invalidateQueries({ queryKey: ["trial-balance", activeOrgId] });
    queryClient.invalidateQueries({ queryKey: ["accounting-summary", activeOrgId] });
  };

  const supplierMutation = useMutation({
    mutationFn: () =>
      api.createSupplier(activeOrgId!, {
        code: supCode,
        name: supName,
        email: supEmail || undefined,
        payment_terms_days: Number(supTerms) || 30,
      }),
    onSuccess: (created) => {
      setErrorMsg(null);
      setNotice(`Supplier ${created.name} created.`);
      setSupCode("");
      setSupName("");
      setSupEmail("");
      setSupplierId(created.id);
      setShowNewSupplier(false);
      invalidateAll();
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Failed to create supplier"),
  });

  const createBillMutation = useMutation({
    mutationFn: () =>
      api.createBill(activeOrgId!, {
        supplier_id: supplierId,
        supplier_invoice_number: supplierInvNo || undefined,
        issue_date: issueDate,
        due_date: dueDate || undefined,
        currency_code: currencyCode || activeOrg?.functional_currency,
        exchange_rate: exchangeRate.trim() || undefined,
        notes: notes || undefined,
        lines: lines.map((l) => ({
          description: l.description,
          quantity: l.quantity,
          unit_price: l.unit_price,
          tax_rate: l.tax_rate,
          tax_code_id: l.tax_code_id || undefined,
          inventory_item_id: l.inventory_item_id || undefined,
          expense_account_id: l.expense_account_id,
        })),
      }),
    onSuccess: (created) => {
      setErrorMsg(null);
      setNotice(`Draft bill ${created.bill_number} entered.`);
      setShowCreateBill(false);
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
          expense_account_id: "",
        },
      ]);
      invalidateAll();
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Failed to create bill"),
  });

  const lifecycleMutation = useMutation({
    mutationFn: async ({ id, action }: { id: string; action: "approve" | "cancel" }) => {
      if (action === "approve") return api.approveBill(activeOrgId!, id);
      return api.cancelBill(activeOrgId!, id, "Cancelled from Purchases & Bills workspace");
    },
    onSuccess: (updated) => {
      setErrorMsg(null);
      setNotice(`Bill ${updated.bill_number} updated to '${updated.status}'.`);
      setSelectedDetail(updated);
      setPayAmount((Number(updated.total_amount) - Number(updated.amount_paid)).toFixed(2));
      invalidateAll();
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Bill action failed"),
  });

  const payMutation = useMutation({
    mutationFn: () =>
      api.payBill(activeOrgId!, selectedDetail!.id, {
        payment_date: payDate,
        amount: payAmount,
        cash_account_id: payAccountId || undefined,
        payment_method: payMethod,
        reference: payRef || undefined,
      }),
    onSuccess: (updated) => {
      setErrorMsg(null);
      setNotice(`Payment processed on ${updated.bill_number} (${updated.status}).`);
      setSelectedDetail(updated);
      const remaining = Math.max(0, Number(updated.total_amount) - Number(updated.amount_paid));
      setPayAmount(remaining > 0 ? remaining.toFixed(2) : "");
      setPayRef("");
      invalidateAll();
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Payment failed"),
  });

  const inspectBill = async (billId: string) => {
    if (!activeOrgId) return;
    setErrorMsg(null);
    const detail = await api.getBill(activeOrgId, billId);
    setSelectedDetail(detail);
    const remaining = Math.max(0, Number(detail.total_amount) - Number(detail.amount_paid));
    setPayAmount(remaining > 0 ? remaining.toFixed(2) : "");
  };

  if (!activeOrgId) {
    return (
      <div className="p-8 bg-white rounded-xl border border-slate-200 text-sm text-slate-500">
        Select or create an active company to manage suppliers and process bills.
      </div>
    );
  }

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        {!embedded ? (
          <div>
            <h1 className="text-2xl font-bold text-slate-900">Purchases & Bills (AP)</h1>
            <p className="text-sm text-slate-500 mt-1">
              {activeOrg?.name} ({activeOrg?.functional_currency}) — Enter supplier bills, approve
              and post Expense/Tax/AP journals, and process vendor payments
            </p>
          </div>
        ) : (
          <div className="text-sm font-medium text-slate-600">Supplier Bills & Payments</div>
        )}

        <div className="flex flex-wrap gap-2">
          {hasPermission("supplier:manage") && (
            <button
              type="button"
              onClick={() => setShowNewSupplier((v) => !v)}
              className="inline-flex items-center gap-1.5 px-3 py-2 rounded-lg border border-slate-300 bg-white hover:bg-slate-50 text-sm font-medium text-slate-700"
            >
              <UserPlus className="w-4 h-4" />
              New Supplier
            </button>
          )}
          {hasPermission("bill:create") && (
            <button
              type="button"
              onClick={() => {
                setCurrencyCode(activeOrg?.functional_currency ?? "USD");
                if (!supplierId && suppliers?.items[0]) {
                  setSupplierId(suppliers.items[0].id);
                }
                if (!lines[0]?.expense_account_id && expenseAccounts[0]) {
                  setLines((prev) =>
                    prev.map((l, idx) =>
                      idx === 0 ? { ...l, expense_account_id: expenseAccounts[0].id } : l
                    )
                  );
                }
                setShowCreateBill((v) => !v);
              }}
              className="inline-flex items-center gap-2 px-4 py-2 rounded-lg bg-brand-600 hover:bg-brand-700 text-white text-sm font-medium"
            >
              <Plus className="w-4 h-4" />
              Enter Bill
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

      {showNewSupplier && (
        <div className="bg-white rounded-xl border border-slate-200 p-6 space-y-4">
          <h2 className="text-base font-semibold text-slate-900">Add Supplier</h2>
          <div className="grid grid-cols-1 md:grid-cols-4 gap-3">
            <input
              placeholder="Code (e.g. SUP-01)"
              value={supCode}
              onChange={(e) => setSupCode(e.target.value)}
              className="px-3 py-2 border border-slate-300 rounded-lg text-sm uppercase"
            />
            <input
              placeholder="Supplier Name"
              value={supName}
              onChange={(e) => setSupName(e.target.value)}
              className="px-3 py-2 border border-slate-300 rounded-lg text-sm"
            />
            <input
              type="email"
              placeholder="Accounts Email"
              value={supEmail}
              onChange={(e) => setSupEmail(e.target.value)}
              className="px-3 py-2 border border-slate-300 rounded-lg text-sm"
            />
            <input
              type="number"
              placeholder="Terms (days)"
              value={supTerms}
              onChange={(e) => setSupTerms(e.target.value)}
              className="px-3 py-2 border border-slate-300 rounded-lg text-sm"
            />
          </div>
          <div className="flex justify-end gap-2">
            <button
              type="button"
              onClick={() => setShowNewSupplier(false)}
              className="px-3 py-1.5 rounded-lg border border-slate-300 text-sm text-slate-700"
            >
              Cancel
            </button>
            <button
              type="button"
              onClick={() => supplierMutation.mutate()}
              disabled={supplierMutation.isPending}
              className="px-4 py-1.5 rounded-lg bg-brand-600 text-white text-sm font-medium"
            >
              Save Supplier
            </button>
          </div>
        </div>
      )}

      {showCreateBill && (
        <div className="bg-white rounded-xl border border-slate-200 p-6 space-y-4">
          <h2 className="text-lg font-semibold text-slate-900">Enter Supplier Bill (Draft)</h2>
          <div className="grid grid-cols-1 md:grid-cols-5 gap-4">
            <div className="md:col-span-2">
              <label className="block text-xs font-medium text-slate-700 mb-1">Supplier</label>
              <select
                aria-label="Supplier"
                value={supplierId}
                onChange={(e) => setSupplierId(e.target.value)}
                className="w-full px-3 py-2 border border-slate-300 rounded-lg text-sm bg-white"
              >
                <option value="">Select supplier...</option>
                {suppliers?.items.map((s) => (
                  <option key={s.id} value={s.id}>
                    {s.code} — {s.name}
                  </option>
                ))}
              </select>
            </div>
            <div>
              <label className="block text-xs font-medium text-slate-700 mb-1">Bill Date</label>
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
                aria-label="Bill Currency"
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
              placeholder="Vendor Invoice # (optional)"
              value={supplierInvNo}
              onChange={(e) => setSupplierInvNo(e.target.value)}
              className="px-3 py-2 border border-slate-300 rounded-lg text-sm"
            />
            <input
              placeholder="Bill notes"
              value={notes}
              onChange={(e) => setNotes(e.target.value)}
              className="px-3 py-2 border border-slate-300 rounded-lg text-sm"
            />
          </div>

          <div className="space-y-2">
            <div className="flex items-center justify-between">
              <span className="text-xs font-semibold text-slate-700">Bill Expense Lines</span>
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
                      expense_account_id: expenseAccounts[0]?.id ?? "",
                    },
                  ])
                }
                className="text-xs text-brand-600 hover:underline font-medium"
              >
                + Add Expense Line
              </button>
            </div>

            {lines.map((line, idx) => (
              <div key={idx} className="grid grid-cols-1 md:grid-cols-12 gap-2 items-center">
                <select
                  aria-label="Inventory SKU"
                  value={line.inventory_item_id}
                  onChange={(e) => {
                    const item = (inventoryItems ?? []).find((x) => x.id === e.target.value);
                    const invAcct = expenseAccounts.find((a) => a.code === "1200");
                    setLines((prev) =>
                      prev.map((l, i) =>
                        i === idx
                          ? {
                              ...l,
                              inventory_item_id: e.target.value,
                              description: item ? `${item.sku} — ${item.name}` : l.description,
                              unit_price: item && Number(item.unit_cost) > 0 ? item.unit_cost : l.unit_price,
                              expense_account_id: item?.inventory_account_id || invAcct?.id || l.expense_account_id,
                            }
                          : l
                      )
                    );
                  }}
                  className="md:col-span-2 px-2 py-2 border border-slate-300 rounded-lg text-xs bg-white"
                >
                  <option value="">Expense / Non-stock</option>
                  {(inventoryItems ?? []).map((item) => (
                    <option key={item.id} value={item.id}>
                      {item.sku} — {item.name}
                    </option>
                  ))}
                </select>
                <input
                  placeholder="Expense / asset description"
                  value={line.description}
                  onChange={(e) =>
                    setLines((prev) =>
                      prev.map((l, i) => (i === idx ? { ...l, description: e.target.value } : l))
                    )
                  }
                  className="md:col-span-3 px-2.5 py-2 border border-slate-300 rounded-lg text-sm"
                />
                <select
                  value={line.expense_account_id}
                  onChange={(e) =>
                    setLines((prev) =>
                      prev.map((l, i) =>
                        i === idx ? { ...l, expense_account_id: e.target.value } : l
                      )
                    )
                  }
                  className="md:col-span-2 px-2 py-2 border border-slate-300 rounded-lg text-xs bg-white"
                >
                  <option value="">Expense / Asset account...</option>
                  {expenseAccounts.map((a) => (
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
                  placeholder="Unit Cost"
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
              onClick={() => setShowCreateBill(false)}
              className="px-4 py-2 rounded-lg border border-slate-300 text-sm text-slate-700"
            >
              Cancel
            </button>
            <button
              type="button"
              disabled={createBillMutation.isPending}
              onClick={() => createBillMutation.mutate()}
              className="px-4 py-2 rounded-lg bg-brand-600 hover:bg-brand-700 text-white text-sm font-medium"
            >
              Save Draft Bill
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
          <option value="partially_paid">Partially Paid</option>
          <option value="paid">Paid</option>
          <option value="cancelled">Cancelled</option>
        </select>

        <div className="text-xs text-slate-500">
          {suppliers?.total ?? 0} active suppliers · {bills?.total ?? 0} bills
        </div>
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
        <div className="lg:col-span-2 bg-white rounded-xl border border-slate-200 overflow-hidden">
          <table className="w-full text-sm text-left">
            <thead className="bg-slate-50 border-b border-slate-200 text-slate-600">
              <tr>
                <th className="px-4 py-3 font-medium">Bill #</th>
                <th className="px-4 py-3 font-medium">Supplier</th>
                <th className="px-4 py-3 font-medium">Due</th>
                <th className="px-4 py-3 font-medium text-right">Total</th>
                <th className="px-4 py-3 font-medium text-right">Paid</th>
                <th className="px-4 py-3 font-medium">Status</th>
                <th className="px-4 py-3 font-medium text-right">Action</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100">
              {bills?.items.map((bill) => (
                <tr key={bill.id} className="hover:bg-slate-50">
                  <td className="px-4 py-3 font-mono text-xs font-semibold text-slate-900">
                    {bill.bill_number}
                  </td>
                  <td className="px-4 py-3">{bill.supplier_name}</td>
                  <td className="px-4 py-3 text-xs text-slate-600">{bill.due_date}</td>
                  <td className="px-4 py-3 font-mono text-right">
                    {bill.total_amount} {bill.currency_code}
                  </td>
                  <td className="px-4 py-3 font-mono text-right text-slate-600">
                    {bill.amount_paid}
                  </td>
                  <td className="px-4 py-3">
                    <span
                      className={`px-2 py-0.5 rounded-full text-xs font-medium ${
                        bill.status === "paid"
                          ? "bg-emerald-50 text-emerald-700"
                          : bill.status === "partially_paid"
                          ? "bg-amber-50 text-amber-700"
                          : bill.status === "approved"
                          ? "bg-blue-50 text-blue-700"
                          : bill.status === "cancelled"
                          ? "bg-slate-100 text-slate-500"
                          : "bg-slate-100 text-slate-700"
                      }`}
                    >
                      {bill.status}
                    </span>
                  </td>
                  <td className="px-4 py-3 text-right">
                    <button
                      type="button"
                      onClick={() => inspectBill(bill.id)}
                      className="text-brand-600 hover:underline font-medium text-xs"
                    >
                      Process
                    </button>
                  </td>
                </tr>
              ))}
              {(!bills || bills.items.length === 0) && (
                <tr>
                  <td colSpan={7} className="px-4 py-10 text-center text-sm text-slate-500">
                    No bills yet. Click "Enter Bill" to record a supplier bill.
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>

        <div className="bg-white rounded-xl border border-slate-200 p-5 space-y-4">
          <div className="flex items-center gap-2">
            <Truck className="w-4 h-4 text-brand-600" />
            <h2 className="font-semibold text-slate-900">Bill Processing & Payment</h2>
          </div>

          {selectedDetail ? (
            <div className="space-y-4">
              <div className="flex items-center justify-between">
                <div>
                  <div className="font-mono font-semibold text-slate-900">
                    {selectedDetail.bill_number}
                  </div>
                  <div className="text-xs text-slate-500">{selectedDetail.supplier_name}</div>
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
                        {l.expense_account_code} {l.expense_account_name} · {l.quantity} ×{" "}
                        {l.unit_price}
                      </div>
                    </div>
                    <div className="font-mono text-slate-900 shrink-0">{l.line_total}</div>
                  </div>
                ))}
              </div>

              {selectedDetail.payments.length > 0 && (
                <div className="border-t border-slate-200 pt-3 space-y-1">
                  <div className="text-xs font-semibold text-slate-700">Vendor Payments</div>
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
                {selectedDetail.status === "draft" && hasPermission("bill:approve") && (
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
                {selectedDetail.status !== "cancelled" &&
                  Number(selectedDetail.amount_paid) === 0 &&
                  hasPermission("bill:cancel") && (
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

              {["approved", "partially_paid"].includes(selectedDetail.status) &&
                hasPermission("bill:pay") && (
                  <div className="border-t border-slate-200 pt-3 space-y-2">
                    <div className="text-xs font-semibold text-slate-800 flex items-center gap-1.5">
                      <CreditCard className="w-3.5 h-3.5 text-brand-600" />
                      Pay Supplier Bill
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
                      disabled={payMutation.isPending}
                      onClick={() => payMutation.mutate()}
                      className="w-full py-2 rounded-lg bg-brand-600 hover:bg-brand-700 text-white text-xs font-medium"
                    >
                      Post Vendor Payment
                    </button>
                  </div>
                )}
            </div>
          ) : (
            <p className="text-xs text-slate-500">
              Select a bill from the table to inspect expense lines, approve (posts Expense/Tax/AP
              journal), pay, or cancel.
            </p>
          )}
        </div>
      </div>
    </div>
  );
}
