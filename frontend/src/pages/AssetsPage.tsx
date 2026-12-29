import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Building, Calculator, Plus, Trash2 } from "lucide-react";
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
  StatCard,
  statusBadgeVariant,
} from "../components/ui";
import type { FixedAsset, FixedAssetDetail } from "../types/api";

export function AssetsPage() {
  const activeOrgCtx = useOptionalActiveOrg();
  const activeOrg = activeOrgCtx?.activeOrg ?? null;
  const activeOrgId = activeOrgCtx?.activeOrgId ?? null;
  const { hasPermission } = useAuth();
  const queryClient = useQueryClient();

  const [showRegister, setShowRegister] = useState(false);
  const [showDepRun, setShowDepRun] = useState(false);
  const [selectedDetail, setSelectedDetail] = useState<FixedAssetDetail | null>(null);
  const [disposeTarget, setDisposeTarget] = useState<FixedAsset | null>(null);

  const [notice, setNotice] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  // Register form
  const [assetCode, setAssetCode] = useState("");
  const [assetName, setAssetName] = useState("");
  const [category, setCategory] = useState("IT Hardware");
  const [purchaseDate, setPurchaseDate] = useState("2026-12-01");
  const [purchaseCost, setPurchaseCost] = useState("5000.00");
  const [salvageValue, setSalvageValue] = useState("0.00");
  const [lifeMonths, setLifeMonths] = useState("36");
  const [method, setMethod] = useState<"straight_line" | "declining_balance">("straight_line");
  const [fundingAcctId, setFundingAcctId] = useState("");

  // Depreciation run
  const [depDate, setDepDate] = useState("2026-12-31");

  // Disposal
  const [disposalDate, setDisposalDate] = useState("2026-12-31");
  const [proceeds, setProceeds] = useState("0.00");

  const { data: assets, isLoading } = useQuery({
    queryKey: ["fixed-assets", activeOrgId],
    queryFn: () => api.listFixedAssets(activeOrgId!),
    enabled: Boolean(activeOrgId) && hasPermission("asset:read"),
  });

  const { data: assetsSummary } = useQuery({
    queryKey: ["fixed-assets-summary", activeOrgId],
    queryFn: () => api.getFixedAssetsSummary(activeOrgId!),
    enabled: Boolean(activeOrgId) && hasPermission("asset:read"),
  });

  const { data: accounts } = useQuery({
    queryKey: ["accounts", activeOrgId],
    queryFn: () => api.listAccounts(activeOrgId!, { per_page: 200 }),
    enabled: Boolean(activeOrgId),
  });

  const assetFundingAccounts = (accounts?.items ?? []).filter(
    (a) => a.is_active && (a.account_type === "assets" || a.account_type === "liabilities")
  );

  const invalidate = () => {
    queryClient.invalidateQueries({ queryKey: ["fixed-assets", activeOrgId] });
    queryClient.invalidateQueries({ queryKey: ["fixed-assets-summary", activeOrgId] });
    queryClient.invalidateQueries({ queryKey: ["journals", activeOrgId] });
    queryClient.invalidateQueries({ queryKey: ["trial-balance", activeOrgId] });
  };

  const registerMut = useMutation({
    mutationFn: () =>
      api.registerFixedAsset(activeOrgId!, {
        asset_code: assetCode.trim(),
        name: assetName.trim(),
        category: category.trim(),
        purchase_date: purchaseDate,
        purchase_cost: purchaseCost,
        salvage_value: salvageValue || "0",
        useful_life_months: Number(lifeMonths) || 36,
        depreciation_method: method,
        acquisition_offset_account_id: fundingAcctId || undefined,
      }),
    onSuccess: (res) => {
      invalidate();
      setShowRegister(false);
      setAssetCode("");
      setAssetName("");
      setNotice(`Registered fixed asset ${res.asset.asset_code} (${res.asset.name}).`);
      setErrorMsg(null);
    },
    onError: (err) =>
      setErrorMsg(err instanceof ApiError ? err.message : "Failed to register fixed asset"),
  });

  const runDepMut = useMutation({
    mutationFn: () => api.runDepreciation(activeOrgId!, depDate),
    onSuccess: (res) => {
      invalidate();
      setShowDepRun(false);
      setNotice(
        `Posted monthly depreciation on ${res.depreciation_date}: ${res.processed_count} asset(s), total ${res.total_depreciation} ${activeOrg?.functional_currency ?? ""}.`
      );
      setErrorMsg(null);
    },
    onError: (err) =>
      setErrorMsg(err instanceof ApiError ? err.message : "Failed to run depreciation"),
  });

  const disposeMut = useMutation({
    mutationFn: () =>
      api.disposeFixedAsset(activeOrgId!, disposeTarget!.id, {
        disposal_date: disposalDate,
        proceeds: proceeds || "0",
      }),
    onSuccess: (res) => {
      invalidate();
      setDisposeTarget(null);
      setNotice(`Asset ${res.asset.asset_code} disposed and derecognition journal posted.`);
      setErrorMsg(null);
    },
    onError: (err) =>
      setErrorMsg(err instanceof ApiError ? err.message : "Failed to dispose fixed asset"),
  });

  const inspectAsset = async (id: string) => {
    if (!activeOrgId) return;
    const d = await api.getFixedAsset(activeOrgId, id);
    setSelectedDetail(d);
  };

  if (!activeOrgId) {
    return (
      <Card>
        <CardBody className="text-sm text-[var(--text-muted)]">
          Select or create an active company to manage Fixed Assets & Depreciation.
        </CardBody>
      </Card>
    );
  }

  return (
    <div className="space-y-6 animate-fade-up">
      <PageHeader
        title="Fixed Assets & Depreciation"
        subtitle={`${activeOrg?.name ?? ""} (${
          activeOrg?.functional_currency ?? "USD"
        }) — Capital asset register, straight-line & declining-balance depreciation, and disposals`}
        actions={
          hasPermission("asset:manage") && (
            <div className="flex flex-wrap gap-2">
              <Button
                variant="outline"
                size="sm"
                icon={<Calculator className="w-3.5 h-3.5" />}
                onClick={() => setShowDepRun(true)}
              >
                Run Depreciation
              </Button>
              <Button
                size="sm"
                icon={<Plus className="w-3.5 h-3.5" />}
                onClick={() => setShowRegister(true)}
              >
                Register Asset
              </Button>
            </div>
          )
        }
      />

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

      <div className="grid grid-cols-2 md:grid-cols-4 gap-3">
        <StatCard
          label="Registered Assets"
          value={`${assetsSummary?.total_assets_count ?? (assets ?? []).length}`}
        />
        <StatCard
          label="Gross Capital Cost"
          value={`${Number(assetsSummary?.total_purchase_cost ?? 0).toFixed(2)} ${activeOrg?.functional_currency ?? ""}`}
        />
        <StatCard
          label="Accumulated Depr."
          tone="warning"
          value={`${Number(assetsSummary?.total_accumulated_depreciation ?? 0).toFixed(2)} ${activeOrg?.functional_currency ?? ""}`}
        />
        <StatCard
          label="Net Book Value (NBV)"
          tone="success"
          value={`${Number(assetsSummary?.total_net_book_value ?? 0).toFixed(2)} ${activeOrg?.functional_currency ?? ""}`}
        />
      </div>

      <Card>
        <CardHeader
          title="Asset Register"
          icon={<Building className="w-4 h-4" />}
          subtitle="Click any asset to view its posted depreciation entries and GL links"
        />
        <CardBody>
          <DataTable<FixedAsset>
            loading={isLoading}
            data={assets ?? []}
            rowKey={(a) => a.id}
            onRowClick={(a) => inspectAsset(a.id)}
            emptyTitle="No fixed assets registered"
            emptyDescription="Register capital equipment, hardware, vehicles, or leasehold improvements to automate monthly depreciation."
            columns={[
              {
                key: "code",
                header: "Code",
                render: (a) => <span className="font-mono font-semibold">{a.asset_code}</span>,
              },
              { key: "name", header: "Asset Name", render: (a) => a.name },
              { key: "cat", header: "Category", render: (a) => a.category },
              { key: "method", header: "Method", render: (a) => a.depreciation_method },
              {
                key: "cost",
                header: "Cost",
                align: "right",
                render: (a) => <span className="font-mono">{a.purchase_cost}</span>,
              },
              {
                key: "accum",
                header: "Accum. Depr.",
                align: "right",
                render: (a) => <span className="font-mono">{a.accumulated_depreciation}</span>,
              },
              {
                key: "nbv",
                header: "Net Book Value",
                align: "right",
                render: (a) => <span className="font-mono font-semibold">{a.net_book_value}</span>,
              },
              {
                key: "status",
                header: "Status",
                render: (a) => <Badge variant={statusBadgeVariant(a.status)}>{a.status}</Badge>,
              },
              {
                key: "actions",
                header: "",
                align: "right",
                render: (a) =>
                  a.status !== "disposed" && hasPermission("asset:manage") ? (
                    <Button
                      size="sm"
                      variant="ghost"
                      icon={<Trash2 className="w-3.5 h-3.5 text-rose-500" />}
                      onClick={(e) => {
                        e.stopPropagation();
                        setDisposeTarget(a);
                        setProceeds(a.net_book_value);
                      }}
                    >
                      Dispose
                    </Button>
                  ) : null,
              },
            ]}
          />
        </CardBody>
      </Card>

      <Modal open={showRegister} onClose={() => setShowRegister(false)} title="Register Fixed Asset" maxWidth="max-w-2xl">
        <div className="space-y-4">
          <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
            <Field label="Asset Code">
              <Input value={assetCode} onChange={(e) => setAssetCode(e.target.value)} placeholder="FA-2026-02" />
            </Field>
            <Field label="Asset Name" className="md:col-span-2">
              <Input value={assetName} onChange={(e) => setAssetName(e.target.value)} placeholder="CNC Machine / Server Rack" />
            </Field>
          </div>
          <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
            <Field label="Category">
              <Input value={category} onChange={(e) => setCategory(e.target.value)} />
            </Field>
            <Field label="Purchase Date">
              <Input type="date" value={purchaseDate} onChange={(e) => setPurchaseDate(e.target.value)} />
            </Field>
            <Field label="Useful Life (Months)">
              <Input type="number" value={lifeMonths} onChange={(e) => setLifeMonths(e.target.value)} />
            </Field>
          </div>
          <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
            <Field label="Purchase Cost">
              <Input type="number" step="0.01" value={purchaseCost} onChange={(e) => setPurchaseCost(e.target.value)} />
            </Field>
            <Field label="Salvage Value">
              <Input type="number" step="0.01" value={salvageValue} onChange={(e) => setSalvageValue(e.target.value)} />
            </Field>
            <Field label="Depreciation Method">
              <Select value={method} onChange={(e) => setMethod(e.target.value as any)}>
                <option value="straight_line">Straight Line</option>
                <option value="declining_balance">Declining Balance (200%)</option>
              </Select>
            </Field>
          </div>
          <Field label="Capitalization Funding Account (optional, posts DR Asset / CR Funding)">
            <Select value={fundingAcctId} onChange={(e) => setFundingAcctId(e.target.value)}>
              <option value="">Register Only (Already Capitalized via Bill)</option>
              {assetFundingAccounts.map((a) => (
                <option key={a.id} value={a.id}>
                  {a.code} — {a.name}
                </option>
              ))}
            </Select>
          </Field>
          <div className="flex justify-end gap-2 pt-2 border-t border-[var(--border-subtle)]">
            <Button variant="ghost" onClick={() => setShowRegister(false)}>Cancel</Button>
            <Button
              onClick={() => registerMut.mutate()}
              loading={registerMut.isPending}
              disabled={!assetCode.trim() || !assetName.trim()}
            >
              Register Asset
            </Button>
          </div>
        </div>
      </Modal>

      <Modal open={showDepRun} onClose={() => setShowDepRun(false)} title="Run Monthly Depreciation">
        <div className="space-y-4">
          <p className="text-sm text-[var(--text-secondary)]">
            Calculates one monthly installment for every active asset placed in service on or before the cutoff date and posts balanced `DR Depreciation Expense / CR Accumulated Depreciation` journal entries.
          </p>
          <Field label="Depreciation Posting Date">
            <Input type="date" value={depDate} onChange={(e) => setDepDate(e.target.value)} />
          </Field>
          <div className="flex justify-end gap-2">
            <Button variant="ghost" onClick={() => setShowDepRun(false)}>Cancel</Button>
            <Button onClick={() => runDepMut.mutate()} loading={runDepMut.isPending}>
              Post Depreciation Batch
            </Button>
          </div>
        </div>
      </Modal>

      <Modal
        open={Boolean(disposeTarget)}
        onClose={() => setDisposeTarget(null)}
        title={`Dispose Asset ${disposeTarget?.asset_code ?? ""}`}
      >
        <div className="space-y-4">
          <Field label="Disposal Date">
            <Input type="date" value={disposalDate} onChange={(e) => setDisposalDate(e.target.value)} />
          </Field>
          <Field label="Sale / Disposal Proceeds">
            <Input type="number" step="0.01" value={proceeds} onChange={(e) => setProceeds(e.target.value)} />
          </Field>
          <div className="flex justify-end gap-2">
            <Button variant="ghost" onClick={() => setDisposeTarget(null)}>Cancel</Button>
            <Button variant="danger" onClick={() => disposeMut.mutate()} loading={disposeMut.isPending}>
              Dispose & Post Gain/Loss
            </Button>
          </div>
        </div>
      </Modal>

      <Modal
        open={Boolean(selectedDetail)}
        onClose={() => setSelectedDetail(null)}
        title={selectedDetail ? `${selectedDetail.asset.asset_code} — ${selectedDetail.asset.name}` : ""}
        maxWidth="max-w-2xl"
      >
        {selectedDetail && (
          <div className="space-y-4">
            <div className="grid grid-cols-3 gap-3 text-xs bg-slate-50 dark:bg-white/[0.03] p-3 rounded-lg">
              <div>
                <div className="text-[var(--text-muted)]">Purchase Cost</div>
                <div className="font-mono font-semibold">{selectedDetail.asset.purchase_cost}</div>
              </div>
              <div>
                <div className="text-[var(--text-muted)]">Accumulated Depr.</div>
                <div className="font-mono font-semibold">{selectedDetail.asset.accumulated_depreciation}</div>
              </div>
              <div>
                <div className="text-[var(--text-muted)]">Net Book Value</div>
                <div className="font-mono font-semibold">{selectedDetail.asset.net_book_value}</div>
              </div>
            </div>
            <DataTable
              data={selectedDetail.depreciation_entries}
              rowKey={(e) => e.id}
              hideToolbar
              emptyTitle="No depreciation runs posted yet"
              columns={[
                { key: "date", header: "Date", render: (e) => e.depreciation_date },
                { key: "amt", header: "Amount", align: "right", render: (e) => <span className="font-mono">{e.amount}</span> },
                { key: "accum", header: "Accum. After", align: "right", render: (e) => <span className="font-mono">{e.accumulated_after}</span> },
                { key: "nbv", header: "Book Value After", align: "right", render: (e) => <span className="font-mono">{e.book_value_after}</span> },
              ]}
            />
          </div>
        )}
      </Modal>
    </div>
  );
}
export default AssetsPage;
