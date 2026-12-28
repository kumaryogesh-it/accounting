import {
  useMemo,
  useState,
  type HTMLAttributes,
  type ReactNode,
  type TdHTMLAttributes,
  type ThHTMLAttributes,
} from "react";
import { ArrowDown, ArrowUp, ArrowUpDown, ChevronLeft, ChevronRight, Search } from "lucide-react";
import { TableSkeleton } from "./LoadingState";
import { EmptyState } from "./EmptyState";

export function TableContainer({
  children,
  className = "",
}: {
  children: ReactNode;
  className?: string;
}) {
  return (
    <div
      className={`min-w-0 w-full bg-[var(--bg-surface)] rounded-xl border border-[var(--border-subtle)] shadow-card overflow-hidden ${className}`}
    >
      <div className="overflow-x-auto">{children}</div>
    </div>
  );
}

export function Table({
  children,
  className = "",
}: {
  children: ReactNode;
  className?: string;
}) {
  return (
    <table className={`w-full text-sm text-left border-collapse ${className}`}>
      {children}
    </table>
  );
}

export function Thead({
  children,
  className = "",
}: {
  children: ReactNode;
  className?: string;
}) {
  return (
    <thead
      className={`bg-slate-50/85 dark:bg-white/[0.03] border-b border-[var(--border-subtle)] text-[11px] uppercase tracking-wider text-[var(--text-muted)] ${className}`}
    >
      {children}
    </thead>
  );
}

export function Tbody({
  children,
  className = "",
}: {
  children: ReactNode;
  className?: string;
}) {
  return (
    <tbody className={`divide-y divide-[var(--border-subtle)] ${className}`}>{children}</tbody>
  );
}

export function Tfoot({
  children,
  className = "",
}: {
  children: ReactNode;
  className?: string;
}) {
  return (
    <tfoot
      className={`bg-slate-50/85 dark:bg-white/[0.03] border-t border-[var(--border-subtle)] font-semibold ${className}`}
    >
      {children}
    </tfoot>
  );
}

export function Tr({
  children,
  className = "",
  ...rest
}: HTMLAttributes<HTMLTableRowElement>) {
  return (
    <tr className={className} {...rest}>
      {children}
    </tr>
  );
}

export function Th({
  children,
  align = "left",
  className = "",
  ...rest
}: ThHTMLAttributes<HTMLTableCellElement> & { align?: "left" | "right" | "center" }) {
  const alignCls =
    align === "right" ? "text-right" : align === "center" ? "text-center" : "text-left";
  return (
    <th className={`px-2.5 sm:px-3.5 py-2.5 font-semibold select-none ${alignCls} ${className}`} {...rest}>
      {children}
    </th>
  );
}

export function Td({
  children,
  align = "left",
  className = "",
  ...rest
}: TdHTMLAttributes<HTMLTableCellElement> & { align?: "left" | "right" | "center" }) {
  const alignCls =
    align === "right" ? "text-right" : align === "center" ? "text-center" : "text-left";
  return (
    <td className={`px-2.5 sm:px-3.5 py-2.5 ${alignCls} ${className}`} {...rest}>
      {children}
    </td>
  );
}

export interface ColumnDef<T> {
  key: string;
  header: ReactNode;
  align?: "left" | "right";
  sortValue?: (row: T) => string | number;
  render: (row: T) => ReactNode;
  className?: string;
}

