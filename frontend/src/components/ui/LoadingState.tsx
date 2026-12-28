export function SkeletonLine({ className = "h-4 w-full" }: { className?: string }) {
  return (
    <div
      className={`animate-pulse rounded-md bg-slate-200/70 dark:bg-white/10 ${className}`}
    />
  );
}

export function TableSkeleton({
  rows = 5,
  columns = 5,
}: {
  rows?: number;
  columns?: number;
}) {
  return (
    <div className="p-5 space-y-3">
      {Array.from({ length: rows }).map((_, r) => (
        <div
          key={r}
          className="grid gap-4"
          style={{ gridTemplateColumns: `repeat(${columns}, minmax(0, 1fr))` }}
        >
          {Array.from({ length: columns }).map((__, c) => (
            <SkeletonLine key={c} className="h-4" />
          ))}
        </div>
      ))}
    </div>
  );
}

export function PageSkeleton() {
  return (
    <div className="space-y-6 animate-fade-up">
      <div className="flex items-center justify-between gap-4">
        <div className="space-y-2 w-72">
          <SkeletonLine className="h-7 w-56" />
          <SkeletonLine className="h-4 w-72" />
        </div>
        <SkeletonLine className="h-9 w-32 rounded-lg" />
      </div>
      <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
        {Array.from({ length: 4 }).map((_, i) => (
          <div
            key={i}
            className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-5 space-y-3"
          >
            <SkeletonLine className="h-3.5 w-24" />
            <SkeletonLine className="h-7 w-32" />
          </div>
        ))}
      </div>
      <div className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)]">
        <TableSkeleton rows={6} columns={5} />
      </div>
    </div>
  );
}
