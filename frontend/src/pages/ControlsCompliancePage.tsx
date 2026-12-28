import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  BellRing,
  FileSpreadsheet,
  KeyRound,
  Lock,
  Play,
  Plus,
  ShieldAlert,
  Tag,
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
  Gstr2bReconciliation,
  IndiaEInvoiceRecord,
  ModuleLock,
  PortalTokenRecord,
  ReportingTagWithValues,
  ScheduledReport,
  TagPnlSummaryRow,
  TdsDeduction,
  WorkflowRule,
} from "../types/api";

export function ControlsCompliancePage() {
  const activeOrgCtx = useOptionalActiveOrg();
  const activeOrg = activeOrgCtx?.activeOrg ?? null;
  const activeOrgId = activeOrgCtx?.activeOrgId ?? null;
  const { hasPermission } = useAuth();
  const queryClient = useQueryClient();

  const [tab, setTab] = useState<"tags" | "locks" | "workflows" | "portals" | "india">("tags");
  const [notice, setNotice] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const { data: tags } = useQuery({
    queryKey: ["reporting-tags", activeOrgId],
    queryFn: () => api.listReportingTags(activeOrgId!),
    enabled: Boolean(activeOrgId) && tab === "tags" && hasPermission("tag:read"),
  });
  const { data: tagPnl } = useQuery({
    queryKey: ["tag-pnl", activeOrgId],
    queryFn: () => api.getTagPnlSummary(activeOrgId!),
    enabled: Boolean(activeOrgId) && tab === "tags" && hasPermission("report:read"),
  });
  const { data: locks } = useQuery({
    queryKey: ["module-locks", activeOrgId],
    queryFn: () => api.listModuleLocks(activeOrgId!),
    enabled: Boolean(activeOrgId) && tab === "locks",
  });
  const { data: workflows } = useQuery({
    queryKey: ["workflows", activeOrgId],
    queryFn: () => api.listWorkflowRules(activeOrgId!),
    enabled: Boolean(activeOrgId) && tab === "workflows" && hasPermission("workflow:read"),
  });
  const { data: scheduled } = useQuery({
    queryKey: ["scheduled-reports", activeOrgId],
    queryFn: () => api.listScheduledReports(activeOrgId!),
    enabled: Boolean(activeOrgId) && tab === "workflows" && hasPermission("workflow:read"),
  });
  const { data: portals } = useQuery({
    queryKey: ["portals", activeOrgId],
    queryFn: () => api.listPortalTokens(activeOrgId!),
    enabled: Boolean(activeOrgId) && tab === "portals" && hasPermission("portal:manage"),
  });
  const { data: customers } = useQuery({
    queryKey: ["customers", activeOrgId],
    queryFn: () => api.listCustomers(activeOrgId!, { is_active: true }),
    enabled: Boolean(activeOrgId) && tab === "portals",
  });
  const { data: suppliers } = useQuery({
    queryKey: ["suppliers", activeOrgId],
    queryFn: () => api.listSuppliers(activeOrgId!, { is_active: true }),
    enabled: Boolean(activeOrgId) && (tab === "portals" || tab === "india"),
  });
  const { data: invoices } = useQuery({
    queryKey: ["invoices", activeOrgId],
    queryFn: () => api.listInvoices(activeOrgId!, {}),
    enabled: Boolean(activeOrgId) && tab === "india",
  });
  const { data: tdsList } = useQuery({
    queryKey: ["india-tds", activeOrgId],
    queryFn: () => api.listTdsDeductions(activeOrgId!),
    enabled: Boolean(activeOrgId) && tab === "india",
  });
  const { data: gstr2b } = useQuery({
    queryKey: ["india-gstr2b", activeOrgId],
    queryFn: () => api.listGstr2b(activeOrgId!),
    enabled: Boolean(activeOrgId) && tab === "india",
  });
  const { data: einvoices } = useQuery({
    queryKey: ["india-einvoices", activeOrgId],
    queryFn: () => api.listEInvoices(activeOrgId!),
    enabled: Boolean(activeOrgId) && tab === "india",
  });

  // Form states
  const [showTagModal, setShowTagModal] = useState(false);
  const [tagName, setTagName] = useState("");
  const [tagValCode, setTagValCode] = useState("ENG");
  const [tagValLabel, setTagValLabel] = useState("Engineering");

  const [lockModule, setLockModule] = useState("sales");
  const [lockDate, setLockDate] = useState("2026-06-30");
  const [lockReason, setLockReason] = useState("Mid-year statutory review");

  const [wfName, setWfName] = useState("");
  const [wfTrigger, setWfTrigger] = useState("invoice_overdue_reminder");
  const [wfThreshold, setWfThreshold] = useState("5000");

  const [schedName, setSchedName] = useState("Monthly Executive P&L");
  const [schedEmail, setSchedEmail] = useState("cfo@apexglobal.io");

  const [portalType, setPortalType] = useState<"customer" | "vendor">("customer");
  const [portalPartyId, setPortalPartyId] = useState("");
  const [newPortalSecret, setNewPortalSecret] = useState<string | null>(null);

  const [tdsSection, setTdsSection] = useState("194J");
  const [tdsSupplierId, setTdsSupplierId] = useState("");
  const [tdsGross, setTdsGross] = useState("10000");
  const [tdsRate, setTdsRate] = useState("10");
  const [einvInvoiceId, setEinvInvoiceId] = useState("");

  const createTagMut = useMutation({
    mutationFn: () =>
      api.createReportingTag(activeOrgId!, {
        name: tagName,
        initial_values: [{ code: tagValCode, label: tagValLabel }],
      }),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ["reporting-tags", activeOrgId] });
      queryClient.invalidateQueries({ queryKey: ["tag-pnl", activeOrgId] });
      setShowTagModal(false);
      setNotice("Reporting tag and initial cost center created.");
    },
    onError: (e) => setErrorMsg(e instanceof ApiError ? e.message : "Failed to create tag"),
  });

  const lockMut = useMutation({
    mutationFn: (isLocked: boolean) =>
      api.setModuleLock(activeOrgId!, {
        module_name: lockModule,
        lock_before_date: lockDate,
        is_locked: isLocked,
        reason: lockReason,
      }),
    onSuccess: (res) => {
      queryClient.invalidateQueries({ queryKey: ["module-locks", activeOrgId] });
      setNotice(`Module '${res.module_name}' ${res.is_locked ? `locked through ${res.lock_before_date}` : "unlocked"}.`);
    },
    onError: (e) => setErrorMsg(e instanceof ApiError ? e.message : "Failed to update lock"),
  });

  const createWfMut = useMutation({
    mutationFn: () =>
      api.createWorkflowRule(activeOrgId!, {
        name: wfName || "Overdue Payment Reminder",
        trigger_event: wfTrigger,
        threshold_amount: wfTrigger === "bill_over_threshold" ? wfThreshold : undefined,
        action_type: wfTrigger === "bill_over_threshold" ? "flag_approval" : "send_reminder_log",
      }),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ["workflows", activeOrgId] });
      setWfName("");
      setNotice("Workflow rule created.");
    },
    onError: (e) => setErrorMsg(e instanceof ApiError ? e.message : "Failed to create rule"),
  });

  const createPortalMut = useMutation({
    mutationFn: () =>
      api.createPortalToken(activeOrgId!, {
        portal_type: portalType,
        customer_id: portalType === "customer" ? portalPartyId : undefined,
        supplier_id: portalType === "vendor" ? portalPartyId : undefined,
      }),
    onSuccess: (res) => {
      queryClient.invalidateQueries({ queryKey: ["portals", activeOrgId] });
      setNewPortalSecret(res.portal_token);
      setNotice(`Generated portal access link for ${res.record.party_name}.`);
    },
    onError: (e) => setErrorMsg(e instanceof ApiError ? e.message : "Failed to create portal link"),
  });

  const tdsMut = useMutation({
    mutationFn: () =>
      api.deductTds(activeOrgId!, {
        section_code: tdsSection,
        supplier_id: tdsSupplierId || suppliers?.items?.[0]?.id || "",
        deduction_date: "2026-12-28",
        gross_amount: tdsGross,
        tds_rate: tdsRate,
      }),
    onSuccess: (res) => {
      queryClient.invalidateQueries({ queryKey: ["india-tds", activeOrgId] });
      setNotice(`TDS deduction ${res.deduction_number} (${res.tds_amount}) posted to GL.`);
    },
    onError: (e) => setErrorMsg(e instanceof ApiError ? e.message : "Failed to post TDS"),
  });

  if (!activeOrgId) {
    return (
      <Card>
        <CardBody className="text-sm text-[var(--text-muted)]">Select an active company to open Controls & Compliance.</CardBody>
      </Card>
    );
  }

  return (
    <div className="space-y-6 animate-fade-up">
      <PageHeader
        title="Controls, Automation, Portals & India Compliance"
        subtitle={`${activeOrg?.name ?? ""} — Reporting Tags, Module Locks, Workflow Rules, Portals & GST/TDS Pack`}
        actions={
          <Tabs
            variant="pills"
            active={tab}
            onChange={setTab}
            items={[
              { id: "tags", label: "Reporting Tags", icon: <Tag className="w-3.5 h-3.5" /> },
              { id: "locks", label: "Module Locks", icon: <Lock className="w-3.5 h-3.5" /> },
              { id: "workflows", label: "Workflows & Schedules", icon: <BellRing className="w-3.5 h-3.5" /> },
              { id: "portals", label: "Customer & Vendor Portals", icon: <KeyRound className="w-3.5 h-3.5" /> },
              { id: "india", label: "India TDS / 2B / e-Invoice", icon: <ShieldAlert className="w-3.5 h-3.5" /> },
            ]}
          />
        }
      />

      {notice && <Alert tone="success" action={<Button size="sm" variant="ghost" onClick={() => setNotice(null)}>Dismiss</Button>}>{notice}</Alert>}
      {errorMsg && <Alert tone="error" action={<Button size="sm" variant="ghost" onClick={() => setErrorMsg(null)}>Dismiss</Button>}>{errorMsg}</Alert>}

      {tab === "tags" && (
        <div className="space-y-4">
          <Card>
            <CardHeader
              title="Reporting Tags & Cost Centers"
              action={<Button size="sm" icon={<Plus className="w-3.5 h-3.5" />} onClick={() => setShowTagModal(true)}>New Reporting Tag</Button>}
            />
            <CardBody>
              <DataTable<ReportingTagWithValues>
                data={tags ?? []}
                rowKey={(t) => t.tag.id}
                emptyTitle="No reporting tags"
                columns={[
                  { key: "name", header: "Dimension", render: (t) => <span className="font-semibold">{t.tag.name}</span> },
                  { key: "vals", header: "Values", render: (t) => t.values.map((v) => `${v.code}: ${v.label}`).join(", ") },
                ]}
              />
            </CardBody>
          </Card>

          <Card>
            <CardHeader title="Dimensional Profit & Loss by Reporting Tag" icon={<FileSpreadsheet className="w-4 h-4" />} />
            <CardBody>
              <DataTable<TagPnlSummaryRow>
                data={tagPnl ?? []}
                rowKey={(r) => r.tag_value_id}
                emptyTitle="No tagged journal activity yet"
                columns={[
                  { key: "tag", header: "Dimension", render: (r) => r.tag_name },
                  { key: "val", header: "Cost Center", render: (r) => `${r.code} — ${r.label}` },
                  { key: "rev", header: "Revenue", align: "right", render: (r) => r.revenue },
                  { key: "exp", header: "Expenses", align: "right", render: (r) => r.expenses },
                  { key: "net", header: "Net Profit", align: "right", render: (r) => <span className="font-mono font-semibold">{r.net_profit}</span> },
                ]}
              />
            </CardBody>
          </Card>
        </div>
      )}

      {tab === "locks" && (
        <Card>
          <CardHeader title="Module-Level Transaction Locking" subtitle="Lock Sales, Purchases, Banking, or Accountant transactions prior to audit cutoff dates" />
          <CardBody className="space-y-4">
            <div className="grid grid-cols-1 md:grid-cols-4 gap-3 items-end">
              <Field label="Module">
                <Select value={lockModule} onChange={(e) => setLockModule(e.target.value)}>
                  <option value="sales">Sales (AR)</option>
                  <option value="purchases">Purchases (AP)</option>
                  <option value="banking">Banking</option>
                  <option value="accountant">Accountant / Journals</option>
                </Select>
              </Field>
              <Field label="Lock On/Before Date"><Input type="date" value={lockDate} onChange={(e) => setLockDate(e.target.value)} /></Field>
              <Field label="Reason"><Input value={lockReason} onChange={(e) => setLockReason(e.target.value)} /></Field>
              <div className="flex gap-2">
                <Button onClick={() => lockMut.mutate(true)}>Lock</Button>
                <Button variant="outline" onClick={() => lockMut.mutate(false)}>Unlock</Button>
              </div>
            </div>
            <DataTable<ModuleLock>
              data={locks ?? []}
              rowKey={(l) => l.id}
              emptyTitle="No module locks configured"
              columns={[
                { key: "mod", header: "Module", render: (l) => l.module_name.toUpperCase() },
                { key: "date", header: "Locked Through", render: (l) => l.lock_before_date },
                { key: "reason", header: "Reason", render: (l) => l.reason },
                { key: "st", header: "State", render: (l) => <Badge variant={l.is_locked ? "warning" : "success"}>{l.is_locked ? "locked" : "unlocked"}</Badge> },
              ]}
            />
          </CardBody>
        </Card>
      )}

      {tab === "workflows" && (
        <div className="space-y-4">
          <Card>
            <CardHeader title="Workflow Rules & Automated Reminders" />
            <CardBody className="space-y-4">
              <div className="grid grid-cols-1 md:grid-cols-4 gap-2 items-end">
                <Field label="Rule Name"><Input value={wfName} onChange={(e) => setWfName(e.target.value)} placeholder="Flag Bills > $5,000" /></Field>
                <Field label="Trigger">
                  <Select value={wfTrigger} onChange={(e) => setWfTrigger(e.target.value)}>
                    <option value="invoice_overdue_reminder">Overdue Invoice Reminder</option>
                    <option value="bill_over_threshold">High-Value Bill Approval Flag</option>
                    <option value="scheduled_digest">Cash Runway Digest</option>
                  </Select>
                </Field>
                <Field label="Threshold / Days"><Input value={wfThreshold} onChange={(e) => setWfThreshold(e.target.value)} /></Field>
                <Button onClick={() => createWfMut.mutate()}>Add Rule</Button>
              </div>
              <DataTable<WorkflowRule>
                data={workflows ?? []}
                rowKey={(w) => w.id}
                emptyTitle="No workflow rules"
                columns={[
                  { key: "name", header: "Rule", render: (w) => w.name },
                  { key: "trig", header: "Trigger", render: (w) => w.trigger_event },
                  { key: "runs", header: "Runs", render: (w) => w.execution_count },
                  {
                    key: "run",
                    header: "Run Now",
                    align: "right",
                    render: (w) => <Button size="sm" variant="outline" icon={<Play className="w-3 h-3" />} onClick={() => api.executeWorkflowRule(activeOrgId!, w.id).then((ex) => { queryClient.invalidateQueries({ queryKey: ["workflows", activeOrgId] }); setNotice(ex.summary); })}>Execute</Button>,
                  },
                ]}
              />
            </CardBody>
          </Card>

          <Card>
            <CardHeader title="Scheduled Report Delivery" />
            <CardBody className="space-y-4">
              <div className="grid grid-cols-1 md:grid-cols-3 gap-2 items-end">
                <Field label="Schedule Title"><Input value={schedName} onChange={(e) => setSchedName(e.target.value)} /></Field>
                <Field label="Recipient Email"><Input value={schedEmail} onChange={(e) => setSchedEmail(e.target.value)} /></Field>
                <div className="flex gap-2">
                  <Button onClick={() => api.createScheduledReport(activeOrgId!, { name: schedName, report_type: "profit_and_loss", format: "pdf", frequency: "monthly", recipient_email: schedEmail, next_run_date: "2026-12-31" }).then(() => { queryClient.invalidateQueries({ queryKey: ["scheduled-reports", activeOrgId] }); setNotice("Scheduled report saved."); })}>Schedule Monthly P&L</Button>
                  <Button variant="outline" onClick={() => api.runScheduledReports(activeOrgId!).then((r) => { queryClient.invalidateQueries({ queryKey: ["scheduled-reports", activeOrgId] }); setNotice(`Processed ${r.length} scheduled report(s).`); })}>Run Due</Button>
                </div>
              </div>
              <DataTable<ScheduledReport>
                data={scheduled ?? []}
                rowKey={(s) => s.id}
                emptyTitle="No scheduled reports"
                columns={[
                  { key: "name", header: "Report", render: (s) => s.name },
                  { key: "email", header: "Recipient", render: (s) => s.recipient_email },
                  { key: "freq", header: "Frequency", render: (s) => s.frequency },
                  { key: "next", header: "Next Run", render: (s) => s.next_run_date },
                ]}
              />
            </CardBody>
          </Card>
        </div>
      )}

      {tab === "portals" && (
        <Card>
          <CardHeader title="Customer & Vendor Self-Service Portals" subtitle="Share scoped portal links so customers can pay invoices & accept quotes, and vendors can upload bills to OCR" />
          <CardBody className="space-y-4">
            <div className="grid grid-cols-1 md:grid-cols-3 gap-2 items-end">
              <Field label="Portal Type">
                <Select value={portalType} onChange={(e) => { setPortalType(e.target.value as "customer" | "vendor"); setPortalPartyId(""); }}>
                  <option value="customer">Customer Portal</option>
                  <option value="vendor">Vendor Portal</option>
                </Select>
              </Field>
              <Field label={portalType === "customer" ? "Customer" : "Supplier"}>
                <Select value={portalPartyId} onChange={(e) => setPortalPartyId(e.target.value)}>
                  <option value="">Select party...</option>
                  {(portalType === "customer" ? customers?.items ?? [] : suppliers?.items ?? []).map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}
                </Select>
              </Field>
              <Button onClick={() => createPortalMut.mutate()} disabled={!portalPartyId}>Generate Portal Link</Button>
            </div>
            {newPortalSecret && (
              <Alert tone="info">
                One-time portal token (share via `/api/v1/portal/{newPortalSecret}`): <code className="font-mono font-bold">{newPortalSecret}</code>
              </Alert>
            )}
            <DataTable<PortalTokenRecord>
              data={portals ?? []}
              rowKey={(p) => p.id}
              emptyTitle="No active portal links"
              columns={[
                { key: "type", header: "Portal", render: (p) => <Badge variant="info">{p.portal_type}</Badge> },
                { key: "party", header: "Party", render: (p) => p.party_name },
                { key: "exp", header: "Expires", render: (p) => p.expires_at.slice(0, 10) },
                { key: "st", header: "Status", render: (p) => <Badge variant={p.is_revoked ? "danger" : "success"}>{p.is_revoked ? "revoked" : "active"}</Badge> },
                {
                  key: "act",
                  header: "Revoke",
                  align: "right",
                  render: (p) => !p.is_revoked ? <Button size="sm" variant="ghost" onClick={() => api.revokePortalToken(activeOrgId!, p.id).then(() => queryClient.invalidateQueries({ queryKey: ["portals", activeOrgId] }))}>Revoke</Button> : null,
                },
              ]}
            />
          </CardBody>
        </Card>
      )}

      {tab === "india" && (
        <div className="space-y-4">
          <Card>
            <CardHeader title="India TDS Deductions (Sec 194C / 194J / 194H / 194I)" />
            <CardBody className="space-y-4">
              <div className="grid grid-cols-1 md:grid-cols-5 gap-2 items-end">
                <Field label="Section">
                  <Select value={tdsSection} onChange={(e) => setTdsSection(e.target.value)}>
                    <option value="194J">194J (10% Professional)</option>
                    <option value="194C-CO">194C (2% Company)</option>
                    <option value="194H">194H (5% Commission)</option>
                    <option value="194I">194I (10% Rent)</option>
                  </Select>
                </Field>
                <Field label="Supplier">
                  <Select value={tdsSupplierId || suppliers?.items?.[0]?.id || ""} onChange={(e) => setTdsSupplierId(e.target.value)}>
                    {(suppliers?.items ?? []).map((s) => <option key={s.id} value={s.id}>{s.name}</option>)}
                  </Select>
                </Field>
                <Field label="Gross Amount"><Input type="number" value={tdsGross} onChange={(e) => setTdsGross(e.target.value)} /></Field>
                <Field label="TDS %"><Input type="number" value={tdsRate} onChange={(e) => setTdsRate(e.target.value)} /></Field>
                <Button onClick={() => tdsMut.mutate()}>Post TDS Deduction</Button>
              </div>
              <DataTable<TdsDeduction>
                data={tdsList ?? []}
                rowKey={(d) => d.id}
                emptyTitle="No TDS deductions yet"
                columns={[
                  { key: "num", header: "TDS #", render: (d) => <span className="font-mono font-semibold">{d.deduction_number}</span> },
                  { key: "sec", header: "Section", render: (d) => d.section_code },
                  { key: "sup", header: "Supplier", render: (d) => d.supplier_name },
                  { key: "tds", header: "TDS Amount", align: "right", render: (d) => d.tds_amount },
                  { key: "st", header: "Status", render: (d) => <Badge variant={statusBadgeVariant(d.status)}>{d.status}</Badge> },
                ]}
              />
            </CardBody>
          </Card>

          <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
            <Card>
              <CardHeader title="India e-Invoice (IRP Schema + IRN) & e-Way Bill" />
              <CardBody className="space-y-3">
                <div className="flex gap-2 items-end">
                  <Field label="Approved Sales Invoice" className="flex-1">
                    <Select value={einvInvoiceId || invoices?.items?.[0]?.id || ""} onChange={(e) => setEinvInvoiceId(e.target.value)}>
                      {(invoices?.items ?? []).map((i) => <option key={i.id} value={i.id}>{i.invoice_number} ({i.total_amount} {i.currency_code})</option>)}
                    </Select>
                  </Field>
                  <Button onClick={() => api.generateEInvoice(activeOrgId!, { document_type: "einvoice", invoice_id: einvInvoiceId || invoices?.items?.[0]?.id }).then(() => { queryClient.invalidateQueries({ queryKey: ["india-einvoices", activeOrgId] }); setNotice("Generated IRP e-Invoice IRN & QR payload."); })}>Generate IRN</Button>
                </div>
                <DataTable<IndiaEInvoiceRecord>
                  data={einvoices ?? []}
                  rowKey={(r) => r.id}
                  emptyTitle="No e-Invoice / e-Way Bill records"
                  columns={[
                    { key: "type", header: "Type", render: (r) => r.document_type },
                    { key: "irn", header: "IRN / EWB #", render: (r) => <span className="font-mono text-xs">{r.irn ? `${r.irn.slice(0, 18)}...` : r.eway_bill_number}</span> },
                    { key: "st", header: "Status", render: (r) => <Badge variant="success">{r.status}</Badge> },
                  ]}
                />
              </CardBody>
            </Card>

            <Card>
              <CardHeader title="GSTR-2B ITC Reconciliation" />
              <CardBody>
                <DataTable<Gstr2bReconciliation>
                  data={gstr2b ?? []}
                  rowKey={(g) => g.id}
                  emptyTitle="No GSTR-2B runs yet"
                  columns={[
                    { key: "per", header: "Period", render: (g) => g.return_period },
                    { key: "mat", header: "Matched", render: (g) => `${g.matched_count}/${g.total_entries}` },
                    { key: "itc", header: "Eligible ITC", align: "right", render: (g) => g.eligible_itc_total },
                  ]}
                />
              </CardBody>
            </Card>
          </div>
        </div>
      )}

      <Modal open={showTagModal} onClose={() => setShowTagModal(false)} title="New Reporting Tag & Initial Cost Center">
        <div className="space-y-3">
          <Field label="Tag Dimension Name"><Input value={tagName} onChange={(e) => setTagName(e.target.value)} placeholder="Department" /></Field>
          <Field label="First Value Code"><Input value={tagValCode} onChange={(e) => setTagValCode(e.target.value)} /></Field>
          <Field label="First Value Label"><Input value={tagValLabel} onChange={(e) => setTagValLabel(e.target.value)} /></Field>
          <div className="flex justify-end gap-2"><Button variant="ghost" onClick={() => setShowTagModal(false)}>Cancel</Button><Button onClick={() => createTagMut.mutate()} disabled={!tagName.trim()}>Create Tag</Button></div>
        </div>
      </Modal>
    </div>
  );
}

export default ControlsCompliancePage;
