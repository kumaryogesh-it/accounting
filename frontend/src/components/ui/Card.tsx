import type { ReactNode } from "react";

export function Card({
  children,
  className = "",
}: {
  children: ReactNode;
  className?: string;
}) {
  return (
    <div
      className={`min-w-0 bg-[var(--bg-surface)] rounded-xl border border-[var(--border-subtle)] shadow-card ${className}`}
    >
      {children}
    </div>
  );
}

export function CardHeader({
  title,
  subtitle,
  action,
  icon,
  className = "",
}: {
  title: ReactNode;
  subtitle?: ReactNode;
  action?: ReactNode;
  icon?: ReactNode;
  className?: string;
}) {
  return (
    <div
      className={`px-5 py-3.5 border-b border-[var(--border-subtle)] flex flex-wrap items-center justify-between gap-3 ${className}`}
    >
      <div className="flex items-center gap-2.5 min-w-0">
        {icon && <span className="text-brand-600 dark:text-brand-400 shrink-0">{icon}</span>}
        <div className="min-w-0">
          <h3 className="text-sm font-semibold text-[var(--text-primary)] truncate">{title}</h3>
          {subtitle && (
            <p className="text-xs text-[var(--text-muted)] truncate mt-0.5">{subtitle}</p>
          )}
        </div>
      </div>
      {action && <div className="flex items-center gap-2 shrink-0">{action}</div>}
    </div>
  );
}

export function CardBody({
  children,
  className = "",
}: {
  children: ReactNode;
  className?: string;
}) {
  return <div className={`p-5 ${className}`}>{children}</div>;
}

export type StatTone = "default" | "success" | "warning" | "danger" | "brand";

const TONE_VALUE: Record<StatTone, string> = {
  default: "text-[var(--text-primary)]",
  success: "text-emerald-600 dark:text-emerald-400",
  warning: "text-amber-600 dark:text-amber-400",
  danger: "text-rose-600 dark:text-rose-400",
  brand: "text-brand-600 dark:text-brand-400",
};

const TONE_SURFACE: Record<StatTone, string> = {
  default: "bg-[var(--bg-surface)] border-[var(--border-subtle)]",
  success:
    "bg-emerald-50/50 border-emerald-200/80 dark:bg-emerald-500/10 dark:border-emerald-500/25",
  warning: "bg-amber-50/50 border-amber-200/80 dark:bg-amber-500/10 dark:border-amber-500/25",
  danger: "bg-rose-50/50 border-rose-200/80 dark:bg-rose-500/10 dark:border-rose-500/25",
  brand: "bg-brand-50/50 border-brand-200/80 dark:bg-brand-500/10 dark:border-brand-500/25",
};

export function StatCard({
  label,
  value,
  hint,
  icon,
  tone = "default",
  trend,
}: {
  label: string;
  value: ReactNode;
  hint?: ReactNode;
  icon?: ReactNode;
  tone?: StatTone;
  trend?: string;
}) {
  return (
    <div
      className={`rounded-xl border p-5 shadow-card transition-all duration-150 hover:shadow-card-hover animate-fade-up ${TONE_SURFACE[tone]}`}
    >
      <div className="flex items-center justify-between gap-2">
        <span className="text-xs font-medium text-[var(--text-muted)] tracking-wide">{label}</span>
        {icon && <span className="text-[var(--text-muted)]">{icon}</span>}
      </div>
      <div
        className={`mt-2.5 text-xl xl:text-[22px] font-bold font-mono tracking-tight tabular-nums whitespace-nowrap ${TONE_VALUE[tone]}`}
      >
        {value}
      </div>
      {(hint || trend) && (
        <div className="mt-2 flex items-center justify-between gap-2 text-xs text-[var(--text-muted)]">
          <span>{hint}</span>
          {trend && (
            <span className="px-1.5 py-0.5 rounded bg-slate-100 dark:bg-white/10 font-mono text-[11px]">
              {trend}
            </span>
          )}
        </div>
      )}
    </div>
  );
}
