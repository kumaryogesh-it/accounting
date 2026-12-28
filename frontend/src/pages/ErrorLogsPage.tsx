import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { AlertTriangle, CheckCircle2, ChevronLeft, ChevronRight } from "lucide-react";
import { api } from "../services/api";
import { useAuth } from "../hooks/useAuth";
import {
  Badge,
  Button,
  EmptyState,
  PageHeader,
  SearchInput,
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

export function ErrorLogsPage() {
  const { hasPermission } = useAuth();
  const queryClient = useQueryClient();

  const [severity, setSeverity] = useState("");
  const [source, setSource] = useState("");
  const [resolvedFilter, setResolvedFilter] = useState<string>("false");
  const [search, setSearch] = useState("");
  const [page, setPage] = useState(1);

  const resolvedParam =
    resolvedFilter === "true" ? true : resolvedFilter === "false" ? false : undefined;

  const { data, isLoading } = useQuery({
    queryKey: ["error-logs", { severity, source, resolvedFilter, search, page }],
    queryFn: () =>
      api.listErrorLogs({
        severity: severity || undefined,
        source: source || undefined,
        resolved: resolvedParam,
        search: search || undefined,
        page,
      }),
  });

  const resolveMutation = useMutation({
    mutationFn: (id: string) => api.resolveErrorLog(id),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ["error-logs"] });
    },
  });

  const totalPages = data ? Math.max(1, Math.ceil(data.total / data.per_page)) : 1;

  return (
    <div className="space-y-6 animate-fade-up">
      <PageHeader
        title="System & Application Error Logs"
        subtitle="Persistent diagnostics captured from HTTP API, MCP server, database, proxy, and frontend"
        badge={
          <Badge variant={resolvedFilter === "false" ? "warning" : "neutral"} dot>
            {data?.total ?? 0} logs
          </Badge>
        }
      />

      <div className="flex flex-wrap gap-3">
        <SearchInput
          className="flex-1 min-w-[220px]"
          value={search}
          onChange={(e) => {
            setSearch(e.target.value);
            setPage(1);
          }}
          placeholder="Search by message, error code, or path..."
        />

        <Select
          aria-label="Filter by severity"
          className="w-auto min-w-[150px]"
          value={severity}
          onChange={(e) => {
            setSeverity(e.target.value);
            setPage(1);
          }}
        >
          <option value="">All Severities</option>
          <option value="critical">Critical</option>
          <option value="error">Error</option>
          <option value="warn">Warning</option>
        </Select>

        <Select
          aria-label="Filter by source"
          className="w-auto min-w-[160px]"
          value={source}
          onChange={(e) => {
            setSource(e.target.value);
            setPage(1);
          }}
        >
          <option value="">All Sources</option>
          <option value="backend_http">Backend HTTP</option>
          <option value="backend_mcp">Backend MCP</option>
          <option value="backend_db">Database</option>
          <option value="backend_internal">Internal</option>
          <option value="frontend">Frontend</option>
          <option value="proxy">Proxy</option>
        </Select>

        <Select
          aria-label="Filter by resolution status"
          className="w-auto min-w-[150px]"
          value={resolvedFilter}
          onChange={(e) => {
            setResolvedFilter(e.target.value);
            setPage(1);
          }}
        >
          <option value="">All Statuses</option>
          <option value="false">Unresolved</option>
          <option value="true">Resolved</option>
        </Select>
      </div>

      <TableContainer>
        {isLoading ? (
          <TableSkeleton rows={5} columns={5} />
        ) : !data || data.items.length === 0 ? (
          <EmptyState
            icon={<AlertTriangle className="w-5 h-5" />}
            title="No error logs matching the current filters"
            description="Diagnostics from backend APIs, MCP invocations, and UI exceptions will appear here."
          />
        ) : (
          <>
            <Table>
              <Thead>
                <Tr>
                  <Th>Timestamp</Th>
                  <Th>Severity</Th>
                  <Th>Source / Code</Th>
                  <Th>Endpoint &amp; Message</Th>
                  <Th align="right">Status</Th>
                </Tr>
              </Thead>
              <Tbody>
                {data.items.map((err) => (
                  <Tr key={err.id} className="align-top hover:bg-[var(--bg-hover)] transition-colors">
                    <Td className="text-xs text-[var(--text-muted)] font-mono whitespace-nowrap tabular-nums">
                      {new Date(err.created_at).toLocaleString()}
                    </Td>
                    <Td>
                      <Badge variant={statusBadgeVariant(err.severity)}>
                        <AlertTriangle className="w-3 h-3" />
                        {err.severity}
                      </Badge>
                    </Td>
                    <Td>
                      <div className="font-mono text-xs font-semibold text-[var(--text-primary)]">
                        {err.error_code}
                      </div>
                      <div className="text-xs text-[var(--text-muted)]">{err.source}</div>
                    </Td>
                    <Td className="space-y-1">
                      <div className="font-mono text-xs text-[var(--text-secondary)]">
                        {err.method} {err.path}{" "}
                        {err.http_status ? `(${err.http_status})` : ""}
                      </div>
                      <div className="text-sm text-[var(--text-primary)]">{err.message}</div>
                      {err.request_id && (
                        <div className="font-mono text-[11px] text-[var(--text-muted)]">
                          req: {err.request_id}
                        </div>
                      )}
                    </Td>
                    <Td align="right" className="whitespace-nowrap">
                      {err.resolved ? (
                        <Badge variant="success" dot>
                          <CheckCircle2 className="w-3 h-3" />
                          Resolved
                        </Badge>
                      ) : hasPermission("error_log:manage") ? (
                        <Button
                          size="sm"
                          variant="outline"
                          loading={resolveMutation.isPending}
                          onClick={() => resolveMutation.mutate(err.id)}
                        >
                          Mark Resolved
                        </Button>
                      ) : (
                        <Badge variant="warning" dot>
                          Open
                        </Badge>
                      )}
                    </Td>
                  </Tr>
                ))}
              </Tbody>
            </Table>

            <div className="px-4 py-2.5 bg-slate-50/60 dark:bg-white/[0.02] border-t border-[var(--border-subtle)] flex items-center justify-between text-xs text-[var(--text-muted)]">
              <span className="font-mono tabular-nums">
                Page {data.page} of {totalPages} ({data.total} total errors)
              </span>
              <div className="flex items-center gap-1.5">
                <Button
                  size="sm"
                  variant="outline"
                  disabled={page <= 1}
                  onClick={() => setPage((p) => Math.max(1, p - 1))}
                  icon={<ChevronLeft className="w-3.5 h-3.5" />}
                >
                  Previous
                </Button>
                <Button
                  size="sm"
                  variant="outline"
                  disabled={page >= totalPages}
                  onClick={() => setPage((p) => p + 1)}
                  icon={<ChevronRight className="w-3.5 h-3.5" />}
                >
                  Next
                </Button>
              </div>
            </div>
          </>
        )}
      </TableContainer>
    </div>
  );
}
