import type { ReactNode } from "react";

export type BadgeVariant = "neutral" | "brand" | "success" | "warning" | "danger" | "info";

export interface BadgeProps {
  variant?: BadgeVariant;
  dot?: boolean;
  children: ReactNode;
  className?: string;
}

const BADGE_CLASSES: Record<BadgeVariant, string> = {
  neutral:
    "bg-slate-100 text-slate-700 border-slate-200 dark:bg-white/[0.06] dark:text-slate-300 dark:border-white/10",
  brand:
    "bg-brand-50 text-brand-700 border-brand-200 dark:bg-brand-500/15 dark:text-brand-300 dark:border-brand-500/30",
  success:
    "bg-emerald-50 text-emerald-700 border-emerald-200 dark:bg-emerald-500/15 dark:text-emerald-300 dark:border-emerald-500/30",
  warning:
    "bg-amber-50 text-amber-800 border-amber-200 dark:bg-amber-500/15 dark:text-amber-300 dark:border-amber-500/30",
  danger:
    "bg-rose-50 text-rose-700 border-rose-200 dark:bg-rose-500/15 dark:text-rose-300 dark:border-rose-500/30",
  info:
    "bg-sky-50 text-sky-700 border-sky-200 dark:bg-sky-500/15 dark:text-sky-300 dark:border-sky-500/30",
};

const DOT_CLASSES: Record<BadgeVariant, string> = {
  neutral: "bg-slate-400",
  brand: "bg-brand-500",
  success: "bg-emerald-500",
  warning: "bg-amber-500",
  danger: "bg-rose-500",
  info: "bg-sky-500",
};

export function Badge({
  variant = "neutral",
  dot = false,
  children,
  className = "",
}: BadgeProps) {
  return (
    <span
      className={`inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-full text-xs font-medium border whitespace-nowrap ${BADGE_CLASSES[variant]} ${className}`}
    >
      {dot && <span className={`w-1.5 h-1.5 rounded-full ${DOT_CLASSES[variant]}`} />}
      {children}
    </span>
  );
}

export function statusBadgeVariant(status: string): BadgeVariant {
  const s = status.toLowerCase();
  if (
    [
      "posted",
      "paid",
      "completed",
      "active",
      "connected",
      "approved",
      "resolved",
      "matched",
      "reconciled",
      "filed",
      "deposited",
      "generated",
      "applied",
      "fulfilled",
      "delivered",
      "converted",
      "true",
    ].includes(s)
  ) {
    return "success";
  }
  if (
    [
      "pending_approval",
      "pending",
      "in_progress",
      "sent",
      "partial",
      "running",
      "draft",
      "open",
      "warn",
      "warning",
      "unmatched",
      "deducted",
    ].includes(s)
  ) {
    return "warning";
  }
  if (
    [
      "overdue",
      "error",
      "critical",
      "failed",
      "cancelled",
      "reversed",
      "expired",
      "revoked",
      "rejected",
      "false",
    ].includes(s)
  ) {
    return "danger";
  }
  if (["archived", "closed", "locked", "disconnected", "inactive", "void"].includes(s)) {
    return "neutral";
  }
  return "brand";
}
