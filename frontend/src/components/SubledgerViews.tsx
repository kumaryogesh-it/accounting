import { FileText, Search, Users } from "lucide-react";
import type { AgingReport, PartyStatement } from "../types/api";
import {
  Badge,
  Button,
  Card,
  CardBody,
  CardHeader,
  CompositionBar,
  Input,
  Table,
  Tbody,
  Td,
  Th,
  Thead,
  Tr,
} from "./ui";

interface AgingReportViewProps {
  aging?: AgingReport;
  asOfDate: string;
  onAsOfDateChange: (val: string) => void;
  partyLabel: "Customer" | "Supplier";
  documentLabel: "Invoice" | "Bill";
}

export function AgingReportView({
  aging,
  asOfDate,
  onAsOfDateChange,
  partyLabel,
  documentLabel,
}: AgingReportViewProps) {
  return (
    <div className="space-y-6 animate-fade-up">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div className="flex items-center gap-2.5">
          <label className="text-xs font-medium text-[var(--text-secondary)]">
            Aging As Of Date:
          </label>
          <Input
            type="date"
            value={asOfDate}
            onChange={(e) => onAsOfDateChange(e.target.value)}
            className="w-40 py-1.5"
          />
        </div>
        {aging && (
          <div className="flex items-center gap-3 text-xs text-[var(--text-muted)]">
            <Badge variant="neutral">{aging.functional_currency}</Badge>
            <span>
              Open Documents: <strong className="font-mono">{aging.documents.length}</strong>
            </span>
          </div>
        )}
      </div>

      {aging && (
        <Card>
          <CardBody className="py-4">
            <CompositionBar
              segments={[
                {
                  label: "Current",
                  value: Number(aging.summary.current),
                  colorClass: "bg-emerald-500",
                  formatted: `${aging.summary.current} ${aging.functional_currency}`,
                },
                {
                  label: "1–30 Days",
                  value: Number(aging.summary.days_1_30),
                  colorClass: "bg-amber-400",
                  formatted: `${aging.summary.days_1_30} ${aging.functional_currency}`,
                },
                {
                  label: "31–60 Days",
                  value: Number(aging.summary.days_31_60),
                  colorClass: "bg-orange-500",
                  formatted: `${aging.summary.days_31_60} ${aging.functional_currency}`,
                },
                {
                  label: "61+ Days",
                  value:
                    Number(aging.summary.days_61_90) + Number(aging.summary.days_90_plus),
                  colorClass: "bg-rose-500",
                  formatted: `${(
                    Number(aging.summary.days_61_90) + Number(aging.summary.days_90_plus)
                  ).toFixed(2)} ${aging.functional_currency}`,
                },
              ]}
            />
          </CardBody>
        </Card>
      )}

      <Card className="overflow-hidden">
        <CardHeader title={`${partyLabel} Aging Summary (${aging?.functional_currency ?? ""})`} />
        <div className="overflow-x-auto">
          <Table>
            <Thead>
              <Tr>
                <Th>{partyLabel}</Th>
                <Th align="right">Open Docs</Th>
                <Th align="right">Current</Th>
                <Th align="right">1–30 Days</Th>
                <Th align="right">31–60 Days</Th>
                <Th align="right">61–90 Days</Th>
                <Th align="right">90+ Days</Th>
                <Th align="right">Total Balance</Th>
              </Tr>
            </Thead>
            <Tbody>
              {aging?.parties.map((p) => (
                <Tr
                  key={p.party_id}
                  className="hover:bg-[var(--bg-hover)] transition-colors"
                >
                  <Td>
                    <div className="font-medium text-[var(--text-primary)]">{p.party_name}</div>
                    <div className="text-xs font-mono text-[var(--text-muted)]">{p.party_code}</div>
                  </Td>
                  <Td align="right" className="font-mono tabular-nums">
                    {p.document_count}
                  </Td>
                  <Td align="right" className="font-mono tabular-nums">
                    {p.buckets.current}
                  </Td>
                  <Td align="right" className="font-mono tabular-nums text-amber-600 dark:text-amber-400">
                    {p.buckets.days_1_30}
                  </Td>
                  <Td align="right" className="font-mono tabular-nums text-amber-600 dark:text-amber-400">
                    {p.buckets.days_31_60}
                  </Td>
                  <Td align="right" className="font-mono tabular-nums text-rose-600 dark:text-rose-400">
                    {p.buckets.days_61_90}
                  </Td>
                  <Td align="right" className="font-mono tabular-nums text-rose-600 dark:text-rose-400 font-semibold">
                    {p.buckets.days_90_plus}
                  </Td>
                  <Td align="right" className="font-mono tabular-nums font-bold text-[var(--text-primary)]">
                    {p.buckets.total}
                  </Td>
                </Tr>
              ))}
              {(!aging || aging.parties.length === 0) && (
                <Tr>
                  <Td
                    colSpan={8}
                    align="center"
                    className="py-8 text-sm text-[var(--text-muted)]"
                  >
                    No open {documentLabel.toLowerCase()} balances as of {asOfDate || "today"}.
                  </Td>
                </Tr>
              )}
            </Tbody>
          </Table>
        </div>
      </Card>

      <Card className="overflow-hidden">
        <CardHeader title={`Open ${documentLabel}s Detail`} />
        <div className="overflow-x-auto">
          <Table>
            <Thead>
              <Tr>
                <Th>{documentLabel} #</Th>
                <Th>{partyLabel}</Th>
                <Th>Due Date</Th>
                <Th>Overdue</Th>
                <Th align="right">Doc Outstanding</Th>
                <Th align="right">
                  Functional ({aging?.functional_currency})
                </Th>
              </Tr>
            </Thead>
            <Tbody>
              {aging?.documents.map((d) => (
                <Tr key={d.document_id}>
                  <Td className="font-mono text-xs font-semibold">
                    {d.document_number}
                  </Td>
                  <Td>{d.party_name}</Td>
                  <Td className="text-xs font-mono text-[var(--text-muted)]">
                    {d.due_date}
                  </Td>
                  <Td>
                    <Badge variant={d.days_overdue > 0 ? "warning" : "success"}>
                      {d.days_overdue > 0 ? `${d.days_overdue}d overdue` : "Current"}
                    </Badge>
                  </Td>
                  <Td align="right" className="font-mono tabular-nums">
                    {d.outstanding_amount} {d.currency_code}
                  </Td>
                  <Td align="right" className="font-mono tabular-nums font-semibold">
                    {d.functional_outstanding}
                  </Td>
                </Tr>
              ))}
              {(!aging || aging.documents.length === 0) && (
                <Tr>
                  <Td
                    colSpan={6}
                    align="center"
                    className="py-8 text-sm text-[var(--text-muted)]"
                  >
                    All {documentLabel.toLowerCase()}s are settled or settled before{" "}
                    {asOfDate || "today"}.
                  </Td>
                </Tr>
              )}
            </Tbody>
          </Table>
        </div>
      </Card>
    </div>
  );
}

