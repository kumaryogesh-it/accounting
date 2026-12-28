import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Calendar, Lock, LockOpen, ShieldCheck } from "lucide-react";
import { api, ApiError } from "../services/api";
import { useActiveOrg } from "../hooks/useActiveOrg";
import { useAuth } from "../hooks/useAuth";
import {
  Alert,
  Badge,
  Button,
  DataTable,
  Input,
  NoActiveOrgCard,
  PageHeader,
  statusBadgeVariant,
} from "../components/ui";
import type { AccountingPeriod } from "../types/api";

export function PeriodsPage() {
  const { activeOrg, activeOrgId } = useActiveOrg();
  const { hasPermission } = useAuth();
  const queryClient = useQueryClient();

  const [fiscalYear, setFiscalYear] = useState(2026);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const { data: periods, isLoading } = useQuery({
    queryKey: ["periods", activeOrgId],
    queryFn: () => api.listPeriods(activeOrgId!),
    enabled: Boolean(activeOrgId),
  });

  const genMutation = useMutation({
    mutationFn: () => api.generateFiscalYear(activeOrgId!, fiscalYear),
    onSuccess: () => {
      setErrorMsg(null);
      setNotice(`Generated 12 monthly accounting periods for FY ${fiscalYear}.`);
      queryClient.invalidateQueries({ queryKey: ["periods", activeOrgId] });
    },
    onError: (err) =>
      setErrorMsg(err instanceof ApiError ? err.message : "Failed to generate periods"),
  });

  const actionMutation = useMutation({
    mutationFn: ({ id, action }: { id: string; action: "lock" | "close" | "reopen" }) => {
      if (action === "lock") return api.lockPeriod(activeOrgId!, id);
      if (action === "close") return api.closePeriod(activeOrgId!, id);
      return api.reopenPeriod(activeOrgId!, id);
    },
    onSuccess: (_res, vars) => {
      setErrorMsg(null);
      setNotice(`Period status updated (${vars.action}).`);
      queryClient.invalidateQueries({ queryKey: ["periods", activeOrgId] });
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Period action failed"),
  });

  if (!activeOrgId) {
    return (
      <NoActiveOrgCard description="Select an active organization to manage accounting periods." />
    );
  }

  return (
    <div className="space-y-6 animate-fade-up">
      <PageHeader
        title="Accounting Periods"
        subtitle={`${activeOrg?.name ?? ""} — Closed & locked periods strictly reject unauthorized journal postings`}
        badge={
          <Badge variant="neutral" dot>
            {periods?.length ?? 0} periods
          </Badge>
        }
        actions={
          hasPermission("period:manage") && (
            <div className="flex items-center gap-2">
              <Input
                type="number"
                aria-label="Fiscal year"
                value={fiscalYear}
                onChange={(e) => setFiscalYear(Number(e.target.value))}
                className="w-24 font-mono"
              />
              <Button
                loading={genMutation.isPending}
                onClick={() => genMutation.mutate()}
                icon={<Calendar className="w-4 h-4" />}
              >
                Generate 12 Monthly Periods
              </Button>
            </div>
          )
        }
      />

      {notice && <Alert tone="success">{notice}</Alert>}
      {errorMsg && <Alert tone="error">{errorMsg}</Alert>}

      <DataTable<AccountingPeriod>
        data={periods ?? []}
        rowKey={(p) => p.id}
        loading={isLoading}
        searchPlaceholder="Filter accounting periods..."
        searchFilter={(p, q) =>
          `${p.name} ${p.fiscal_year} ${p.status}`.toLowerCase().includes(q)
        }
        emptyIcon={<Calendar className="w-5 h-5" />}
        emptyTitle="No accounting periods generated yet"
        emptyDescription="Generate 12 monthly periods for the active fiscal year to control posting windows."
        columns={[
          {
            key: "name",
            header: "Period",
            sortValue: (p) => p.name,
            render: (p) => (
              <span className="font-medium text-[var(--text-primary)]">{p.name}</span>
            ),
          },
          {
            key: "fiscal_year",
            header: "Fiscal Year",
            sortValue: (p) => p.fiscal_year,
            render: (p) => <span className="font-mono">{p.fiscal_year}</span>,
          },
          {
            key: "range",
            header: "Date Range",
            sortValue: (p) => p.start_date,
            render: (p) => (
              <span className="font-mono text-xs text-[var(--text-secondary)] tabular-nums">
                {p.start_date} → {p.end_date}
              </span>
            ),
          },
          {
            key: "status",
            header: "Status",
            sortValue: (p) => p.status,
            render: (p) => (
              <Badge variant={statusBadgeVariant(p.status)} dot>
                {p.status}
              </Badge>
            ),
          },
          {
            key: "controls",
            header: "Controls",
            align: "right",
            render: (p) => (
              <div className="inline-flex items-center justify-end gap-1.5">
                {p.status === "open" && hasPermission("period:manage") && (
                  <Button
                    size="sm"
                    variant="outline"
                    icon={<Lock className="w-3 h-3 text-amber-500" />}
                    onClick={() => actionMutation.mutate({ id: p.id, action: "lock" })}
                  >
                    Lock
                  </Button>
                )}
                {p.status !== "closed" && hasPermission("period:close") && (
                  <Button
                    size="sm"
                    variant="outline"
                    icon={<ShieldCheck className="w-3 h-3 text-[var(--text-secondary)]" />}
                    onClick={() => actionMutation.mutate({ id: p.id, action: "close" })}
                  >
                    Close
                  </Button>
                )}
                {p.status !== "open" && hasPermission("period:reopen") && (
                  <Button
                    size="sm"
                    variant="outline"
                    icon={<LockOpen className="w-3 h-3 text-emerald-500" />}
                    onClick={() => actionMutation.mutate({ id: p.id, action: "reopen" })}
                  >
                    Reopen
                  </Button>
                )}
              </div>
            ),
          },
        ]}
      />
    </div>
  );
}
