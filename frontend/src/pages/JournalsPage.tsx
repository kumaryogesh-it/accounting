import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { BookOpen, CheckCircle2, Plus, RotateCcw, Send, Trash2, X } from "lucide-react";
import { api, ApiError } from "../services/api";
import { useActiveOrg } from "../hooks/useActiveOrg";
import { useAuth } from "../hooks/useAuth";
import type { JournalEntryDetail } from "../types/api";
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
  Tfoot,
  Th,
  Thead,
  Tr,
  statusBadgeVariant,
} from "../components/ui";

interface DraftLine {
  account_id: string;
  description: string;
  debit_amount: string;
  credit_amount: string;
}

export function JournalsPage({ embedded = false }: { embedded?: boolean }) {
  const { activeOrg, activeOrgId } = useActiveOrg();
  const { hasPermission } = useAuth();
  const queryClient = useQueryClient();

  const [statusFilter, setStatusFilter] = useState("");
  const [showCreate, setShowCreate] = useState(false);
  const [selectedDetail, setSelectedDetail] = useState<JournalEntryDetail | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const [txDate, setTxDate] = useState("2026-12-26");
  const [currencyCode, setCurrencyCode] = useState("");
  const [exchangeRate, setExchangeRate] = useState("");
  const [reference, setReference] = useState("");
  const [description, setDescription] = useState("");
  const [lines, setLines] = useState<DraftLine[]>([
    { account_id: "", description: "", debit_amount: "0.00", credit_amount: "0.00" },
    { account_id: "", description: "", debit_amount: "0.00", credit_amount: "0.00" },
  ]);

  const { data: currencies } = useQuery({
    queryKey: ["currencies"],
    queryFn: api.listCurrencies,
  });

  const { data: journals, isLoading } = useQuery({
    queryKey: ["journals", activeOrgId, { statusFilter }],
    queryFn: () =>
      api.listJournals(activeOrgId!, { status: statusFilter || undefined }),
    enabled: Boolean(activeOrgId),
  });

  const { data: accounts } = useQuery({
    queryKey: ["accounts", activeOrgId, { is_active: true }],
    queryFn: () => api.listAccounts(activeOrgId!, { is_active: true }),
    enabled: Boolean(activeOrgId),
  });

  const invalidateAll = () => {
    queryClient.invalidateQueries({ queryKey: ["journals", activeOrgId] });
    queryClient.invalidateQueries({ queryKey: ["ledger", activeOrgId] });
    queryClient.invalidateQueries({ queryKey: ["trial-balance", activeOrgId] });
    queryClient.invalidateQueries({ queryKey: ["accounting-summary", activeOrgId] });
  };

  const createMutation = useMutation({
    mutationFn: () =>
      api.createJournal(activeOrgId!, {
        transaction_date: txDate,
        posting_date: txDate,
        currency_code: currencyCode || activeOrg?.functional_currency,
        exchange_rate: exchangeRate.trim() || undefined,
        reference_number: reference || undefined,
        description,
        lines,
      }),
    onSuccess: (created) => {
      setErrorMsg(null);
      setShowCreate(false);
      setDescription("");
      setReference("");
      setSelectedDetail(created);
      invalidateAll();
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Failed to create journal"),
  });

  const actionMutation = useMutation({
    mutationFn: async ({
      id,
      action,
    }: {
      id: string;
      action: "submit" | "approve" | "post" | "reverse" | "delete";
    }) => {
      if (action === "submit") return api.submitJournal(activeOrgId!, id);
      if (action === "approve") return api.approveJournal(activeOrgId!, id);
      if (action === "post") return api.postJournal(activeOrgId!, id);
      if (action === "reverse") return api.reverseJournal(activeOrgId!, id, {});
      return api.deleteDraftJournal(activeOrgId!, id);
    },
    onSuccess: () => {
      setErrorMsg(null);
      setSelectedDetail(null);
      invalidateAll();
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Journal action failed"),
  });

  const inspectJournal = async (id: string) => {
    if (!activeOrgId) return;
    const detail = await api.getJournal(activeOrgId, id);
    setSelectedDetail(detail);
  };

  const updateLine = (idx: number, patch: Partial<DraftLine>) => {
    setLines((prev) => prev.map((l, i) => (i === idx ? { ...l, ...patch } : l)));
  };

  if (!activeOrgId) {
    return (
      <NoActiveOrgCard description="Select an active organization to manage double-entry journals." />
    );
  }

  const controls = (
    <div className="flex flex-wrap items-center gap-2">
      <Select
        aria-label="Filter journal status"
        className="w-auto min-w-[160px]"
        value={statusFilter}
        onChange={(e) => setStatusFilter(e.target.value)}
      >
        <option value="">All Statuses</option>
        <option value="draft">Draft</option>
        <option value="pending_approval">Pending Approval</option>
        <option value="approved">Approved</option>
        <option value="posted">Posted</option>
        <option value="reversed">Reversed</option>
      </Select>

      {hasPermission("journal:create") && (
        <Button
          onClick={() => {
            setErrorMsg(null);
            setShowCreate((v) => !v);
          }}
          icon={<Plus className="w-4 h-4" />}
        >
          New Journal Entry
        </Button>
      )}
    </div>
  );

  return (
    <div className="space-y-6 animate-fade-up">
      {!embedded ? (
        <PageHeader
          title="Double-Entry Journal Entries"
          subtitle={`${activeOrg?.name ?? ""} (${activeOrg?.functional_currency ?? ""}) — Every posted journal enforces Total Debits = Total Credits`}
          badge={
            <Badge variant="neutral" dot>
              {journals?.total ?? 0} entries
            </Badge>
          }
          actions={controls}
        />
      ) : (
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="text-sm font-medium text-[var(--text-secondary)]">
            Journal Register ({journals?.total ?? 0})
          </div>
          {controls}
        </div>
      )}

      {errorMsg && <Alert tone="error">{errorMsg}</Alert>}

      {showCreate && (
        <Card>
          <CardHeader
            title="Create Double-Entry Journal"
            subtitle="Balanced debit and credit lines required before posting to the General Ledger"
            icon={<BookOpen className="w-4 h-4" />}
          />
          <CardBody className="space-y-4">
            <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-5 gap-4">
              <Field label="Posting Date">
                <Input
                  type="date"
                  value={txDate}
                  onChange={(e) => setTxDate(e.target.value)}
                />
              </Field>
              <Field label="Currency">
                <Select
                  value={currencyCode || activeOrg?.functional_currency || "USD"}
                  onChange={async (e) => {
                    const next = e.target.value;
                    setCurrencyCode(next);
                    if (activeOrg && next !== activeOrg.functional_currency) {
                      const resolved = await api
                        .lookupExchangeRate(activeOrg.id, next, activeOrg.functional_currency, txDate)
                        .catch(() => null);
                      if (resolved) setExchangeRate(resolved.rate);
                    } else {
                      setExchangeRate("1");
                    }
                  }}
                >
                  {currencies?.map((c) => (
                    <option key={c.code} value={c.code}>
                      {c.code}
                    </option>
                  ))}
                </Select>
              </Field>
              <Field label={`FX Rate (to ${activeOrg?.functional_currency ?? "BASE"})`}>
                <Input
                  type="text"
                  value={exchangeRate}
                  onChange={(e) => setExchangeRate(e.target.value)}
                  placeholder="Auto"
                  className="font-mono"
                />
              </Field>
              <Field label="Reference">
                <Input
                  value={reference}
                  onChange={(e) => setReference(e.target.value)}
                  placeholder="INV-2026-201"
                />
              </Field>
              <Field label="Description">
                <Input
                  value={description}
                  onChange={(e) => setDescription(e.target.value)}
                  placeholder="Record revenue / expense accrual"
                />
              </Field>
            </div>

            <div className="space-y-2.5">
              <div className="text-xs font-medium text-[var(--text-secondary)]">
                Journal Lines (strictly one positive Debit or Credit per line)
              </div>
              {lines.map((line, idx) => (
                <div key={idx} className="grid grid-cols-1 md:grid-cols-12 gap-2 items-center">
                  <div className="md:col-span-4">
                    <Select
                      value={line.account_id}
                      onChange={(e) => updateLine(idx, { account_id: e.target.value })}
                    >
                      <option value="">Select Account...</option>
                      {accounts?.items.map((a) => (
                        <option key={a.id} value={a.id}>
                          {a.code} — {a.name}
                        </option>
                      ))}
                    </Select>
                  </div>
                  <div className="md:col-span-4">
                    <Input
                      value={line.description}
                      onChange={(e) => updateLine(idx, { description: e.target.value })}
                      placeholder="Line memo"
                    />
                  </div>
                  <div className="md:col-span-2">
                    <Input
                      type="text"
                      value={line.debit_amount}
                      onChange={(e) => updateLine(idx, { debit_amount: e.target.value })}
                      placeholder="Debit"
                      className="font-mono text-right"
                    />
                  </div>
                  <div className="md:col-span-2">
                    <Input
                      type="text"
                      value={line.credit_amount}
                      onChange={(e) => updateLine(idx, { credit_amount: e.target.value })}
                      placeholder="Credit"
                      className="font-mono text-right"
                    />
                  </div>
                </div>
              ))}
            </div>

            <div className="flex flex-wrap items-center justify-between gap-3 pt-2">
              <Button
                size="sm"
                variant="ghost"
                onClick={() =>
                  setLines((prev) => [
                    ...prev,
                    { account_id: "", description: "", debit_amount: "0.00", credit_amount: "0.00" },
                  ])
                }
              >
                + Add Journal Line
              </Button>

              <div className="flex gap-2">
                <Button variant="outline" onClick={() => setShowCreate(false)}>
                  Cancel
                </Button>
                <Button loading={createMutation.isPending} onClick={() => createMutation.mutate()}>
                  Save Draft Journal
                </Button>
              </div>
            </div>
          </CardBody>
        </Card>
      )}

      {selectedDetail && (
        <Card className="border-brand-500/60 dark:border-brand-400/50">
          <CardHeader
            title={selectedDetail.description}
            subtitle={
              <span className="font-mono">
                {selectedDetail.journal_number} · {selectedDetail.posting_date} ·{" "}
                {selectedDetail.status.toUpperCase()}
              </span>
            }
            action={
              <Button
                size="sm"
                variant="ghost"
                icon={<X className="w-3.5 h-3.5" />}
                onClick={() => setSelectedDetail(null)}
              >
                Close
              </Button>
            }
          />
          <div className="overflow-x-auto">
            <Table>
              <Thead>
                <Tr>
                  <Th>#</Th>
                  <Th>Account</Th>
                  <Th>Memo</Th>
                  <Th align="right">Debit</Th>
                  <Th align="right">Credit</Th>
                </Tr>
              </Thead>
              <Tbody>
                {selectedDetail.lines.map((l) => (
                  <Tr key={l.id}>
                    <Td className="text-xs font-mono text-[var(--text-muted)]">{l.line_number}</Td>
                    <Td className="font-medium">
                      <span className="font-mono text-xs text-[var(--text-muted)] mr-2">
                        {l.account_code}
                      </span>
                      {l.account_name}
                    </Td>
                    <Td className="text-[var(--text-secondary)]">{l.description}</Td>
                    <Td align="right" className="font-mono tabular-nums">
                      {l.functional_debit}
                    </Td>
                    <Td align="right" className="font-mono tabular-nums">
                      {l.functional_credit}
                    </Td>
                  </Tr>
                ))}
              </Tbody>
              <Tfoot>
                <Tr>
                  <Td colSpan={3} align="right">
                    Total ({selectedDetail.currency_code})
                  </Td>
                  <Td align="right" className="font-mono tabular-nums">
                    {selectedDetail.total_debit}
                  </Td>
                  <Td align="right" className="font-mono tabular-nums">
                    {selectedDetail.total_credit}
                  </Td>
                </Tr>
              </Tfoot>
            </Table>
          </div>
        </Card>
      )}

      <TableContainer>
        {isLoading ? (
          <TableSkeleton rows={5} columns={6} />
        ) : !journals || journals.items.length === 0 ? (
          <EmptyState
            icon={<BookOpen className="w-5 h-5" />}
            title="No journal entries yet"
            description="Create a balanced draft journal entry or post an invoice/bill to record ledger movements."
          />
        ) : (
          <Table>
            <Thead>
              <Tr>
                <Th>Journal #</Th>
                <Th>Date</Th>
                <Th>Description</Th>
                <Th align="right">Total Debit / Credit</Th>
                <Th>Status</Th>
                <Th align="right">Workflow</Th>
              </Tr>
            </Thead>
            <Tbody>
              {journals.items.map((j) => (
                <Tr key={j.id} className="hover:bg-[var(--bg-hover)] transition-colors">
                  <Td className="font-mono text-xs font-semibold">
                    <button
                      type="button"
                      onClick={() => inspectJournal(j.id)}
                      className="text-brand-600 dark:text-brand-400 hover:underline"
                    >
                      {j.journal_number}
                    </button>
                  </Td>
                  <Td className="font-mono text-xs text-[var(--text-secondary)]">
                    {j.posting_date}
                  </Td>
                  <Td className="text-[var(--text-primary)]">{j.description}</Td>
                  <Td align="right" className="font-mono tabular-nums">
                    {j.total_debit} {j.currency_code}
                  </Td>
                  <Td>
                    <Badge variant={statusBadgeVariant(j.status)} dot>
                      {j.status}
                    </Badge>
                  </Td>
                  <Td align="right" className="whitespace-nowrap">
                    <div className="inline-flex items-center justify-end gap-1.5">
                      {j.status === "draft" && hasPermission("journal:submit") && (
                        <Button
                          size="sm"
                          variant="ghost"
                          icon={<Send className="w-3 h-3" />}
                          onClick={() => actionMutation.mutate({ id: j.id, action: "submit" })}
                        >
                          Submit
                        </Button>
                      )}
                      {(j.status === "draft" || j.status === "pending_approval") &&
                        hasPermission("journal:approve") && (
                          <Button
                            size="sm"
                            variant="ghost"
                            className="text-sky-600 dark:text-sky-400"
                            icon={<CheckCircle2 className="w-3 h-3" />}
                            onClick={() => actionMutation.mutate({ id: j.id, action: "approve" })}
                          >
                            Approve
                          </Button>
                        )}
                      {(j.status === "approved" || j.status === "draft") &&
                        hasPermission("journal:post") && (
                          <Button
                            size="sm"
                            variant="ghost"
                            className="text-emerald-600 dark:text-emerald-400 font-semibold"
                            onClick={() => actionMutation.mutate({ id: j.id, action: "post" })}
                          >
                            Post
                          </Button>
                        )}
                      {j.status === "posted" && hasPermission("journal:reverse") && (
                        <Button
                          size="sm"
                          variant="ghost"
                          className="text-amber-600 dark:text-amber-400"
                          icon={<RotateCcw className="w-3 h-3" />}
                          onClick={() => actionMutation.mutate({ id: j.id, action: "reverse" })}
                        >
                          Reverse
                        </Button>
                      )}
                      {j.status === "draft" && hasPermission("journal:delete_draft") && (
                        <Button
                          size="sm"
                          variant="ghost"
                          className="text-rose-600 dark:text-rose-400"
                          icon={<Trash2 className="w-3 h-3" />}
                          onClick={() => actionMutation.mutate({ id: j.id, action: "delete" })}
                        >
                          Delete
                        </Button>
                      )}
                    </div>
                  </Td>
                </Tr>
              ))}
            </Tbody>
          </Table>
        )}
      </TableContainer>
    </div>
  );
}