export function DataTable<T>({
  data,
  columns,
  rowKey,
  loading = false,
  searchPlaceholder = "Filter records...",
  searchFilter,
  toolbarExtra,
  onRowClick,
  emptyTitle = "No records found",
  emptyDescription,
  emptyIcon,
  pageSize = 15,
  hideToolbar = false,
  footer,
}: {
  data: T[];
  columns: ColumnDef<T>[];
  rowKey: (row: T) => string;
  loading?: boolean;
  searchPlaceholder?: string;
  searchFilter?: (row: T, query: string) => boolean;
  toolbarExtra?: ReactNode;
  onRowClick?: (row: T) => void;
  emptyTitle?: string;
  emptyDescription?: string;
  emptyIcon?: ReactNode;
  pageSize?: number;
  hideToolbar?: boolean;
  footer?: ReactNode;
}) {
  const [query, setQuery] = useState("");
  const [sortKey, setSortKey] = useState<string | null>(null);
  const [sortDir, setSortDir] = useState<"asc" | "desc">("asc");
  const [page, setPage] = useState(1);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q || !searchFilter) return data;
    return data.filter((row) => searchFilter(row, q));
  }, [data, query, searchFilter]);

  const sorted = useMemo(() => {
    if (!sortKey) return filtered;
    const col = columns.find((c) => c.key === sortKey);
    if (!col?.sortValue) return filtered;
    const extractor = col.sortValue;
    return [...filtered].sort((a, b) => {
      const av = extractor(a);
      const bv = extractor(b);
      const cmp =
        typeof av === "number" && typeof bv === "number"
          ? av - bv
          : String(av).localeCompare(String(bv), undefined, { numeric: true });
      return sortDir === "asc" ? cmp : -cmp;
    });
  }, [filtered, columns, sortKey, sortDir]);

  const totalPages = Math.max(1, Math.ceil(sorted.length / pageSize));
  const safePage = Math.min(page, totalPages);
  const pageRows = sorted.slice((safePage - 1) * pageSize, safePage * pageSize);

  const toggleSort = (key: string) => {
    if (sortKey === key) {
      setSortDir((d) => (d === "asc" ? "desc" : "asc"));
    } else {
      setSortKey(key);
      setSortDir("asc");
    }
    setPage(1);
  };

  return (
    <div className="min-w-0 w-full bg-[var(--bg-surface)] rounded-xl border border-[var(--border-subtle)] shadow-card overflow-hidden">
      {!hideToolbar && (searchFilter || toolbarExtra) && (
        <div className="px-4 py-3 border-b border-[var(--border-subtle)] flex flex-wrap items-center justify-between gap-3 bg-slate-50/40 dark:bg-white/[0.02]">
          <div className="flex flex-wrap items-center gap-3 flex-1 min-w-0">
            {searchFilter && (
              <div className="relative w-full sm:w-72">
                <Search className="w-3.5 h-3.5 text-[var(--text-muted)] absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
                <input
                  type="text"
                  value={query}
                  onChange={(e) => {
                    setQuery(e.target.value);
                    setPage(1);
                  }}
                  placeholder={searchPlaceholder}
                  className="w-full pl-8 pr-3 py-1.5 text-xs rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:outline-none focus:border-brand-500 focus:ring-2 focus:ring-brand-500/20"
                />
              </div>
            )}
            {toolbarExtra}
          </div>
          <span className="text-xs font-mono text-[var(--text-muted)] tabular-nums shrink-0">
            {sorted.length} {sorted.length === 1 ? "record" : "records"}
          </span>
        </div>
      )}

      {loading ? (
        <TableSkeleton rows={5} columns={Math.min(columns.length, 6)} />
      ) : sorted.length === 0 ? (
        <EmptyState icon={emptyIcon} title={emptyTitle} description={emptyDescription} />
      ) : (
        <div className="overflow-x-auto">
          <table className="w-full text-sm text-left border-collapse">
            <thead className="bg-slate-50/85 dark:bg-white/[0.03] border-b border-[var(--border-subtle)] text-[11px] uppercase tracking-wider text-[var(--text-muted)]">
              <tr>
                {columns.map((col) => {
                  const sortable = Boolean(col.sortValue);
                  const active = sortKey === col.key;
                  return (
                    <th
                      key={col.key}
                      className={`px-2.5 sm:px-3.5 py-2.5 font-semibold select-none ${
                        col.align === "right" ? "text-right" : "text-left"
                      } ${sortable ? "cursor-pointer hover:text-[var(--text-primary)]" : ""}`}
                      onClick={() => sortable && toggleSort(col.key)}
                    >
                      <span
                        className={`inline-flex items-center gap-1 ${
                          col.align === "right" ? "flex-row-reverse" : ""
                        }`}
                      >
                        {col.header}
                        {sortable &&
                          (active ? (
                            sortDir === "asc" ? (
                              <ArrowUp className="w-3 h-3 text-brand-500" />
                            ) : (
                              <ArrowDown className="w-3 h-3 text-brand-500" />
                            )
                          ) : (
                            <ArrowUpDown className="w-3 h-3 opacity-40" />
                          ))}
                      </span>
                    </th>
                  );
                })}
              </tr>
            </thead>
            <tbody className="divide-y divide-[var(--border-subtle)]">
              {pageRows.map((row) => (
                <tr
                  key={rowKey(row)}
                  onClick={() => onRowClick?.(row)}
                  className={`transition-colors ${
                    onRowClick
                      ? "cursor-pointer hover:bg-brand-50/40 dark:hover:bg-brand-500/10"
                      : "hover:bg-[var(--bg-hover)]"
                  }`}
                >
                  {columns.map((col) => (
                    <td
                      key={col.key}
                      className={`px-2.5 sm:px-3.5 py-2.5 ${
                        col.align === "right" ? "text-right" : "text-left"
                      } ${col.className ?? ""}`}
                    >
                      {col.render(row)}
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
            {footer && <tfoot className="bg-slate-50/85 dark:bg-white/[0.03]">{footer}</tfoot>}
          </table>
        </div>
      )}

      {sorted.length > pageSize && (
        <div className="px-4 py-2.5 border-t border-[var(--border-subtle)] flex items-center justify-between text-xs text-[var(--text-muted)]">
          <span className="font-mono tabular-nums">
            Page {safePage} of {totalPages}
          </span>
          <div className="flex items-center gap-1.5">
            <button
              type="button"
              disabled={safePage <= 1}
              onClick={() => setPage((p) => Math.max(1, p - 1))}
              className="p-1.5 rounded-lg border border-[var(--border-subtle)] hover:bg-slate-100 dark:hover:bg-white/5 disabled:opacity-40 transition-colors"
              aria-label="Previous page"
            >
              <ChevronLeft className="w-3.5 h-3.5" />
            </button>
            <button
              type="button"
              disabled={safePage >= totalPages}
              onClick={() => setPage((p) => Math.min(totalPages, p + 1))}
              className="p-1.5 rounded-lg border border-[var(--border-subtle)] hover:bg-slate-100 dark:hover:bg-white/5 disabled:opacity-40 transition-colors"
              aria-label="Next page"
            >
              <ChevronRight className="w-3.5 h-3.5" />
            </button>
          </div>
        </div>
      )}
    </div>
  );
}
