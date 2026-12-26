import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { BookOpen, CheckCircle2, Scale, Search } from "lucide-react";
import { api } from "../services/api";
import { useActiveOrg } from "../hooks/useActiveOrg";
import {
  Badge,
  Card,
  CardBody,
  DataTable,
  Field,
  Input,
  PageHeader,
  Select,
  Tabs,
} from "../components/ui";
import type { GeneralLedgerEntry, TrialBalanceLine } from "../types/api";

export function LedgerPage() {
  const { activeOrg, activeOrgId } = useActiveOrg();
  const [tab, setTab] = useState<"trial_balance" | "general_ledger">("trial_balance");
  const [asOfDate, setAsOfDate] = useState("");
  const [search, setSearch] = useState("");
  const [accountId, setAccountId] = useState("");

  const { data: tb, isLoading: loadingTb } = useQuery({
    queryKey: ["trial-balance", activeOrgId, asOfDate],
    queryFn: () => api.getTrialBalance(activeOrgId!, asOfDate || undefined),
    enabled: Boolean(activeOrgId) && tab === "trial_balance",
  });

  const { data: ledger, isLoading: loadingLedger } = useQuery({
    queryKey: ["ledger", activeOrgId, { search, accountId }],
    queryFn: () =>
      api.listLedgerEntries(activeOrgId!, {
        search: search || undefined,
        account_id: accountId || undefined,
      }),
    enabled: Boolean(activeOrgId) && tab === "general_ledger",
  });

  const { data: accounts } = useQuery({
    queryKey: ["accounts", activeOrgId],
    queryFn: () => api.listAccounts(activeOrgId!),
    enabled: Boolean(activeOrgId),
  });

  if (!activeOrgId) {
    return (
      <Card>
        <CardBody className="text-sm text-[var(--text-muted)]">
          Select an active organization to inspect the General Ledger and Trial Balance.
        </CardBody>
      </Card>
    );
  }

  return (
    <div className="space-y-6 animate-fade-up">
      <PageHeader
        title="General Ledger & Trial Balance"
        subtitle={`${activeOrg?.name ?? ""} (${
          activeOrg?.functional_currency ?? ""
        }) — Generated strictly from posted accounting entries`}
        actions={
          <Tabs
            variant="pills"
            active={tab}
            onChange={setTab}
            items={[
              { id: "trial_balance", label: "Trial Balance", icon: <Scale className="w-3.5 h-3.5" /> },
              {
                id: "general_ledger",
                label: "General Ledger",
                icon: <BookOpen className="w-3.5 h-3.5" />,
              },
            ]}
          />
        }
      />

      {tab === "trial_balance" ? (
        <div className="space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-4">
            <Field label="As Of Date (Optional)" className="w-44">
              <Input
                type="date"
                value={asOfDate}
                onChange={(e) => setAsOfDate(e.target.value)}
              />
            </Field>
            {tb && (
              <Badge variant={tb.is_balanced ? "success" : "danger"} dot>
                <CheckCircle2 className="w-3.5 h-3.5" />
                {tb.is_balanced
                  ? "Debits = Credits (Balanced)"
                  : "Trial Balance Out of Balance"}
              </Badge>
            )}
          </div>

          <DataTable<TrialBalanceLine>
            data={tb?.lines ?? []}
            loading={loadingTb}
            rowKey={(l) => l.account_id}
            searchPlaceholder="Filter accounts in trial balance..."
            searchFilter={(l, q) => `${l.code} ${l.name} ${l.account_type}`.toLowerCase().includes(q)}
            columns={[
              {
                key: "code",
                header: "Code",
                sortValue: (l) => l.code,
                render: (l) => <span className="font-mono text-xs">{l.code}</span>,
              },
              {
                key: "name",
                header: "Account",
                sortValue: (l) => l.name,
                render: (l) => (
                  <span className="font-medium text-[var(--text-primary)]">{l.name}</span>
                ),
              },
              {
                key: "category",
                header: "Category",
                sortValue: (l) => l.account_type,
                render: (l) => (
                  <span className="text-xs capitalize text-[var(--text-secondary)]">
                    {l.account_type.replace(/_/g, " ")}
                  </span>
                ),
              },
              {
                key: "debit_total",
                header: "Period Debits",
                align: "right",
                sortValue: (l) => Number(l.debit_total),
                render: (l) => <span className="font-mono tabular-nums">{l.debit_total}</span>,
              },
              {
                key: "credit_total",
                header: "Period Credits",
                align: "right",
                sortValue: (l) => Number(l.credit_total),
                render: (l) => <span className="font-mono tabular-nums">{l.credit_total}</span>,
              },
              {
                key: "ending_debit",
                header: "Ending Debit",
                align: "right",
                sortValue: (l) => Number(l.ending_debit),
                render: (l) => (
                  <span className="font-mono font-medium tabular-nums">{l.ending_debit}</span>
                ),
              },
              {
                key: "ending_credit",
                header: "Ending Credit",
                align: "right",
                sortValue: (l) => Number(l.ending_credit),
                render: (l) => (
                  <span className="font-mono font-medium tabular-nums">{l.ending_credit}</span>
                ),
              },
            ]}
            footer={
              tb && (
                <tr className="border-t-2 border-[var(--border-subtle)] font-bold text-[var(--text-primary)]">
                  <td colSpan={3} className="px-4 py-3 text-right">
                    Totals ({activeOrg?.functional_currency})
                  </td>
                  <td className="px-4 py-3 font-mono text-right tabular-nums">{tb.total_debits}</td>
                  <td className="px-4 py-3 font-mono text-right tabular-nums">{tb.total_credits}</td>
                  <td className="px-4 py-3 font-mono text-right tabular-nums">
                    {tb.total_ending_debits}
                  </td>
                  <td className="px-4 py-3 font-mono text-right tabular-nums">
                    {tb.total_ending_credits}
                  </td>
                </tr>
              )
            }
          />
        </div>
      ) : (
        <div className="space-y-4">
          <div className="flex flex-wrap gap-3">
            <div className="relative flex-1 min-w-[220px]">
              <Search className="w-4 h-4 text-[var(--text-muted)] absolute left-3 top-2.5" />
              <Input
                type="text"
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder="Search by journal #, account, or description..."
                className="pl-9"
              />
            </div>
            <div className="w-64">
              <Select value={accountId} onChange={(e) => setAccountId(e.target.value)}>
                <option value="">All Accounts</option>
                {accounts?.items.map((a) => (
                  <option key={a.id} value={a.id}>
                    {a.code} — {a.name}
                  </option>
                ))}
              </Select>
            </div>
          </div>

          <DataTable<GeneralLedgerEntry>
            data={ledger?.items ?? []}
            loading={loadingLedger}
            rowKey={(e) => e.line_id}
            hideToolbar
            columns={[
              {
                key: "date",
                header: "Date",
                sortValue: (e) => e.posting_date,
                render: (e) => (
                  <span className="font-mono text-xs text-[var(--text-muted)]">
                    {e.posting_date}
                  </span>
                ),
              },
              {
                key: "journal",
                header: "Journal #",
                sortValue: (e) => e.journal_number,
                render: (e) => (
                  <span className="font-mono text-xs font-semibold text-brand-600 dark:text-brand-400">
                    {e.journal_number}
                  </span>
                ),
              },
              {
                key: "account",
                header: "Account",
                sortValue: (e) => e.account_code,
                render: (e) => (
                  <div>
                    <span className="font-mono text-xs text-[var(--text-muted)] mr-1.5">
                      {e.account_code}
                    </span>
                    <span className="font-medium text-[var(--text-primary)]">{e.account_name}</span>
                  </div>
                ),
              },
              {
                key: "description",
                header: "Description",
                render: (e) => (
                  <span className="text-[var(--text-secondary)]">
                    {e.line_description || e.journal_description}
                  </span>
                ),
              },
              {
                key: "debit",
                header: "Debit",
                align: "right",
                sortValue: (e) => Number(e.functional_debit),
                render: (e) => (
                  <span className="font-mono tabular-nums">{e.functional_debit}</span>
                ),
              },
              {
                key: "credit",
                header: "Credit",
                align: "right",
                sortValue: (e) => Number(e.functional_credit),
                render: (e) => (
                  <span className="font-mono tabular-nums">{e.functional_credit}</span>
                ),
              },
            ]}
          />
        </div>
      )}
    </div>
  );
}
