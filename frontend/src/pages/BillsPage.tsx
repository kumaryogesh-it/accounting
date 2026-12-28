import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { CheckCircle2, CreditCard, Plus, Trash2, Truck, UserPlus, XCircle } from "lucide-react";
import { api, ApiError } from "../services/api";
import { useOptionalActiveOrg } from "../hooks/useActiveOrg";
import { useAuth } from "../hooks/useAuth";
import type { BillDetail } from "../types/api";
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

  const { data: bills, isLoading } = useQuery({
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
      <NoActiveOrgCard description="Select or create an active company to manage suppliers and process bills." />
    );
  }

  const actions = (
    <div className="flex flex-wrap gap-2">
      {hasPermission("supplier:manage") && (
        <Button
          variant="outline"
          icon={<UserPlus className="w-4 h-4" />}
          onClick={() => setShowNewSupplier((v) => !v)}
        >
          New Supplier
        </Button>
      )}
      {hasPermission("bill:create") && (
        <Button
          icon={<Plus className="w-4 h-4" />}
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
        >
          Enter Bill
        </Button>
      )}
    </div>
  );

  return (
    <div className="space-y-6 animate-fade-up">
      {!embedded ? (
        <PageHeader
          title="Purchases & Bills (AP)"
          subtitle={`${activeOrg?.name ?? ""} (${activeOrg?.functional_currency ?? ""}) — Enter supplier bills, approve and post Expense/Tax/AP journals, and process vendor payments`}
          badge={
            <Badge variant="neutral" dot>
              {bills?.total ?? 0} bills
            </Badge>
          }
          actions={actions}
        />
      ) : (
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="text-sm font-medium text-[var(--text-secondary)]">
            Supplier Bills &amp; Payments
          </div>
          {actions}
        </div>
      )}

      {notice && <Alert tone="success">{notice}</Alert>}
      {errorMsg && <Alert tone="error">{errorMsg}</Alert>}

      {showNewSupplier && (
        <Card>
          <CardHeader title="Add Supplier" icon={<UserPlus className="w-4 h-4" />} />
          <CardBody className="space-y-4">
            <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-3">
              <Field label="Code">
                <Input
                  placeholder="Code (e.g. SUP-01)"
                  value={supCode}
                  onChange={(e) => setSupCode(e.target.value)}
                  className="uppercase font-mono"
                />
              </Field>
              <Field label="Supplier Name">
                <Input
                  placeholder="Supplier Name"
                  value={supName}
                  onChange={(e) => setSupName(e.target.value)}
                />
              </Field>
              <Field label="Accounts Email">
                <Input
                  type="email"
                  placeholder="Accounts Email"
                  value={supEmail}
                  onChange={(e) => setSupEmail(e.target.value)}
                />
              </Field>
              <Field label="Terms (Days)">
                <Input
                  type="number"
                  placeholder="Terms (days)"
                  value={supTerms}
                  onChange={(e) => setSupTerms(e.target.value)}
                />
              </Field>
            </div>
            <div className="flex justify-end gap-2">
              <Button variant="outline" size="sm" onClick={() => setShowNewSupplier(false)}>
                Cancel
              </Button>
              <Button
                size="sm"
                loading={supplierMutation.isPending}
                onClick={() => supplierMutation.mutate()}
              >
                Save Supplier
              </Button>
            </div>
          </CardBody>
        </Card>
      )}

      {showCreateBill && (
        <Card>
          <CardHeader
            title="Enter Supplier Bill (Draft)"
            subtitle="Draft bills require approval before creating AP/Expense GL entries"
            icon={<Truck className="w-4 h-4" />}
          />
          <CardBody className="space-y-4">
            <div className="grid grid-cols-1 md:grid-cols-5 gap-4">
              <Field label="Supplier" className="md:col-span-2">
                <Select
                  aria-label="Supplier"
                  value={supplierId}
                  onChange={(e) => setSupplierId(e.target.value)}
                >
                  <option value="">Select supplier...</option>
                  {suppliers?.items.map((s) => (
                    <option key={s.id} value={s.id}>
                      {s.code} — {s.name}
                    </option>
                  ))}
                </Select>
              </Field>
              <Field label="Bill Date">
                <Input type="date" value={issueDate} onChange={(e) => setIssueDate(e.target.value)} />
              </Field>
              <Field label="Due Date">
                <Input type="date" value={dueDate} onChange={(e) => setDueDate(e.target.value)} />
              </Field>
              <Field label="Currency">
                <Select
                  aria-label="Bill Currency"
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
                placeholder="Vendor Invoice # (optional)"
                value={supplierInvNo}
                onChange={(e) => setSupplierInvNo(e.target.value)}
              />
              <Input
                placeholder="Bill notes"
                value={notes}
                onChange={(e) => setNotes(e.target.value)}
              />
            </div>

            <div className="space-y-2.5">
              <div className="flex items-center justify-between">
                <span className="text-xs font-semibold text-[var(--text-secondary)]">
                  Bill Expense Lines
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
                        expense_account_id: expenseAccounts[0]?.id ?? "",
                      },
                    ])
                  }
                >
                  + Add Expense Line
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
                        const invAcct = expenseAccounts.find((a) => a.code === "1200");
                        setLines((prev) =>
                          prev.map((l, i) =>
                            i === idx
                              ? {
                                  ...l,
                                  inventory_item_id: e.target.value,
                                  description: item ? `${item.sku} — ${item.name}` : l.description,
                                  unit_price:
                                    item && Number(item.unit_cost) > 0
                                      ? item.unit_cost
                                      : l.unit_price,
                                  expense_account_id:
                                    item?.inventory_account_id || invAcct?.id || l.expense_account_id,
                                }
                              : l
                          )
                        );
                      }}
                      className="text-xs px-2"
                    >
                      <option value="">Expense / Non-stock</option>
                      {(inventoryItems ?? []).map((item) => (
                        <option key={item.id} value={item.id}>
                          {item.sku} — {item.name}
                        </option>
                      ))}
                    </Select>
                  </div>
                  <div className="md:col-span-3">
                    <Input
                      placeholder="Expense / asset description"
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
                      value={line.expense_account_id}
                      onChange={(e) =>
                        setLines((prev) =>
                          prev.map((l, i) =>
                            i === idx ? { ...l, expense_account_id: e.target.value } : l
                          )
                        )
                      }
                      className="text-xs px-2"
                    >
                      <option value="">Expense / Asset account...</option>
                      {expenseAccounts.map((a) => (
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
                      placeholder="Unit Cost"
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
              <Button variant="outline" onClick={() => setShowCreateBill(false)}>
                Cancel
              </Button>
              <Button
                loading={createBillMutation.isPending}
                onClick={() => createBillMutation.mutate()}
              >
                Save Draft Bill
              </Button>
            </div>
          </CardBody>
        </Card>
      )}

      <div className="flex flex-wrap items-center justify-between gap-3">
        <Select
          aria-label="Filter bill status"
          className="w-auto min-w-[170px]"
          value={statusFilter}
          onChange={(e) => setStatusFilter(e.target.value)}
        >
          <option value="">All Statuses</option>
          <option value="draft">Draft</option>
          <option value="approved">Approved</option>
          <option value="partially_paid">Partially Paid</option>
          <option value="paid">Paid</option>
          <option value="cancelled">Cancelled</option>
        </Select>

        <div className="text-xs text-[var(--text-muted)] font-mono tabular-nums">
          {suppliers?.total ?? 0} active suppliers · {bills?.total ?? 0} bills
        </div>
      </div>

      <div className="grid grid-cols-1 2xl:grid-cols-3 gap-6 items-start">
        <TableContainer className="2xl:col-span-2 min-w-0">
          {isLoading ? (
            <TableSkeleton rows={5} columns={7} />
          ) : !bills || bills.items.length === 0 ? (
            <EmptyState
              icon={<Truck className="w-5 h-5" />}
              title="No bills yet"
              description='Click "Enter Bill" to record a supplier bill.'
            />
          ) : (
            <Table>
              <Thead>
                <Tr>
                  <Th>Bill #</Th>
                  <Th>Supplier</Th>
                  <Th>Due</Th>
                  <Th align="right">Total</Th>
                  <Th align="right">Paid</Th>
                  <Th>Status</Th>
                  <Th align="right">Action</Th>
                </Tr>
              </Thead>
              <Tbody>
                {bills.items.map((bill) => (
                  <Tr
                    key={bill.id}
                    className={`hover:bg-[var(--bg-hover)] transition-colors ${
                      selectedDetail?.id === bill.id ? "bg-brand-50/40 dark:bg-brand-500/10" : ""
                    }`}
                  >
                    <Td className="font-mono text-xs font-semibold text-[var(--text-primary)]">
                      {bill.bill_number}
                    </Td>
                    <Td>{bill.supplier_name}</Td>
                    <Td className="font-mono text-xs text-[var(--text-secondary)]">
                      {bill.due_date}
                    </Td>
                    <Td align="right" className="font-mono tabular-nums">
                      {bill.total_amount} {bill.currency_code}
                    </Td>
                    <Td align="right" className="font-mono tabular-nums text-[var(--text-secondary)]">
                      {bill.amount_paid}
                    </Td>
                    <Td>
                      <Badge variant={statusBadgeVariant(bill.status)} dot>
                        {bill.status}
                      </Badge>
                    </Td>
                    <Td align="right">
                      <Button
                        size="sm"
                        variant="ghost"
                        className="text-brand-600 dark:text-brand-400"
                        onClick={() => inspectBill(bill.id)}
                      >
                        Process
                      </Button>
                    </Td>
                  </Tr>
                ))}
              </Tbody>
            </Table>
          )}
        </TableContainer>

        <Card>
          <CardHeader title="Bill Processing & Payment" icon={<Truck className="w-4 h-4" />} />
          <CardBody className="space-y-4">
            {selectedDetail ? (
              <div className="space-y-4">
                <div className="flex items-center justify-between gap-2">
                  <div>
                    <div className="font-mono font-semibold text-[var(--text-primary)]">
                      {selectedDetail.bill_number}
                    </div>
                    <div className="text-xs text-[var(--text-muted)]">
                      {selectedDetail.supplier_name}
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
                          {l.expense_account_code} {l.expense_account_name} · {l.quantity} ×{" "}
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
                      Vendor Payments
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
                  {selectedDetail.status === "draft" && hasPermission("bill:approve") && (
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
                  {selectedDetail.status !== "cancelled" &&
                    Number(selectedDetail.amount_paid) === 0 &&
                    hasPermission("bill:cancel") && (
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

                {["approved", "partially_paid"].includes(selectedDetail.status) &&
                  hasPermission("bill:pay") && (
                    <div className="border-t border-[var(--border-subtle)] pt-3 space-y-2.5">
                      <div className="text-xs font-semibold text-[var(--text-primary)] flex items-center gap-1.5">
                        <CreditCard className="w-3.5 h-3.5 text-brand-500" />
                        Pay Supplier Bill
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
                        loading={payMutation.isPending}
                        onClick={() => payMutation.mutate()}
                      >
                        Post Vendor Payment
                      </Button>
                    </div>
                  )}
              </div>
            ) : (
              <p className="text-xs text-[var(--text-muted)] leading-relaxed">
                Select a bill from the table to inspect expense lines, approve (posts Expense/Tax/AP
                journal), pay, or cancel.
              </p>
            )}
          </CardBody>
        </Card>
      </div>
    </div>
  );
}
