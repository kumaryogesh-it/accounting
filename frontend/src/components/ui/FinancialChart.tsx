import { useState } from "react";

export interface FinancialBarDatum {
  label: string;
  primary: number;
  secondary?: number;
}

/**
 * Clean, responsive SVG comparison chart inspired by Stripe Dashboard visualizations.
 * Designed strictly for presentation of backend-computed figures (no accounting logic).
 */
export function FinancialBarChart({
  data,
  primaryLabel = "Revenue / Inflow",
  secondaryLabel = "Expenses / Outflow",
  currencyCode = "USD",
}: {
  data: FinancialBarDatum[];
  primaryLabel?: string;
  secondaryLabel?: string;
  currencyCode?: string;
}) {
  const [hoveredIdx, setHoveredIdx] = useState<number | null>(null);

  const maxVal = Math.max(
    1,
    ...data.flatMap((d) => [Math.abs(d.primary), Math.abs(d.secondary ?? 0)])
  );

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-2 text-xs text-[var(--text-secondary)]">
        <div className="flex items-center gap-4">
          <span className="inline-flex items-center gap-1.5">
            <span className="w-2.5 h-2.5 rounded-sm bg-brand-500" />
            {primaryLabel}
          </span>
          {data.some((d) => d.secondary !== undefined) && (
            <span className="inline-flex items-center gap-1.5">
              <span className="w-2.5 h-2.5 rounded-sm bg-amber-500/85" />
              {secondaryLabel}
            </span>
          )}
        </div>
        {hoveredIdx !== null && data[hoveredIdx] && (
          <div className="font-mono text-[11px] px-2 py-0.5 rounded-md bg-slate-100 dark:bg-white/10 text-[var(--text-primary)] tabular-nums">
            {data[hoveredIdx].label}: {data[hoveredIdx].primary.toLocaleString()} {currencyCode}
            {data[hoveredIdx].secondary !== undefined
              ? ` · ${data[hoveredIdx].secondary?.toLocaleString()} ${currencyCode}`
              : ""}
          </div>
        )}
      </div>

      <div className="w-full h-48 flex items-end gap-3 pt-4 pb-2 border-b border-[var(--border-subtle)] relative">
        {/* Subtle horizontal reference lines */}
        <div className="absolute inset-x-0 top-4 bottom-2 pointer-events-none flex flex-col justify-between">
          {[0, 1, 2].map((i) => (
            <div
              key={i}
              className="w-full border-t border-dashed border-[var(--border-subtle)] opacity-60"
            />
          ))}
        </div>

        {data.map((d, idx) => {
          const pHeight = Math.max(4, Math.round((Math.abs(d.primary) / maxVal) * 100));
          const sHeight =
            d.secondary !== undefined
              ? Math.max(4, Math.round((Math.abs(d.secondary) / maxVal) * 100))
              : null;

          return (
            <div
              key={d.label}
              onMouseEnter={() => setHoveredIdx(idx)}
              onMouseLeave={() => setHoveredIdx(null)}
              className="flex-1 h-full flex flex-col justify-end items-center gap-2 group relative z-10"
            >
              <div className="w-full h-full flex items-end justify-center gap-1.5 px-1">
                <div
                  className="flex-1 max-w-[26px] rounded-t-md bg-gradient-to-t from-brand-600 to-brand-400 transition-all duration-300 group-hover:brightness-110"
                  style={{ height: `${pHeight}%` }}
                  title={`${d.label} (${primaryLabel}): ${d.primary.toLocaleString()} ${currencyCode}`}
                />
                {sHeight !== null && (
                  <div
                    className="flex-1 max-w-[26px] rounded-t-md bg-gradient-to-t from-amber-600/90 to-amber-400/90 transition-all duration-300 group-hover:brightness-110"
                    style={{ height: `${sHeight}%` }}
                    title={`${d.label} (${secondaryLabel}): ${d.secondary?.toLocaleString()} ${currencyCode}`}
                  />
                )}
              </div>
            </div>
          );
        })}
      </div>

      <div className="flex items-center gap-3">
        {data.map((d) => (
          <div
            key={d.label}
            className="flex-1 text-center text-[11px] font-medium text-[var(--text-muted)] truncate"
          >
            {d.label}
          </div>
        ))}
      </div>
    </div>
  );
}

/**
 * Horizontal proportional composition bar for Balance Sheet / Aging / Expense mix.
 */
export function CompositionBar({
  segments,
}: {
  segments: Array<{ label: string; value: number; colorClass: string; formatted?: string }>;
}) {
  const total = segments.reduce((acc, s) => acc + Math.max(0, s.value), 0);
  if (total <= 0) {
    return (
      <div className="h-2.5 w-full rounded-full bg-slate-100 dark:bg-white/10" />
    );
  }
  return (
    <div className="space-y-3">
      <div className="h-3 w-full rounded-full bg-slate-100 dark:bg-white/10 overflow-hidden flex">
        {segments.map((s) => {
          const pct = Math.max(0, (s.value / total) * 100);
          return (
            <div
              key={s.label}
              style={{ width: `${pct}%` }}
              className={`${s.colorClass} transition-all duration-300`}
              title={`${s.label}: ${s.formatted ?? s.value}`}
            />
          );
        })}
      </div>
      <div className="flex flex-wrap gap-x-5 gap-y-1.5 text-xs">
        {segments.map((s) => (
          <div key={s.label} className="flex items-center gap-2">
            <span className={`w-2.5 h-2.5 rounded-full ${s.colorClass}`} />
            <span className="text-[var(--text-secondary)]">{s.label}:</span>
            <span className="font-mono font-semibold text-[var(--text-primary)] tabular-nums">
              {s.formatted ?? s.value.toLocaleString()}
            </span>
          </div>
        ))}
      </div>
    </div>
  );
}
