import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Play, Plus, Repeat, Sparkles, Trash2, Wand2 } from "lucide-react";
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
import type { BankRule, RecurringTemplate } from "../types/api";

export function BankRulesPanel({
  orgId,
  selectedBankId,
}: {
  orgId: string;
  selectedBankId: string;
}) {
  const { hasPermission } = useAuth();
  const queryClient = useQueryClient();
  const [showCreate, setShowCreate] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const [name, setName] = useState("");
  const [direction, setDirection] = useState<"any" | "inflow" | "outflow">("outflow");
  const [matchField, setMatchField] = useState<"description" | "reference" | "any">("description");
  const [matchOp, setMatchOp] = useState<"contains" | "equals" | "starts_with">("contains");
  const [matchValue, setMatchValue] = useState("");
  const [targetAccountId, setTargetAccountId] = useState("");

  const { data: rules, isLoading } = useQuery({
    queryKey: ["bank-rules", orgId],
    queryFn: () => api.listBankRules(orgId),
    enabled: Boolean(orgId) && hasPermission("bank_rule:read"),
  });

  const { data: accounts } = useQuery({
    queryKey: ["accounts", orgId],
    queryFn: () => api.listAccounts(orgId, { per_page: 200 }),
    enabled: Boolean(orgId),
  });

  const catAccounts = (accounts?.items ?? []).filter((a) => a.is_active);
  const defaultAcctId = catAccounts.find((a) => a.code === "6030")?.id ?? catAccounts[0]?.id ?? "";

  const invalidate = () => {
    queryClient.invalidateQueries({ queryKey: ["bank-rules", orgId] });
    queryClient.invalidateQueries({ queryKey: ["bank-transactions", orgId] });
    queryClient.invalidateQueries({ queryKey: ["bank-reconciliations", orgId] });
    queryClient.invalidateQueries({ queryKey: ["bank-recon-detail", orgId] });
    queryClient.invalidateQueries({ queryKey: ["journals", orgId] });
  };

  const createMut = useMutation({
    mutationFn: () =>
      api.createBankRule(orgId, {
        name: name.trim(),
        direction,
        match_field: matchField,
        match_operator: matchOp,
        match_value: matchValue.trim(),
        target_account_id: targetAccountId || defaultAcctId,
      }),
    onSuccess: (r) => {
      invalidate();
      setShowCreate(false);
      setName("");
      setMatchValue("");
      setNotice(`Bank rule '${r.name}' saved.`);
      setErrorMsg(null);
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Failed to create rule"),
  });

  const applyMut = useMutation({
    mutationFn: () => api.applyBankRules(orgId, selectedBankId),
    onSuccess: (res) => {
      invalidate();
      setNotice(`Applied bank rules: ${res.matched_count} transaction(s) categorized & posted.`);
      setErrorMsg(null);
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Failed to apply rules"),
  });

  const deleteMut = useMutation({
    mutationFn: (id: string) => api.deleteBankRule(orgId, id),
    onSuccess: () => invalidate(),
  });

  if (!hasPermission("bank_rule:read")) return null;

  return (
    <div className="space-y-3">
      {notice && (
        <Alert tone="success" action={<Button size="sm" variant="ghost" onClick={() => setNotice(null)}>Dismiss</Button>}>
          {notice}
        </Alert>
      )}
      {errorMsg && (
        <Alert tone="error" action={<Button size="sm" variant="ghost" onClick={() => setErrorMsg(null)}>Dismiss</Button>}>
          {errorMsg}
        </Alert>
      )}

      <Card>
        <CardHeader
          title="Automated Bank Categorization Rules"
          subtitle="Automatically match statement descriptions, post balanced GL journals, and classify imported feeds"
          icon={<Wand2 className="w-4 h-4" />}
          action={
            hasPermission("bank_rule:manage") && (
              <div className="flex items-center gap-2">
                {selectedBankId && (
                  <Button
                    size="sm"
                    variant="outline"
                    icon={<Sparkles className="w-3.5 h-3.5" />}
                    loading={applyMut.isPending}
                    onClick={() => applyMut.mutate()}
                  >
                    Run Bank Rules
                  </Button>
                )}
                <Button size="sm" icon={<Plus className="w-3.5 h-3.5" />} onClick={() => setShowCreate(true)}>
                  New Rule
                </Button>
              </div>
            )
          }
        />
        <CardBody>
          <DataTable<BankRule>
            loading={isLoading}
            data={rules ?? []}
            rowKey={(r) => r.id}
            emptyTitle="No automated bank rules configured"
            emptyDescription="Create a rule like 'STRIPE FEE -> 6900 Finance Charges' to categorize statement imports automatically."
            columns={[
              { key: "name", header: "Rule Name", render: (r) => <span className="font-medium">{r.name}</span> },
              {
                key: "condition",
                header: "Condition",
                render: (r) => (
                  <span className="font-mono text-xs text-[var(--text-muted)]">
                    [{r.direction}] {r.match_field} {r.match_operator} "{r.match_value}"
                  </span>
                ),
              },
              {
                key: "account",
                header: "Target Account",
                render: (r) => `${r.target_account_code} — ${r.target_account_name}`,
              },
              {
                key: "count",
                header: "Matched",
                align: "right",
                render: (r) => <span className="font-mono">{r.applied_count}</span>,
              },
              {
                key: "actions",
                header: "",
                align: "right",
                render: (r) =>
                  hasPermission("bank_rule:manage") ? (
                    <Button size="sm" variant="ghost" icon={<Trash2 className="w-3.5 h-3.5 text-rose-500" />} onClick={() => deleteMut.mutate(r.id)} />
                  ) : null,
              },
            ]}
          />
        </CardBody>
      </Card>

      <Modal open={showCreate} onClose={() => setShowCreate(false)} title="Create Bank Categorization Rule" maxWidth="max-w-2xl">
        <div className="space-y-4">
          <Field label="Rule Name">
            <Input value={name} onChange={(e) => setName(e.target.value)} placeholder="e.g., AWS Hosting Auto-Category" />
          </Field>
          <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
            <Field label="Direction">
              <Select value={direction} onChange={(e) => setDirection(e.target.value as any)}>
                <option value="outflow">Money Out (Outflow)</option>
                <option value="inflow">Money In (Inflow)</option>
                <option value="any">Any</option>
              </Select>
            </Field>
            <Field label="Field">
              <Select value={matchField} onChange={(e) => setMatchField(e.target.value as any)}>
                <option value="description">Description</option>
                <option value="reference">Reference</option>
                <option value="any">Description or Reference</option>
              </Select>
            </Field>
            <Field label="Operator">
              <Select value={matchOp} onChange={(e) => setMatchOp(e.target.value as any)}>
                <option value="contains">Contains</option>
                <option value="starts_with">Starts With</option>
                <option value="equals">Equals</option>
              </Select>
            </Field>
          </div>
          <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
            <Field label="Match Text">
              <Input value={matchValue} onChange={(e) => setMatchValue(e.target.value)} placeholder="AMAZON WEB SERVICES" />
            </Field>
            <Field label="Category GL Account">
              <Select value={targetAccountId || defaultAcctId} onChange={(e) => setTargetAccountId(e.target.value)}>
                {catAccounts.map((a) => (
                  <option key={a.id} value={a.id}>{a.code} — {a.name}</option>
                ))}
              </Select>
            </Field>
          </div>
          <div className="flex justify-end gap-2 pt-2 border-t border-[var(--border-subtle)]">
            <Button variant="ghost" onClick={() => setShowCreate(false)}>Cancel</Button>
            <Button onClick={() => createMut.mutate()} loading={createMut.isPending} disabled={!name.trim() || !matchValue.trim()}>
              Save Bank Rule
            </Button>
          </div>
        </div>
      </Modal>
    </div>
  );
}

export function RecurringTemplatesPanel({
  orgId,
  templateType,
}: {
  orgId: string;
  templateType: "invoice" | "bill";
}) {
  const { hasPermission } = useAuth();
  const queryClient = useQueryClient();
  const isInvoice = templateType === "invoice";

  const [showCreate, setShowCreate] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const [name, setName] = useState("");
  const [partyId, setPartyId] = useState("");
  const [frequency, setFrequency] = useState<"weekly" | "biweekly" | "monthly" | "quarterly" | "yearly">("monthly");
  const [startDate, setStartDate] = useState("2026-12-01");
  const [autoApprove, setAutoApprove] = useState(true);
  const [lineDesc, setLineDesc] = useState("");
  const [linePrice, setLinePrice] = useState("500.00");
  const [accountId, setAccountId] = useState("");

  const { data: templates, isLoading } = useQuery({
    queryKey: ["recurring-templates", orgId, templateType],
    queryFn: () => api.listRecurringTemplates(orgId, templateType),
    enabled: Boolean(orgId) && hasPermission("recurring:read"),
  });

  const { data: customers } = useQuery({
    queryKey: ["customers", orgId],
    queryFn: () => api.listCustomers(orgId, { is_active: true }),
    enabled: Boolean(orgId) && isInvoice && hasPermission("customer:read"),
  });

  const { data: suppliers } = useQuery({
    queryKey: ["suppliers", orgId],
    queryFn: () => api.listSuppliers(orgId, { is_active: true }),
    enabled: Boolean(orgId) && !isInvoice && hasPermission("supplier:read"),
  });

  const { data: accounts } = useQuery({
    queryKey: ["accounts", orgId],
    queryFn: () => api.listAccounts(orgId, { per_page: 200 }),
    enabled: Boolean(orgId),
  });

  const eligibleAccounts = (accounts?.items ?? []).filter((a) =>
    isInvoice
      ? a.is_active && (a.account_type === "revenue" || a.account_type === "other_income")
      : a.is_active && (a.account_type === "expenses" || a.account_type === "cost_of_goods_sold")
  );
  const defaultAcctId = eligibleAccounts[0]?.id ?? "";

  const invalidate = () => {
    queryClient.invalidateQueries({ queryKey: ["recurring-templates", orgId] });
    queryClient.invalidateQueries({ queryKey: ["invoices", orgId] });
    queryClient.invalidateQueries({ queryKey: ["bills", orgId] });
  };

  const createMut = useMutation({
    mutationFn: () =>
      api.createRecurringTemplate(orgId, {
        name: name.trim(),
        template_type: templateType,
        customer_id: isInvoice ? partyId : undefined,
        supplier_id: !isInvoice ? partyId : undefined,
        frequency,
        start_date: startDate,
        auto_approve: autoApprove,
        lines: [
          {
            description: lineDesc.trim(),
            quantity: "1",
            unit_price: linePrice,
            tax_rate: "0",
            account_id: accountId || defaultAcctId,
          },
        ],
      }),
    onSuccess: (t) => {
      invalidate();
      setShowCreate(false);
      setName("");
      setLineDesc("");
      setNotice(`Recurring schedule '${t.name}' created.`);
      setErrorMsg(null);
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Failed to create schedule"),
  });

  const runDueMut = useMutation({
    mutationFn: () => api.runDueRecurringTemplates(orgId, "2026-12-31"),
    onSuccess: (res) => {
      invalidate();
      setNotice(`Executed due recurring schedules: ${res.generated_count} document(s) generated.`);
      setErrorMsg(null);
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Run due failed"),
  });

  const toggleMut = useMutation({
    mutationFn: ({ id, active }: { id: string; active: boolean }) =>
      api.toggleRecurringTemplate(orgId, id, active),
    onSuccess: () => invalidate(),
  });

  return (
    <div className="space-y-4">
      {notice && (
        <Alert tone="success" action={<Button size="sm" variant="ghost" onClick={() => setNotice(null)}>Dismiss</Button>}>
          {notice}
        </Alert>
      )}
      {errorMsg && (
        <Alert tone="error" action={<Button size="sm" variant="ghost" onClick={() => setErrorMsg(null)}>Dismiss</Button>}>
          {errorMsg}
        </Alert>
      )}

      <Card>
        <CardHeader
          title={isInvoice ? "Recurring Customer Invoices" : "Recurring Supplier Bills"}
          subtitle="Schedule automated weekly, monthly, quarterly, or annual billing runs"
          icon={<Repeat className="w-4 h-4" />}
          action={
            hasPermission("recurring:manage") && (
              <div className="flex items-center gap-2">
                <Button size="sm" variant="outline" icon={<Play className="w-3.5 h-3.5" />} loading={runDueMut.isPending} onClick={() => runDueMut.mutate()}>
                  Run Due Now
                </Button>
                <Button
                  size="sm"
                  icon={<Plus className="w-3.5 h-3.5" />}
                  onClick={() => {
                    const first = isInvoice ? customers?.items?.[0]?.id : suppliers?.items?.[0]?.id;
                    if (!partyId && first) setPartyId(first);
                    setShowCreate(true);
                  }}
                >
                  New Schedule
                </Button>
              </div>
            )
          }
        />
        <CardBody>
          <DataTable<RecurringTemplate>
            loading={isLoading}
            data={templates ?? []}
            rowKey={(t) => t.id}
            emptyTitle={`No recurring ${isInvoice ? "invoices" : "bills"} yet`}
            emptyDescription="Set up a recurring schedule for retainers, SaaS subscriptions, rent, or utility contracts."
            columns={[
              { key: "name", header: "Schedule Name", render: (t) => <span className="font-medium">{t.name}</span> },
              { key: "party", header: isInvoice ? "Customer" : "Supplier", render: (t) => t.party_name },
              { key: "freq", header: "Frequency", render: (t) => <Badge variant="neutral">{t.frequency}</Badge> },
              { key: "next", header: "Next Run", render: (t) => <span className="font-mono text-xs">{t.next_run_date}</span> },
              { key: "runs", header: "Runs", align: "right", render: (t) => <span className="font-mono">{t.runs_count}</span> },
              {
                key: "status",
                header: "State",
                render: (t) => <Badge variant={t.is_active ? "success" : "neutral"}>{t.is_active ? "Active" : "Paused"}</Badge>,
              },
              {
                key: "actions",
                header: "Controls",
                align: "right",
                render: (t) =>
                  hasPermission("recurring:manage") ? (
                    <Button size="sm" variant="outline" onClick={() => toggleMut.mutate({ id: t.id, active: !t.is_active })}>
                      {t.is_active ? "Pause" : "Resume"}
                    </Button>
                  ) : null,
              },
            ]}
          />
        </CardBody>
      </Card>

      <Modal open={showCreate} onClose={() => setShowCreate(false)} title={`New Recurring ${isInvoice ? "Invoice" : "Bill"}`} maxWidth="max-w-2xl">
        <div className="space-y-4">
          <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
            <Field label="Schedule Name">
              <Input value={name} onChange={(e) => setName(e.target.value)} placeholder="Monthly SaaS Retainer" />
            </Field>
            <Field label={isInvoice ? "Customer" : "Supplier"}>
              <Select value={partyId} onChange={(e) => setPartyId(e.target.value)}>
                <option value="">Select...</option>
                {(isInvoice ? customers?.items ?? [] : suppliers?.items ?? []).map((p) => (
                  <option key={p.id} value={p.id}>{p.name} ({p.code})</option>
                ))}
              </Select>
            </Field>
          </div>
          <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
            <Field label="Frequency">
              <Select value={frequency} onChange={(e) => setFrequency(e.target.value as any)}>
                <option value="weekly">Weekly</option>
                <option value="biweekly">Biweekly</option>
                <option value="monthly">Monthly</option>
                <option value="quarterly">Quarterly</option>
                <option value="yearly">Yearly</option>
              </Select>
            </Field>
            <Field label="Start Date">
              <Input type="date" value={startDate} onChange={(e) => setStartDate(e.target.value)} />
            </Field>
            <Field label="GL Account">
              <Select value={accountId || defaultAcctId} onChange={(e) => setAccountId(e.target.value)}>
                {eligibleAccounts.map((a) => (
                  <option key={a.id} value={a.id}>{a.code} — {a.name}</option>
                ))}
              </Select>
            </Field>
          </div>
          <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
            <Field label="Line Description" className="md:col-span-2">
              <Input value={lineDesc} onChange={(e) => setLineDesc(e.target.value)} placeholder="Recurring retainer service" />
            </Field>
            <Field label="Amount">
              <Input type="number" step="0.01" value={linePrice} onChange={(e) => setLinePrice(e.target.value)} />
            </Field>
          </div>
          <label className="flex items-center gap-2 text-sm text-[var(--text-secondary)]">
            <input type="checkbox" checked={autoApprove} onChange={(e) => setAutoApprove(e.target.checked)} />
            Auto-approve & post journal immediately when generated
          </label>
          <div className="flex justify-end gap-2 pt-2 border-t border-[var(--border-subtle)]">
            <Button variant="ghost" onClick={() => setShowCreate(false)}>Cancel</Button>
            <Button onClick={() => createMut.mutate()} loading={createMut.isPending} disabled={!name.trim() || !partyId || !lineDesc.trim()}>
              Save Schedule
            </Button>
          </div>
        </div>
      </Modal>
    </div>
  );
}
