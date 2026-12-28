import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Briefcase,
  ClipboardList,
  Clock,
  Coins,
  FileUp,
  Layers,
  Package,
  Plus,
  Receipt,
  Truck,
} from "lucide-react";
import { api, ApiError } from "../services/api";
import { useOptionalActiveOrg } from "../hooks/useActiveOrg";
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
  PageHeader,
  Select,
  Tabs,
  statusBadgeVariant,
} from "../components/ui";
import type {
  DeliveryChallan,
  ExpenseClaim,
  InventoryAdjustment,
  PriceListDetail,
  Project,
  RetainerInvoice,
  SalesOrder,
} from "../types/api";

export function OperationsHubPage() {
  const activeOrgCtx = useOptionalActiveOrg();
  const activeOrg = activeOrgCtx?.activeOrg ?? null;
  const activeOrgId = activeOrgCtx?.activeOrgId ?? null;
  const { hasPermission } = useAuth();
  const queryClient = useQueryClient();

  const [tab, setTab] = useState<
    "expenses" | "projects" | "orders_retainers" | "pricing_adjustments" | "csv_import"
  >("expenses");
  const [notice, setNotice] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  // Shared Queries
  const { data: customers } = useQuery({
    queryKey: ["customers", activeOrgId],
    queryFn: () => api.listCustomers(activeOrgId!, { is_active: true }),
    enabled: Boolean(activeOrgId) && hasPermission("customer:read"),
  });
  const { data: accounts } = useQuery({
    queryKey: ["accounts", activeOrgId],
    queryFn: () => api.listAccounts(activeOrgId!, { per_page: 200 }),
    enabled: Boolean(activeOrgId),
  });
  const { data: items } = useQuery({
    queryKey: ["inventory-items", activeOrgId],
    queryFn: () => api.listInventoryItems(activeOrgId!, { active_only: true }),
    enabled: Boolean(activeOrgId) && hasPermission("inventory:read"),
  });

  // Tab Queries
  const { data: claims } = useQuery({
    queryKey: ["expense-claims", activeOrgId],
    queryFn: () => api.listExpenseClaims(activeOrgId!),
    enabled: Boolean(activeOrgId) && tab === "expenses" && hasPermission("expense:read"),
  });
  const { data: projects } = useQuery({
    queryKey: ["projects", activeOrgId],
    queryFn: () => api.listProjects(activeOrgId!),
    enabled: Boolean(activeOrgId) && tab === "projects" && hasPermission("project:read"),
  });
  const { data: salesOrders } = useQuery({
    queryKey: ["sales-orders", activeOrgId],
    queryFn: () => api.listSalesOrders(activeOrgId!),
    enabled: Boolean(activeOrgId) && tab === "orders_retainers" && hasPermission("sales_order:read"),
  });
  const { data: challans } = useQuery({
    queryKey: ["delivery-challans", activeOrgId],
    queryFn: () => api.listDeliveryChallans(activeOrgId!),
    enabled: Boolean(activeOrgId) && tab === "orders_retainers" && hasPermission("sales_order:read"),
  });
  const { data: retainers } = useQuery({
    queryKey: ["retainers", activeOrgId],
    queryFn: () => api.listRetainers(activeOrgId!),
    enabled: Boolean(activeOrgId) && tab === "orders_retainers" && hasPermission("sales_order:read"),
  });
  const { data: priceLists } = useQuery({
    queryKey: ["price-lists", activeOrgId],
    queryFn: () => api.listPriceLists(activeOrgId!),
    enabled: Boolean(activeOrgId) && tab === "pricing_adjustments" && hasPermission("price_list:read"),
  });
  const { data: adjustments } = useQuery({
    queryKey: ["inventory-adjustments", activeOrgId],
    queryFn: () => api.listInventoryAdjustments(activeOrgId!),
    enabled: Boolean(activeOrgId) && tab === "pricing_adjustments" && hasPermission("inventory:read"),
  });

  // Modals / Form states
  const [showExpModal, setShowExpModal] = useState(false);
  const [empName, setEmpName] = useState("");
  const [expDate, setExpDate] = useState("2026-12-28");
  const [expDesc, setExpDesc] = useState("");
  const [expAmt, setExpAmt] = useState("");
  const [expAcctId, setExpAcctId] = useState("");
  const [expBillable, setExpBillable] = useState(false);
  const [expCustId, setExpCustId] = useState("");

  const [showProjModal, setShowProjModal] = useState(false);
  const [projCode, setProjCode] = useState("");
  const [projName, setProjName] = useState("");
  const [projCustId, setProjCustId] = useState("");
  const [projRate, setProjRate] = useState("150.00");
  const [selectedProjId, setSelectedProjId] = useState<string>("");
  const [logTask, setLogTask] = useState("");
  const [logStaff, setLogStaff] = useState("");
  const [logHours, setLogHours] = useState("4.0");

  const [showSoModal, setShowSoModal] = useState(false);
  const [soCustId, setSoCustId] = useState("");
  const [soDesc, setSoDesc] = useState("");
  const [soPrice, setSoPrice] = useState("500.00");

  const [showRetModal, setShowRetModal] = useState(false);
  const [retCustId, setRetCustId] = useState("");
  const [retAmt, setRetAmt] = useState("1000.00");

  const [showPriceModal, setShowPriceModal] = useState(false);
  const [plName, setPlName] = useState("");
  const [plMarkup, setPlMarkup] = useState("10");

  const [showAdjModal, setShowAdjModal] = useState(false);
  const [adjItemId, setAdjItemId] = useState("");
  const [adjQty, setAdjQty] = useState("-1");
  const [adjReason, setAdjReason] = useState("Damaged goods write-off");

  const [csvEntity, setCsvEntity] = useState("customers");
  const [csvContent, setCsvContent] = useState("code,name,email,currency_code\nCUST-CSV-1,Alpine Traders,ap@alpine.example,USD");
  const [csvPreview, setCsvPreview] = useState<{ ready_count: number; duplicate_count: number; invalid_count: number } | null>(null);

  const { data: timeEntries } = useQuery({
    queryKey: ["time-entries", activeOrgId, selectedProjId],
    queryFn: () => api.listTimeEntries(activeOrgId!, selectedProjId),
    enabled: Boolean(activeOrgId && selectedProjId) && tab === "projects",
  });
  const { data: projProfit } = useQuery({
    queryKey: ["project-profitability", activeOrgId, selectedProjId],
    queryFn: () => api.getProjectProfitability(activeOrgId!, selectedProjId),
    enabled: Boolean(activeOrgId && selectedProjId) && tab === "projects",
  });

  const activeAccounts = (accounts?.items ?? []).filter((a) => a.is_active);
  const expAccountOpts = activeAccounts.filter((a) => a.account_type === "expenses" || a.account_type === "cost_of_goods_sold");
  const revAccountOpts = activeAccounts.filter((a) => a.account_type === "revenue");

  const createExpMut = useMutation({
    mutationFn: () =>
      api.createExpenseClaim(activeOrgId!, {
        employee_name: empName,
        expense_date: expDate,
        is_billable: expBillable,
        customer_id: expBillable ? expCustId || undefined : undefined,
        lines: [
          {
            description: expDesc,
            amount: expAmt,
            expense_account_id: expAcctId || expAccountOpts[0]?.id,
          },
        ],
      }),
    onSuccess: (res) => {
      queryClient.invalidateQueries({ queryKey: ["expense-claims", activeOrgId] });
      setShowExpModal(false);
      setNotice(`Expense claim ${res.claim_number} created.`);
    },
    onError: (e) => setErrorMsg(e instanceof ApiError ? e.message : "Failed to create claim"),
  });

  const approveExpMut = useMutation({
    mutationFn: (id: string) => api.approveExpenseClaim(activeOrgId!, id),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ["expense-claims", activeOrgId] });
      setNotice("Expense claim approved and posted to GL.");
    },
    onError: (e) => setErrorMsg(e instanceof ApiError ? e.message : "Failed to approve claim"),
  });

  const billExpMut = useMutation({
    mutationFn: (id: string) => api.billExpenseClaim(activeOrgId!, id),
    onSuccess: (inv) => {
      queryClient.invalidateQueries({ queryKey: ["expense-claims", activeOrgId] });
      setNotice(`Converted billable expense to Draft Invoice ${inv.invoice_number}.`);
    },
    onError: (e) => setErrorMsg(e instanceof ApiError ? e.message : "Failed to convert expense"),
  });

  const createProjMut = useMutation({
    mutationFn: () =>
      api.createProject(activeOrgId!, {
        code: projCode,
        name: projName,
        customer_id: projCustId,
        hourly_rate: projRate,
      }),
    onSuccess: (p) => {
      queryClient.invalidateQueries({ queryKey: ["projects", activeOrgId] });
      setSelectedProjId(p.id);
      setShowProjModal(false);
      setNotice(`Project ${p.code} created.`);
    },
    onError: (e) => setErrorMsg(e instanceof ApiError ? e.message : "Failed to create project"),
  });

  const logTimeMut = useMutation({
    mutationFn: () =>
      api.logTimeEntry(activeOrgId!, selectedProjId, {
        task_name: logTask,
        staff_name: logStaff,
        work_date: "2026-12-28",
        hours: logHours,
      }),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ["time-entries", activeOrgId, selectedProjId] });
      queryClient.invalidateQueries({ queryKey: ["project-profitability", activeOrgId, selectedProjId] });
      setLogTask("");
      setNotice("Time entry logged cleanly.");
    },
    onError: (e) => setErrorMsg(e instanceof ApiError ? e.message : "Failed to log hours"),
  });

  const billProjTimeMut = useMutation({
    mutationFn: () => api.billProjectTime(activeOrgId!, selectedProjId),
    onSuccess: (inv) => {
      queryClient.invalidateQueries({ queryKey: ["time-entries", activeOrgId, selectedProjId] });
      queryClient.invalidateQueries({ queryKey: ["project-profitability", activeOrgId, selectedProjId] });
      setNotice(`Billed unbilled project hours to Draft Invoice ${inv.invoice_number}.`);
    },
    onError: (e) => setErrorMsg(e instanceof ApiError ? e.message : "No unbilled hours"),
  });

  const createSoMut = useMutation({
    mutationFn: () =>
      api.createSalesOrder(activeOrgId!, {
        customer_id: soCustId,
        order_date: "2026-12-28",
        lines: [{ description: soDesc, quantity: "1", unit_price: soPrice, tax_rate: "0", revenue_account_id: revAccountOpts[0]?.id }],
      }),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ["sales-orders", activeOrgId] });
      setShowSoModal(false);
      setNotice("Sales order created.");
    },
    onError: (e) => setErrorMsg(e instanceof ApiError ? e.message : "Failed to create Sales Order"),
  });

  const createRetMut = useMutation({
    mutationFn: () =>
      api.createRetainer(activeOrgId!, { customer_id: retCustId, issue_date: "2026-12-28", amount: retAmt }),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ["retainers", activeOrgId] });
      setShowRetModal(false);
      setNotice("Retainer invoice created.");
    },
    onError: (e) => setErrorMsg(e instanceof ApiError ? e.message : "Failed to create retainer"),
  });

  const createPlMut = useMutation({
    mutationFn: () => api.createPriceList(activeOrgId!, { name: plName, markup_percent: plMarkup }),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ["price-lists", activeOrgId] });
      setShowPriceModal(false);
      setNotice("Price list created.");
    },
    onError: (e) => setErrorMsg(e instanceof ApiError ? e.message : "Failed to create price list"),
  });

  const createAdjMut = useMutation({
    mutationFn: () =>
      api.createInventoryAdjustment(activeOrgId!, {
        adjustment_date: "2026-12-28",
        reason: adjReason,
        lines: [{ inventory_item_id: adjItemId, quantity_delta: adjQty }],
      }),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ["inventory-adjustments", activeOrgId] });
      setShowAdjModal(false);
      setNotice("Inventory adjustment posted to GL and inventory valuation.");
    },
    onError: (e) => setErrorMsg(e instanceof ApiError ? e.message : "Inventory adjustment failed"),
  });

  const previewCsvMut = useMutation({
    mutationFn: () => api.previewCsvImport(activeOrgId!, { entity_type: csvEntity, csv_content: csvContent }),
    onSuccess: (res) => setCsvPreview(res),
    onError: (e) => setErrorMsg(e instanceof ApiError ? e.message : "CSV preview failed"),
  });

  const execCsvMut = useMutation({
    mutationFn: () => api.executeCsvImport(activeOrgId!, { entity_type: csvEntity, csv_content: csvContent }),
    onSuccess: (res) => {
      setCsvPreview(null);
      setNotice(`Imported ${res.imported_rows} ${res.entity_type} rows (${res.skipped_rows} skipped).`);
    },
    onError: (e) => setErrorMsg(e instanceof ApiError ? e.message : "CSV import failed"),
  });

  if (!activeOrgId) {
    return (
      <Card>
        <CardBody className="text-sm text-[var(--text-muted)]">Select an active company to open Operations Hub.</CardBody>
      </Card>
    );
  }

  return (
    <div className="space-y-6 animate-fade-up">
      <PageHeader
        title="Operations, Projects & Orders"
        subtitle={`${activeOrg?.name ?? ""} — Expense Claims, Projects/Time Tracking, Sales Orders, Retainers, Delivery Challans, Price Lists & CSV Imports`}
        actions={
          <Tabs
            variant="pills"
            active={tab}
            onChange={setTab}
            items={[
              { id: "expenses", label: "Expense Claims", icon: <Receipt className="w-3.5 h-3.5" /> },
              { id: "projects", label: "Projects & Time", icon: <Clock className="w-3.5 h-3.5" /> },
              { id: "orders_retainers", label: "Orders, Retainers & Challans", icon: <ClipboardList className="w-3.5 h-3.5" /> },
              { id: "pricing_adjustments", label: "Price Lists & Stock Adj", icon: <Package className="w-3.5 h-3.5" /> },
              { id: "csv_import", label: "CSV Onboarding Import", icon: <FileUp className="w-3.5 h-3.5" /> },
            ]}
          />
        }
      />

      {notice && <Alert tone="success" action={<Button size="sm" variant="ghost" onClick={() => setNotice(null)}>Dismiss</Button>}>{notice}</Alert>}
      {errorMsg && <Alert tone="error" action={<Button size="sm" variant="ghost" onClick={() => setErrorMsg(null)}>Dismiss</Button>}>{errorMsg}</Alert>}

      {tab === "expenses" && (
        <Card>
          <CardHeader
            title="Employee & Direct Expense Claims"
            subtitle="Approve expenses to post GL payables, reimburse staff, and convert billable expenses into Sales Invoices"
            icon={<Briefcase className="w-4 h-4" />}
            action={
              hasPermission("expense:manage") && (
                <Button size="sm" icon={<Plus className="w-3.5 h-3.5" />} onClick={() => setShowExpModal(true)}>
                  New Expense Claim
                </Button>
              )
            }
          />
          <CardBody>
            <DataTable<ExpenseClaim>
              data={claims ?? []}
              rowKey={(c) => c.id}
              emptyTitle="No expense claims yet"
              columns={[
                { key: "num", header: "Claim #", render: (c) => <span className="font-mono font-semibold">{c.claim_number}</span> },
                { key: "emp", header: "Employee", render: (c) => c.employee_name },
                { key: "date", header: "Date", render: (c) => c.expense_date },
                { key: "billable", header: "Billable", render: (c) => c.is_billable ? <Badge variant="info">{c.customer_name ?? "Customer"}</Badge> : "Internal" },
                { key: "total", header: "Amount", align: "right", render: (c) => <span className="font-mono">{c.total_amount} {c.currency_code}</span> },
                { key: "status", header: "Status", render: (c) => <Badge variant={statusBadgeVariant(c.status)}>{c.status}</Badge> },
                {
                  key: "actions",
                  header: "Actions",
                  align: "right",
                  render: (c) => (
                    <div className="flex justify-end gap-1.5">
                      {c.status === "draft" && hasPermission("expense:approve") && (
                        <Button size="sm" variant="outline" onClick={() => approveExpMut.mutate(c.id)}>Approve</Button>
                      )}
                      {c.is_billable && !c.billed_invoice_id && hasPermission("expense:manage") && (
                        <Button size="sm" variant="primary" onClick={() => billExpMut.mutate(c.id)}>Convert to Invoice</Button>
                      )}
                    </div>
                  ),
                },
              ]}
            />
          </CardBody>
        </Card>
      )}

      {tab === "projects" && (
        <div className="space-y-4">
          <Card>
            <CardHeader
              title="Projects & Time Tracking"
              subtitle="Track staff hours, project profitability, and convert unbilled timesheets directly into Customer Invoices"
              icon={<Clock className="w-4 h-4" />}
              action={hasPermission("project:manage") && (
                <Button size="sm" icon={<Plus className="w-3.5 h-3.5" />} onClick={() => { if (!projCustId && customers?.items?.[0]) setProjCustId(customers.items[0].id); setShowProjModal(true); }}>
                  New Project
                </Button>
              )}
            />
            <CardBody>
              <DataTable<Project>
                data={projects ?? []}
                rowKey={(p) => p.id}
                emptyTitle="No projects configured"
                columns={[
                  { key: "code", header: "Code", render: (p) => <span className="font-mono font-semibold">{p.code}</span> },
                  { key: "name", header: "Project", render: (p) => p.name },
                  { key: "cust", header: "Customer", render: (p) => p.customer_name },
                  { key: "rate", header: "Hourly Rate", align: "right", render: (p) => `${p.hourly_rate} ${p.currency_code}` },
                  { key: "actions", header: "Timesheet", align: "right", render: (p) => <Button size="sm" variant={selectedProjId === p.id ? "primary" : "outline"} onClick={() => setSelectedProjId(p.id)}>Manage Hours</Button> },
                ]}
              />
            </CardBody>
          </Card>

          {selectedProjId && projProfit && (
            <Card>
              <CardHeader
                title={`Timesheets: ${projProfit.project.name} (${projProfit.unbilled_hours}h unbilled / ${projProfit.unbilled_amount} ${projProfit.project.currency_code})`}
                action={<Button size="sm" onClick={() => billProjTimeMut.mutate()} disabled={Number(projProfit.unbilled_hours) <= 0}>Bill Unbilled Hours to Invoice</Button>}
              />
              <CardBody className="space-y-4">
                <div className="grid grid-cols-1 md:grid-cols-4 gap-2">
                  <Input placeholder="Task name" value={logTask} onChange={(e) => setLogTask(e.target.value)} />
                  <Input placeholder="Staff member" value={logStaff} onChange={(e) => setLogStaff(e.target.value)} />
                  <Input type="number" step="0.25" value={logHours} onChange={(e) => setLogHours(e.target.value)} />
                  <Button onClick={() => logTimeMut.mutate()} disabled={!logTask.trim() || !logStaff.trim()}>Log Hours</Button>
                </div>
                <DataTable
                  data={timeEntries ?? []}
                  rowKey={(t) => t.id}
                  emptyTitle="No hours logged"
                  columns={[
                    { key: "date", header: "Date", render: (t) => t.work_date },
                    { key: "task", header: "Task", render: (t) => t.task_name },
                    { key: "staff", header: "Staff", render: (t) => t.staff_name },
                    { key: "hrs", header: "Hours", align: "right", render: (t) => t.hours },
                    { key: "st", header: "Status", render: (t) => <Badge variant={statusBadgeVariant(t.billing_status)}>{t.billing_status}</Badge> },
                  ]}
                />
              </CardBody>
            </Card>
          )}
        </div>
      )}

      {tab === "orders_retainers" && (
        <div className="space-y-4">
          <Card>
            <CardHeader
              title="Sales Orders"
              action={<Button size="sm" icon={<Plus className="w-3.5 h-3.5" />} onClick={() => { if (!soCustId && customers?.items?.[0]) setSoCustId(customers.items[0].id); setShowSoModal(true); }}>New Sales Order</Button>}
            />
            <CardBody>
              <DataTable<SalesOrder>
                data={salesOrders ?? []}
                rowKey={(s) => s.id}
                emptyTitle="No sales orders"
                columns={[
                  { key: "no", header: "SO #", render: (s) => <span className="font-mono font-semibold">{s.so_number}</span> },
                  { key: "cust", header: "Customer", render: (s) => s.customer_name },
                  { key: "amt", header: "Total", align: "right", render: (s) => `${s.total_amount} ${s.currency_code}` },
                  { key: "st", header: "Status", render: (s) => <Badge variant={statusBadgeVariant(s.status)}>{s.status}</Badge> },
                  {
                    key: "act",
                    header: "Actions",
                    align: "right",
                    render: (s) => (
                      <div className="flex justify-end gap-1">
                        {s.status === "draft" && <Button size="sm" variant="outline" onClick={() => api.confirmSalesOrder(activeOrgId!, s.id).then(() => queryClient.invalidateQueries({ queryKey: ["sales-orders", activeOrgId] }))}>Confirm</Button>}
                        {s.status !== "invoiced" && <Button size="sm" onClick={() => api.convertSalesOrder(activeOrgId!, s.id).then(() => { queryClient.invalidateQueries({ queryKey: ["sales-orders", activeOrgId] }); setNotice("Sales order converted to Draft Invoice."); })}>Convert to Invoice</Button>}
                      </div>
                    ),
                  },
                ]}
              />
            </CardBody>
          </Card>

          <Card>
            <CardHeader
              title="Retainer Invoices (Customer Deposits)"
              icon={<Coins className="w-4 h-4" />}
              action={<Button size="sm" icon={<Plus className="w-3.5 h-3.5" />} onClick={() => { if (!retCustId && customers?.items?.[0]) setRetCustId(customers.items[0].id); setShowRetModal(true); }}>New Retainer</Button>}
            />
            <CardBody>
              <DataTable<RetainerInvoice>
                data={retainers ?? []}
                rowKey={(r) => r.id}
                emptyTitle="No retainer invoices"
                columns={[
                  { key: "no", header: "Retainer #", render: (r) => <span className="font-mono font-semibold">{r.retainer_number}</span> },
                  { key: "cust", header: "Customer", render: (r) => r.customer_name },
                  { key: "amt", header: "Deposit", align: "right", render: (r) => `${r.amount} ${r.currency_code}` },
                  { key: "col", header: "Collected", align: "right", render: (r) => r.amount_collected },
                  { key: "app", header: "Applied", align: "right", render: (r) => r.amount_applied },
                  { key: "st", header: "Status", render: (r) => <Badge variant={statusBadgeVariant(r.status)}>{r.status}</Badge> },
                  {
                    key: "act",
                    header: "Collect",
                    align: "right",
                    render: (r) => r.status === "draft" ? (
                      <Button size="sm" variant="outline" onClick={() => api.collectRetainer(activeOrgId!, r.id, { payment_date: "2026-12-28", amount: r.amount }).then(() => { queryClient.invalidateQueries({ queryKey: ["retainers", activeOrgId] }); setNotice("Retainer deposit collected to Customer Deposits 2300."); })}>Record Collection</Button>
                    ) : null,
                  },
                ]}
              />
            </CardBody>
          </Card>

          <Card>
            <CardHeader title="Delivery Challans" icon={<Truck className="w-4 h-4" />} />
            <CardBody>
              <DataTable<DeliveryChallan>
                data={challans ?? []}
                rowKey={(d) => d.id}
                emptyTitle="No delivery challans"
                columns={[
                  { key: "no", header: "Challan #", render: (d) => <span className="font-mono font-semibold">{d.challan_number}</span> },
                  { key: "type", header: "Type", render: (d) => d.challan_type },
                  { key: "cust", header: "Customer", render: (d) => d.customer_name ?? "-" },
                  { key: "st", header: "Status", render: (d) => <Badge variant={statusBadgeVariant(d.status)}>{d.status}</Badge> },
                  {
                    key: "act",
                    header: "Workflow",
                    align: "right",
                    render: (d) => d.status === "draft" ? (
                      <Button size="sm" variant="outline" onClick={() => api.dispatchDeliveryChallan(activeOrgId!, d.id).then(() => queryClient.invalidateQueries({ queryKey: ["delivery-challans", activeOrgId] }))}>Dispatch</Button>
                    ) : null,
                  },
                ]}
              />
            </CardBody>
          </Card>
        </div>
      )}

      {tab === "pricing_adjustments" && (
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
          <Card>
            <CardHeader
              title="Price Lists"
              icon={<Layers className="w-4 h-4" />}
              action={<Button size="sm" icon={<Plus className="w-3.5 h-3.5" />} onClick={() => setShowPriceModal(true)}>New Price List</Button>}
            />
            <CardBody>
              <DataTable<PriceListDetail>
                data={priceLists ?? []}
                rowKey={(p) => p.price_list.id}
                emptyTitle="No custom price lists"
                columns={[
                  { key: "name", header: "Name", render: (p) => p.price_list.name },
                  { key: "mode", header: "Mode", render: (p) => p.price_list.pricing_mode },
                  { key: "markup", header: "Markup %", align: "right", render: (p) => `${p.price_list.markup_percent}%` },
                ]}
              />
            </CardBody>
          </Card>

          <Card>
            <CardHeader
              title="Inventory Stock Adjustments"
              icon={<Package className="w-4 h-4" />}
              action={<Button size="sm" icon={<Plus className="w-3.5 h-3.5" />} onClick={() => { if (!adjItemId && items?.[0]) setAdjItemId(items[0].id); setShowAdjModal(true); }}>Adjust Stock</Button>}
            />
            <CardBody>
              <DataTable<InventoryAdjustment>
                data={adjustments ?? []}
                rowKey={(a) => a.id}
                emptyTitle="No inventory adjustments"
                columns={[
                  { key: "num", header: "Adjustment #", render: (a) => <span className="font-mono font-semibold">{a.adjustment_number}</span> },
                  { key: "reason", header: "Reason", render: (a) => a.reason },
                  { key: "val", header: "GL Value Impact", align: "right", render: (a) => a.total_value_impact },
                ]}
              />
            </CardBody>
          </Card>
        </div>
      )}

      {tab === "csv_import" && (
        <Card>
          <CardHeader title="Bulk CSV Onboarding Importer" subtitle="Preview validation and atomic import for Customers, Suppliers, Inventory Items, Accounts, or Opening Balances" icon={<FileUp className="w-4 h-4" />} />
          <CardBody className="space-y-4">
            <Field label="Entity Type">
              <Select value={csvEntity} onChange={(e) => setCsvEntity(e.target.value)}>
                <option value="customers">Customers</option>
                <option value="suppliers">Suppliers</option>
                <option value="inventory_items">Inventory Items</option>
                <option value="accounts">Chart of Accounts</option>
                <option value="opening_balances">Opening Balances Journal</option>
              </Select>
            </Field>
            <Field label="CSV Data (with header row)">
              <textarea
                rows={6}
                className="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-3 font-mono text-xs"
                value={csvContent}
                onChange={(e) => setCsvContent(e.target.value)}
              />
            </Field>
            {csvPreview && (
              <Alert tone="info">
                Ready: {csvPreview.ready_count} | Duplicates: {csvPreview.duplicate_count} | Invalid: {csvPreview.invalid_count}
              </Alert>
            )}
            <div className="flex gap-2">
              <Button variant="outline" onClick={() => previewCsvMut.mutate()}>Preview CSV</Button>
              <Button onClick={() => execCsvMut.mutate()}>Execute Import</Button>
            </div>
          </CardBody>
        </Card>
      )}

      {/* Modals */}
      <Modal open={showExpModal} onClose={() => setShowExpModal(false)} title="New Expense Claim">
        <div className="space-y-3">
          <Field label="Employee Name"><Input value={empName} onChange={(e) => setEmpName(e.target.value)} /></Field>
          <Field label="Expense Date"><Input type="date" value={expDate} onChange={(e) => setExpDate(e.target.value)} /></Field>
          <Field label="Description"><Input value={expDesc} onChange={(e) => setExpDesc(e.target.value)} /></Field>
          <Field label="Amount"><Input type="number" step="0.01" value={expAmt} onChange={(e) => setExpAmt(e.target.value)} /></Field>
          <Field label="Expense Account">
            <Select value={expAcctId || expAccountOpts[0]?.id || ""} onChange={(e) => setExpAcctId(e.target.value)}>
              {expAccountOpts.map((a) => <option key={a.id} value={a.id}>{a.code} {a.name}</option>)}
            </Select>
          </Field>
          <label className="flex items-center gap-2 text-xs">
            <input type="checkbox" checked={expBillable} onChange={(e) => setExpBillable(e.target.checked)} />
            Billable to Customer
          </label>
          {expBillable && (
            <Field label="Customer">
              <Select value={expCustId} onChange={(e) => setExpCustId(e.target.value)}>
                <option value="">Select customer...</option>
                {(customers?.items ?? []).map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
              </Select>
            </Field>
          )}
          <div className="flex justify-end gap-2"><Button variant="ghost" onClick={() => setShowExpModal(false)}>Cancel</Button><Button onClick={() => createExpMut.mutate()}>Save Claim</Button></div>
        </div>
      </Modal>

      <Modal open={showProjModal} onClose={() => setShowProjModal(false)} title="New Project">
        <div className="space-y-3">
          <Field label="Project Code"><Input value={projCode} onChange={(e) => setProjCode(e.target.value)} placeholder="PRJ-01" /></Field>
          <Field label="Project Name"><Input value={projName} onChange={(e) => setProjName(e.target.value)} /></Field>
          <Field label="Customer"><Select value={projCustId} onChange={(e) => setProjCustId(e.target.value)}>{(customers?.items ?? []).map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}</Select></Field>
          <Field label="Hourly Rate"><Input type="number" step="0.01" value={projRate} onChange={(e) => setProjRate(e.target.value)} /></Field>
          <div className="flex justify-end gap-2"><Button variant="ghost" onClick={() => setShowProjModal(false)}>Cancel</Button><Button onClick={() => createProjMut.mutate()}>Create Project</Button></div>
        </div>
      </Modal>

      <Modal open={showSoModal} onClose={() => setShowSoModal(false)} title="New Sales Order">
        <div className="space-y-3">
          <Field label="Customer"><Select value={soCustId} onChange={(e) => setSoCustId(e.target.value)}>{(customers?.items ?? []).map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}</Select></Field>
          <Field label="Item / Service Description"><Input value={soDesc} onChange={(e) => setSoDesc(e.target.value)} /></Field>
          <Field label="Amount"><Input type="number" step="0.01" value={soPrice} onChange={(e) => setSoPrice(e.target.value)} /></Field>
          <div className="flex justify-end gap-2"><Button variant="ghost" onClick={() => setShowSoModal(false)}>Cancel</Button><Button onClick={() => createSoMut.mutate()}>Create Sales Order</Button></div>
        </div>
      </Modal>

      <Modal open={showRetModal} onClose={() => setShowRetModal(false)} title="New Retainer Invoice">
        <div className="space-y-3">
          <Field label="Customer"><Select value={retCustId} onChange={(e) => setRetCustId(e.target.value)}>{(customers?.items ?? []).map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}</Select></Field>
          <Field label="Deposit Amount"><Input type="number" step="0.01" value={retAmt} onChange={(e) => setRetAmt(e.target.value)} /></Field>
          <div className="flex justify-end gap-2"><Button variant="ghost" onClick={() => setShowRetModal(false)}>Cancel</Button><Button onClick={() => createRetMut.mutate()}>Create Retainer</Button></div>
        </div>
      </Modal>

      <Modal open={showPriceModal} onClose={() => setShowPriceModal(false)} title="New Price List">
        <div className="space-y-3">
          <Field label="Name"><Input value={plName} onChange={(e) => setPlName(e.target.value)} placeholder="Enterprise -10% Tier" /></Field>
          <Field label="Markup / Markdown %"><Input type="number" step="0.1" value={plMarkup} onChange={(e) => setPlMarkup(e.target.value)} /></Field>
          <div className="flex justify-end gap-2"><Button variant="ghost" onClick={() => setShowPriceModal(false)}>Cancel</Button><Button onClick={() => createPlMut.mutate()}>Create Price List</Button></div>
        </div>
      </Modal>

      <Modal open={showAdjModal} onClose={() => setShowAdjModal(false)} title="Adjust Inventory Stock">
        <div className="space-y-3">
          <Field label="Inventory Item"><Select value={adjItemId} onChange={(e) => setAdjItemId(e.target.value)}>{(items ?? []).map((i) => <option key={i.id} value={i.id}>{i.sku} — {i.name} (QOH: {i.quantity_on_hand})</option>)}</Select></Field>
          <Field label="Quantity Delta (+/-)"><Input type="number" step="1" value={adjQty} onChange={(e) => setAdjQty(e.target.value)} /></Field>
          <Field label="Reason"><Input value={adjReason} onChange={(e) => setAdjReason(e.target.value)} /></Field>
          <div className="flex justify-end gap-2"><Button variant="ghost" onClick={() => setShowAdjModal(false)}>Cancel</Button><Button onClick={() => createAdjMut.mutate()}>Post Adjustment</Button></div>
        </div>
      </Modal>
    </div>
  );
}

export default OperationsHubPage;