export interface PartyRowItem {
  id: string;
  code: string;
  name: string;
  email: string | null;
  payment_terms_days: number;
  currency_code: string | null;
  is_active: boolean;
}

interface PartyDirectoryStatementProps {
  partyLabel: "Customer" | "Supplier";
  parties: PartyRowItem[];
  search: string;
  onSearchChange: (val: string) => void;
  selectedPartyId: string | null;
  onSelectParty: (id: string) => void;
  statement?: PartyStatement;
}

export function PartyDirectoryAndStatement({
  partyLabel,
  parties,
  search,
  onSearchChange,
  selectedPartyId,
  onSelectParty,
  statement,
}: PartyDirectoryStatementProps) {
  return (
    <div className="space-y-4 animate-fade-up">
      <div className="relative max-w-sm">
        <Search className="w-4 h-4 text-[var(--text-muted)] absolute left-3 top-2.5" />
        <Input
          type="text"
          value={search}
          onChange={(e) => onSearchChange(e.target.value)}
          placeholder={`Search ${partyLabel.toLowerCase()}s by name or code...`}
          className="pl-9"
        />
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
        <Card className="overflow-hidden">
          <CardHeader
            title={`${partyLabel} Directory (${parties.length})`}
            icon={<Users className="w-4 h-4" />}
          />
          <div className="divide-y divide-[var(--border-subtle)]">
            {parties.map((p) => (
              <div
                key={p.id}
                className={`px-4 py-3 flex items-center justify-between gap-3 transition-colors ${
                  selectedPartyId === p.id
                    ? "bg-brand-50/70 dark:bg-brand-500/15"
                    : "hover:bg-slate-50/70 dark:hover:bg-white/[0.02]"
                }`}
              >
                <div>
                  <div className="font-medium text-[var(--text-primary)]">{p.name}</div>
                  <div className="text-xs text-[var(--text-muted)]">
                    <span className="font-mono">{p.code}</span> · Net {p.payment_terms_days}d
                    {p.email ? ` · ${p.email}` : ""}
                  </div>
                </div>
                <Button
                  variant="outline"
                  size="sm"
                  icon={<FileText className="w-3.5 h-3.5" />}
                  onClick={() => onSelectParty(p.id)}
                >
                  Statement
                </Button>
              </div>
            ))}
            {parties.length === 0 && (
              <div className="p-8 text-center text-sm text-[var(--text-muted)]">
                No {partyLabel.toLowerCase()}s found.
              </div>
            )}
          </div>
        </Card>

        <Card>
          <CardHeader title={`${partyLabel} Account Statement`} icon={<FileText className="w-4 h-4" />} />
          <CardBody className="space-y-4">
            {statement ? (
              <div className="space-y-4">
                <div className="grid grid-cols-3 gap-2 bg-slate-50 dark:bg-white/[0.04] p-3 rounded-xl text-xs border border-[var(--border-subtle)]">
                  <div>
                    <div className="text-[var(--text-muted)]">Total Billed</div>
                    <div className="font-mono font-semibold tabular-nums mt-0.5">
                      {statement.total_invoiced} {statement.currency_code}
                    </div>
                  </div>
                  <div>
                    <div className="text-[var(--text-muted)]">Total Paid</div>
                    <div className="font-mono font-semibold text-emerald-600 dark:text-emerald-400 tabular-nums mt-0.5">
                      {statement.total_paid} {statement.currency_code}
                    </div>
                  </div>
                  <div>
                    <div className="text-[var(--text-muted)]">Closing Balance</div>
                    <div className="font-mono font-bold text-[var(--text-primary)] tabular-nums mt-0.5">
                      {statement.closing_balance} {statement.currency_code}
                    </div>
                  </div>
                </div>

                <div className="divide-y divide-[var(--border-subtle)] max-h-80 overflow-y-auto">
                  {statement.entries.map((e, i) => (
                    <div key={i} className="py-2.5 flex items-center justify-between text-xs gap-2">
                      <div>
                        <div className="font-medium text-[var(--text-primary)]">
                          {e.reference} · {e.entry_type}
                        </div>
                        <div className="text-[var(--text-muted)]">
                          {e.entry_date} — {e.description}
                        </div>
                      </div>
                      <div className="text-right font-mono shrink-0 tabular-nums">
                        <div className="text-[var(--text-primary)]">
                          {Number(e.debit_amount) > 0
                            ? `Dr ${e.debit_amount}`
                            : `Cr ${e.credit_amount}`}
                        </div>
                        <div className="text-[11px] text-[var(--text-muted)]">
                          Bal {e.running_balance}
                        </div>
                      </div>
                    </div>
                  ))}
                  {statement.entries.length === 0 && (
                    <div className="py-6 text-center text-xs text-[var(--text-muted)]">
                      No posted transactions on this statement yet.
                    </div>
                  )}
                </div>
              </div>
            ) : (
              <p className="text-xs text-[var(--text-muted)]">
                Select any {partyLabel.toLowerCase()} from the directory to view their posted
                ledger statement and running balance.
              </p>
            )}
          </CardBody>
        </Card>
      </div>
    </div>
  );
}
