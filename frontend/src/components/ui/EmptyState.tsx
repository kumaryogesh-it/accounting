import type { ReactNode } from "react";

export function EmptyState({
  icon,
  title,
  description,
  action,
}: {
  icon?: ReactNode;
  title: string;
  description?: string;
  action?: ReactNode;
}) {
  return (
    <div className="py-12 px-6 text-center flex flex-col items-center justify-center gap-2.5">
      {icon && (
        <div className="w-11 h-11 rounded-2xl bg-slate-100 dark:bg-white/5 border border-[var(--border-subtle)] flex items-center justify-center text-[var(--text-muted)]">
          {icon}
        </div>
      )}
      <div className="text-sm font-semibold text-[var(--text-primary)]">{title}</div>
      {description && (
        <p className="text-xs text-[var(--text-muted)] max-w-md">{description}</p>
      )}
      {action && <div className="mt-2">{action}</div>}
    </div>
  );
}
