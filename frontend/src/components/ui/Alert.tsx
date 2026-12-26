import type { ReactNode } from "react";
import { AlertCircle, CheckCircle2, Info, ShieldAlert } from "lucide-react";

export type AlertTone = "success" | "error" | "warning" | "info";

const ALERT_STYLES: Record<AlertTone, string> = {
  success:
    "bg-emerald-50 border-emerald-200 text-emerald-800 dark:bg-emerald-500/10 dark:border-emerald-500/30 dark:text-emerald-300",
  error:
    "bg-rose-50 border-rose-200 text-rose-800 dark:bg-rose-500/10 dark:border-rose-500/30 dark:text-rose-300",
  warning:
    "bg-amber-50 border-amber-200 text-amber-800 dark:bg-amber-500/10 dark:border-amber-500/30 dark:text-amber-300",
  info:
    "bg-sky-50 border-sky-200 text-sky-800 dark:bg-sky-500/10 dark:border-sky-500/30 dark:text-sky-300",
};

const ALERT_ICONS: Record<AlertTone, ReactNode> = {
  success: <CheckCircle2 className="w-4 h-4 shrink-0" />,
  error: <ShieldAlert className="w-4 h-4 shrink-0" />,
  warning: <AlertCircle className="w-4 h-4 shrink-0" />,
  info: <Info className="w-4 h-4 shrink-0" />,
};

export function Alert({
  tone = "info",
  title,
  children,
  action,
  className = "",
}: {
  tone?: AlertTone;
  title?: string;
  children: ReactNode;
  action?: ReactNode;
  className?: string;
}) {
  return (
    <div
      role="status"
      className={`px-4 py-3 rounded-xl border text-xs flex items-start justify-between gap-3 animate-fade-up ${ALERT_STYLES[tone]} ${className}`}
    >
      <div className="flex items-start gap-2.5 min-w-0">
        <span className="mt-0.5">{ALERT_ICONS[tone]}</span>
        <div className="space-y-0.5">
          {title && <div className="font-semibold">{title}</div>}
          <div>{children}</div>
        </div>
      </div>
      {action && <div className="shrink-0">{action}</div>}
    </div>
  );
}
