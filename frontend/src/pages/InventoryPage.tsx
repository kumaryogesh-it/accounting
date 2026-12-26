import { useMemo, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  AlertTriangle,
  ArrowDownRight,
  ArrowUpRight,
  Boxes,
  Package,
  Plus,
  RefreshCw,
} from "lucide-react";
import { api, ApiError } from "../services/api";
import { useOptionalActiveOrg } from "../hooks/useActiveOrg";
import { useAuth } from "../hooks/useAuth";
import type { InventoryItem, InventoryMovement } from "../types/api";
import {
  Alert,
  Badge,
  Button,
  Card,
  CardBody,
  CardHeader,
  DataTable,
  EmptyState,
  Field,
  Input,
  Modal,
  PageHeader,
  Select,
  StatCard,
  Tabs,
  type ColumnDef,
} from "../components/ui";

type InvTab = "catalog" | "movements";

function fmtMoney(val: string | number | null | undefined, ccy = "USD") {
  const num = Number(val ?? 0);
  if (Number.isNaN(num)) return `${ccy} 0.00`;
  return `${ccy} ${num.toLocaleString(undefined, {
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  })}`;
}

export function InventoryPage() {
  const activeOrgCtx = useOptionalActiveOrg();
  const activeOrg = activeOrgCtx?.activeOrg ?? null;
  const activeOrgId = activeOrgCtx?.activeOrgId ?? null;
  const { hasPermission } = useAuth();
  const queryClient = useQueryClient();

  const canManage = hasPermission("inventory:manage");
  const canAdjust = hasPermission("inventory:adjust");

  const [tab, setTab] = useState<InvTab>("catalog");
  const [notice, setNotice] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  // Create SKU modal
  const [showNewItem, setShowNewItem] = useState(false);
  const [sku, setSku] = useState("");
  const [itemName, setItemName] = useState("");
  const [description, setDescription] = useState("");
  const [uom, setUom] = useState("unit");
  const [salePrice, setSalePrice] = useState("0.00");
  const [reorderPoint, setReorderPoint] = useState("5");

  // Stock Movement modal
  const [showMovementModal, setShowMovementModal] = useState(false);
  const [moveItemId, setMoveItemId] = useState("");
  const [moveType, setMoveType] = useState("purchase_receipt");
  const [moveDate, setMoveDate] = useState("2026-12-26");
  const [moveQty, setMoveQty] = useState("10");
  const [moveUnitCost, setMoveUnitCost] = useState("100.00");
  const [moveRef, setMoveRef] = useState("");
  const [moveNotes, setMoveNotes] = useState("");

  const {
    data: valuation,
    isLoading: valLoading,
    refetch: refetchValuation,
  } = useQuery({
    queryKey: ["inventory-valuation", activeOrgId],
    queryFn: () => api.getInventoryValuation(activeOrgId!),
    enabled: Boolean(activeOrgId),
  });

  const { data: movements = [], isLoading: movLoading } = useQuery({
    queryKey: ["inventory-movements", activeOrgId],
    queryFn: () => api.listInventoryMovements(activeOrgId!),
    enabled: Boolean(activeOrgId),
  });

  const ccy = valuation?.currency_code ?? activeOrg?.functional_currency ?? "USD";
  const items = valuation?.items ?? [];

  const itemNameMap = useMemo(() => {
    const map = new Map<string, InventoryItem>();
    items.forEach((it) => map.set(it.id, it));
    return map;
  }, [items]);

  const invalidateInventory = () => {
    queryClient.invalidateQueries({ queryKey: ["inventory-valuation", activeOrgId] });
    queryClient.invalidateQueries({ queryKey: ["inventory-movements", activeOrgId] });
  };

  const createItemMut = useMutation({
    mutationFn: () =>
      api.createInventoryItem(activeOrgId!, {
        sku: sku.trim(),
        name: itemName.trim(),
        description: description.trim() || undefined,
        unit_of_measure: uom.trim() || "unit",
        valuation_method: "weighted_average",
        sale_price: salePrice || "0",
        reorder_point: reorderPoint || "0",
      }),
    onSuccess: (created) => {
      setShowNewItem(false);
      setSku("");
      setItemName("");
      setDescription("");
      setErrorMsg(null);
      setNotice(`Created inventory item ${created.sku} (${created.name}).`);
      invalidateInventory();
    },
    onError: (e: unknown) => {
      setErrorMsg(e instanceof ApiError ? e.message : "Failed to create SKU.");
    },
  });

  const recordMoveMut = useMutation({
    mutationFn: () => {
      const targetId = moveItemId || items[0]?.id;
      if (!targetId) throw new Error("Select an inventory SKU first");
      const needsCost =
        moveType === "purchase_receipt" ||
        moveType === "adjustment_in" ||
        moveType === "opening_balance";
      return api.recordInventoryMovement(activeOrgId!, targetId, {
        movement_type: moveType,
        movement_date: moveDate,
        quantity: moveQty,
        unit_cost: needsCost ? moveUnitCost : undefined,
        reference: moveRef.trim() || undefined,
        notes: moveNotes.trim() || undefined,
      });
    },
    onSuccess: (mv) => {
      setShowMovementModal(false);
      setMoveRef("");
      setMoveNotes("");
      setErrorMsg(null);
      setNotice(
        `Recorded ${mv.movement_number} (${mv.movement_type}) — GL journal posted and weighted-average cost updated.`
      );
      invalidateInventory();
    },
    onError: (e: unknown) => {
      setErrorMsg(e instanceof ApiError ? e.message : String(e));
    },
  });

  const openMovementForItem = (item?: InventoryItem) => {
    setMoveItemId(item?.id ?? items[0]?.id ?? "");
    setShowMovementModal(true);
  };

  const itemColumns: ColumnDef<InventoryItem>[] = [
    {
      key: "sku",
      header: "SKU / Item",
      sortValue: (r) => r.sku,
      render: (r) => (
        <div>
          <div className="font-mono text-xs font-semibold text-[var(--text-primary)]">{r.sku}</div>
          <div className="text-sm font-medium text-[var(--text-primary)]">{r.name}</div>
          {r.description && (
            <div className="text-xs text-[var(--text-muted)] line-clamp-1">{r.description}</div>
          )}
        </div>
      ),
    },
    {
      key: "method",
      header: "Valuation",
      sortValue: (r) => r.valuation_method,
      render: (r) => (
        <Badge variant="neutral">
          {r.valuation_method === "weighted_average" ? "Weighted Avg" : r.valuation_method}
        </Badge>
      ),
    },
    {
      key: "qty",
      header: "Qty on Hand",
      align: "right",
      sortValue: (r) => Number(r.quantity_on_hand),
      render: (r) => {
        const low = Number(r.quantity_on_hand) <= Number(r.reorder_point);
        return (
          <div className="inline-flex items-center justify-end gap-2">
            <span className="font-mono tabular-nums font-medium text-[var(--text-primary)]">
              {Number(r.quantity_on_hand).toLocaleString()} {r.unit_of_measure}
            </span>
            {low && <Badge variant="warning">Low Stock</Badge>}
          </div>
        );
      },
    },
    {
      key: "unit_cost",
      header: "Avg Cost",
      align: "right",
      sortValue: (r) => Number(r.unit_cost),
      render: (r) => (
        <span className="font-mono tabular-nums text-[var(--text-secondary)]">
          {fmtMoney(r.unit_cost, ccy)}
        </span>
      ),
    },
    {
      key: "total_value",
      header: "Total Value",
      align: "right",
      sortValue: (r) => Number(r.total_value),
      render: (r) => (
        <span className="font-mono tabular-nums font-semibold text-[var(--text-primary)]">
          {fmtMoney(r.total_value, ccy)}
        </span>
      ),
    },
    {
      key: "sale_price",
      header: "Sale Price",
      align: "right",
      sortValue: (r) => Number(r.sale_price),
      render: (r) => (
        <span className="font-mono tabular-nums text-[var(--text-secondary)]">
          {fmtMoney(r.sale_price, ccy)}
        </span>
      ),
    },
    {
      key: "actions",
      header: "",
      align: "right",
      render: (r) =>
        canAdjust ? (
          <Button size="sm" variant="secondary" onClick={() => openMovementForItem(r)}>
            Stock Move
          </Button>
        ) : null,
    },
  ];

  const movementColumns: ColumnDef<InventoryMovement>[] = [
    {
      key: "number",
      header: "Movement #",
      sortValue: (r) => r.movement_number,
      render: (r) => (
        <div>
          <div className="font-mono text-xs font-semibold text-[var(--text-primary)]">
            {r.movement_number}
          </div>
          <div className="text-xs text-[var(--text-muted)]">{r.movement_date}</div>
        </div>
      ),
    },
    {
      key: "item",
      header: "SKU",
      render: (r) => {
        const it = itemNameMap.get(r.item_id);
        return (
          <div>
            <div className="font-mono text-xs text-[var(--text-primary)]">
              {it?.sku ?? r.item_id.slice(0, 8)}
            </div>
            {it && <div className="text-xs text-[var(--text-muted)]">{it.name}</div>}
          </div>
        );
      },
    },
    {
      key: "type",
      header: "Type",
      sortValue: (r) => r.movement_type,
      render: (r) => {
        const inbound = ["purchase_receipt", "adjustment_in", "opening_balance"].includes(
          r.movement_type
        );
        return (
          <Badge variant={inbound ? "success" : "info"}>
            <span className="inline-flex items-center gap-1">
              {inbound ? (
                <ArrowDownRight className="w-3 h-3" />
              ) : (
                <ArrowUpRight className="w-3 h-3" />
              )}
              {r.movement_type}
            </span>
          </Badge>
        );
      },
    },
    {
      key: "qty",
      header: "Qty",
      align: "right",
      sortValue: (r) => Number(r.quantity),
      render: (r) => (
        <span className="font-mono tabular-nums text-[var(--text-primary)]">
          {Number(r.quantity).toLocaleString()}
        </span>
      ),
    },
    {
      key: "cost",
      header: "Total Cost",
      align: "right",
      sortValue: (r) => Number(r.total_cost),
      render: (r) => (
        <span className="font-mono tabular-nums font-medium text-[var(--text-primary)]">
          {fmtMoney(r.total_cost, ccy)}
        </span>
      ),
    },
    {
      key: "after",
      header: "Balance After",
      align: "right",
      render: (r) => (
        <div className="text-right font-mono text-xs tabular-nums">
          <div className="text-[var(--text-primary)]">
            {Number(r.quantity_after).toLocaleString()} units
          </div>
          <div className="text-[var(--text-muted)]">@{fmtMoney(r.avg_cost_after, ccy)}</div>
        </div>
      ),
    },
    {
      key: "ref",
      header: "Reference & GL",
      render: (r) => (
        <div className="text-xs">
          <div className="text-[var(--text-primary)]">{r.reference || r.notes || "—"}</div>
          <div className="text-[var(--text-muted)] font-mono">
            {r.journal_entry_id ? `JE ${r.journal_entry_id.slice(0, 8)}` : "No GL posting"}
          </div>
        </div>
      ),
    },
  ];

  if (!activeOrgId) {
    return (
      <EmptyState
        icon={<Boxes className="w-6 h-6" />}
        title="No organization selected"
        description="Select or create an organization in the top bar to manage perpetual inventory."
      />
    );
  }

  return (
    <div className="space-y-6">
      <PageHeader
        title="Perpetual Inventory & Valuation"
        subtitle={`Tracked SKUs, weighted-average costing, and real-time GL inventory/COGS postings for ${
          activeOrg?.name ?? "selected entity"
        }.`}
        badge={<Badge variant="brand">{ccy}</Badge>}
        actions={
          <>
            <Button
              variant="secondary"
              size="sm"
              icon={<RefreshCw className="w-3.5 h-3.5" />}
              onClick={() => refetchValuation()}
            >
              Refresh
            </Button>
            {canAdjust && items.length > 0 && (
              <Button
                variant="secondary"
                size="sm"
                onClick={() => openMovementForItem()}
              >
                Record Stock Movement
              </Button>
            )}
            {canManage && (
              <Button
                variant="primary"
                size="sm"
                icon={<Plus className="w-4 h-4" />}
                onClick={() => setShowNewItem(true)}
              >
                New SKU
              </Button>
            )}
          </>
        }
      />

      {notice && (
        <Alert
          tone="success"
          action={
            <button type="button" onClick={() => setNotice(null)} className="text-xs underline">
              Dismiss
            </button>
          }
        >
          {notice}
        </Alert>
      )}
      {errorMsg && (
        <Alert
          tone="error"
          action={
            <button type="button" onClick={() => setErrorMsg(null)} className="text-xs underline">
              Dismiss
            </button>
          }
        >
          {errorMsg}
        </Alert>
      )}

      <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
        <StatCard
          label="Tracked SKUs"
          value={valuation?.total_skus ?? 0}
          icon={<Package className="w-4 h-4" />}
          tone="brand"
          hint="Active perpetual items"
        />
        <StatCard
          label="Total Units on Hand"
          value={Number(valuation?.total_units ?? 0).toLocaleString()}
          icon={<Boxes className="w-4 h-4" />}
          hint="Across warehouses"
        />
        <StatCard
          label="Total Inventory Value"
          value={fmtMoney(valuation?.total_valuation, ccy)}
          tone="success"
          hint="Matches GL account 1200"
        />
        <StatCard
          label="Low Stock Alerts"
          value={valuation?.low_stock_count ?? 0}
          icon={<AlertTriangle className="w-4 h-4" />}
          tone={(valuation?.low_stock_count ?? 0) > 0 ? "warning" : "default"}
          hint="At or below reorder point"
        />
      </div>

      <Card>
        <CardHeader
          title="Inventory Subledger"
          subtitle="All stock receipts and sales issues post balanced double-entry journals atomically."
          action={
            <Tabs
              variant="pills"
              active={tab}
              onChange={setTab}
              items={[
                { id: "catalog", label: "SKU Catalog", count: items.length },
                { id: "movements", label: "Stock Movements", count: movements.length },
              ]}
            />
          }
        />
        <CardBody>
          {tab === "catalog" ? (
            <DataTable
              data={items}
              columns={itemColumns}
              rowKey={(r) => r.id}
              loading={valLoading}
              searchPlaceholder="Filter by SKU or item name..."
              searchFilter={(r, q) =>
                r.sku.toLowerCase().includes(q) || r.name.toLowerCase().includes(q)
              }
              emptyTitle="No inventory SKUs configured"
              emptyDescription="Create an inventory item to track perpetual stock and automatic COGS."
            />
          ) : (
            <DataTable
              data={movements}
              columns={movementColumns}
              rowKey={(r) => r.id}
              loading={movLoading}
              searchPlaceholder="Filter by movement #, reference, or type..."
              searchFilter={(r, q) =>
                r.movement_number.toLowerCase().includes(q) ||
                r.movement_type.toLowerCase().includes(q) ||
                (r.reference ?? "").toLowerCase().includes(q)
              }
              emptyTitle="No stock movements recorded"
              emptyDescription="Record a purchase receipt or opening balance to fund inventory value."
            />
          )}
        </CardBody>
      </Card>

      <Modal
        open={showNewItem}
        onClose={() => setShowNewItem(false)}
        title="Create Inventory SKU"
        subtitle="Creates a perpetual item linked to GL Inventory (1200) and COGS (5010)."
        maxWidth="max-w-xl"
        footer={
          <div className="flex justify-end gap-2">
            <Button variant="secondary" onClick={() => setShowNewItem(false)}>
              Cancel
            </Button>
            <Button
              variant="primary"
              loading={createItemMut.isPending}
              disabled={!sku.trim() || !itemName.trim()}
              onClick={() => createItemMut.mutate()}
            >
              Create SKU
            </Button>
          </div>
        }
      >
        <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
          <Field label="SKU Code *">
            <Input value={sku} onChange={(e) => setSku(e.target.value)} placeholder="SKU-HW-001" />
          </Field>
          <Field label="Unit of Measure">
            <Input value={uom} onChange={(e) => setUom(e.target.value)} placeholder="unit" />
          </Field>
          <div className="sm:col-span-2">
            <Field label="Item Name *">
              <Input
                value={itemName}
                onChange={(e) => setItemName(e.target.value)}
                placeholder="Edge Accounting Server"
              />
            </Field>
          </div>
          <Field label={`Sale Price (${ccy})`}>
            <Input
              type="number"
              step="0.01"
              value={salePrice}
              onChange={(e) => setSalePrice(e.target.value)}
            />
          </Field>
          <Field label="Reorder Point">
            <Input
              type="number"
              step="1"
              value={reorderPoint}
              onChange={(e) => setReorderPoint(e.target.value)}
            />
          </Field>
          <div className="sm:col-span-2">
            <Field label="Description">
              <Input
                value={description}
                onChange={(e) => setDescription(e.target.value)}
                placeholder="Optional item specification"
              />
            </Field>
          </div>
        </div>
      </Modal>

      <Modal
        open={showMovementModal}
        onClose={() => setShowMovementModal(false)}
        title="Record Stock Movement"
        subtitle="Updates perpetual quantity, weighted-average unit cost, and posts a GL journal."
        maxWidth="max-w-xl"
        footer={
          <div className="flex justify-end gap-2">
            <Button variant="secondary" onClick={() => setShowMovementModal(false)}>
              Cancel
            </Button>
            <Button
              variant="primary"
              loading={recordMoveMut.isPending}
              disabled={!(moveItemId || items[0]?.id) || !moveQty}
              onClick={() => recordMoveMut.mutate()}
            >
              Post Stock Movement
            </Button>
          </div>
        }
      >
        <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
          <div className="sm:col-span-2">
            <Field label="Inventory SKU *">
              <Select
                value={moveItemId || items[0]?.id || ""}
                onChange={(e) => setMoveItemId(e.target.value)}
              >
                {items.map((it) => (
                  <option key={it.id} value={it.id}>
                    {it.sku} — {it.name} ({it.quantity_on_hand} {it.unit_of_measure})
                  </option>
                ))}
              </Select>
            </Field>
          </div>
          <Field label="Movement Type *">
            <Select value={moveType} onChange={(e) => setMoveType(e.target.value)}>
              <option value="purchase_receipt">Purchase Receipt (DR Inventory / CR Offset)</option>
              <option value="sale_issue">Sale Issue (DR COGS / CR Inventory)</option>
              <option value="opening_balance">Opening Balance</option>
              <option value="adjustment_in">Adjustment In</option>
              <option value="adjustment_out">Adjustment Out</option>
            </Select>
          </Field>
          <Field label="Movement Date *">
            <Input type="date" value={moveDate} onChange={(e) => setMoveDate(e.target.value)} />
          </Field>
          <Field label="Quantity *">
            <Input
              type="number"
              step="0.0001"
              value={moveQty}
              onChange={(e) => setMoveQty(e.target.value)}
            />
          </Field>
          {["purchase_receipt", "adjustment_in", "opening_balance"].includes(moveType) && (
            <Field label={`Unit Cost (${ccy}) *`}>
              <Input
                type="number"
                step="0.0001"
                value={moveUnitCost}
                onChange={(e) => setMoveUnitCost(e.target.value)}
              />
            </Field>
          )}
          <Field label="Reference">
            <Input
              value={moveRef}
              onChange={(e) => setMoveRef(e.target.value)}
              placeholder="PO-1009 / SO-204"
            />
          </Field>
          <div className="sm:col-span-2">
            <Field label="Notes">
              <Input
                value={moveNotes}
                onChange={(e) => setMoveNotes(e.target.value)}
                placeholder="Audit memo for general ledger journal"
              />
            </Field>
          </div>
        </div>
      </Modal>
    </div>
  );
}
