import {
  forwardRef,
  useEffect,
  useImperativeHandle,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type InputHTMLAttributes,
} from "react";
import { createPortal } from "react-dom";
import { Calendar as CalendarIcon, ChevronLeft, ChevronRight } from "lucide-react";

const WEEKDAYS = ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"];
const MONTHS = [
  "January",
  "February",
  "March",
  "April",
  "May",
  "June",
  "July",
  "August",
  "September",
  "October",
  "November",
  "December",
];
const SHORT_MONTHS = [
  "Jan",
  "Feb",
  "Mar",
  "Apr",
  "May",
  "Jun",
  "Jul",
  "Aug",
  "Sep",
  "Oct",
  "Nov",
  "Dec",
];

function parseIsoDate(iso?: string | number | readonly string[]): {
  year: number;
  month: number;
  day: number;
} | null {
  if (typeof iso !== "string") return null;
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(iso.trim());
  if (!m) return null;
  const year = Number(m[1]);
  const month = Number(m[2]) - 1;
  const day = Number(m[3]);
  const probe = new Date(Date.UTC(year, month, day));
  if (
    probe.getUTCFullYear() !== year ||
    probe.getUTCMonth() !== month ||
    probe.getUTCDate() !== day
  ) {
    return null;
  }
  return { year, month, day };
}

function toIsoDate(year: number, month: number, day: number): string {
  return `${String(year).padStart(4, "0")}-${String(month + 1).padStart(2, "0")}-${String(day).padStart(2, "0")}`;
}

function formatDisplayDate(iso?: string): string {
  const parsed = parseIsoDate(iso);
  if (!parsed) return "";
  return `${SHORT_MONTHS[parsed.month]} ${String(parsed.day).padStart(2, "0")}, ${parsed.year}`;
}

function todayIso(): string {
  const now = new Date();
  return toIsoDate(now.getFullYear(), now.getMonth(), now.getDate());
}

interface CalendarCell {
  iso: string;
  day: number;
  inCurrentMonth: boolean;
}

function buildCalendarGrid(viewYear: number, viewMonth: number): CalendarCell[] {
  const firstDow = new Date(viewYear, viewMonth, 1).getDay();
  const daysInMonth = new Date(viewYear, viewMonth + 1, 0).getDate();
  const prevMonthDate = new Date(viewYear, viewMonth, 0);
  const prevDays = prevMonthDate.getDate();
  const prevYear = prevMonthDate.getFullYear();
  const prevMonth = prevMonthDate.getMonth();

  const nextMonthDate = new Date(viewYear, viewMonth + 1, 1);
  const nextYear = nextMonthDate.getFullYear();
  const nextMonth = nextMonthDate.getMonth();

  const cells: CalendarCell[] = [];

  for (let i = firstDow - 1; i >= 0; i -= 1) {
    const d = prevDays - i;
    cells.push({
      iso: toIsoDate(prevYear, prevMonth, d),
      day: d,
      inCurrentMonth: false,
    });
  }

  for (let d = 1; d <= daysInMonth; d += 1) {
    cells.push({
      iso: toIsoDate(viewYear, viewMonth, d),
      day: d,
      inCurrentMonth: true,
    });
  }

  let nextDay = 1;
  while (cells.length < 42) {
    cells.push({
      iso: toIsoDate(nextYear, nextMonth, nextDay),
      day: nextDay,
      inCurrentMonth: false,
    });
    nextDay += 1;
  }

  return cells;
}

export interface DatePickerProps
  extends Omit<InputHTMLAttributes<HTMLInputElement>, "type"> {
  triggerClassName?: string;
}

export const DatePicker = forwardRef<HTMLInputElement, DatePickerProps>(function DatePicker(
  {
    value,
    defaultValue,
    onChange,
    onBlur,
    name,
    min,
    max,
    disabled,
    required,
    placeholder = "Select date",
    triggerClassName = "",
    className = "",
    id,
    "aria-label": ariaLabel,
    ...rest
  },
  forwardedRef
) {
  const inputRef = useRef<HTMLInputElement>(null);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const popoverRef = useRef<HTMLDivElement>(null);

  useImperativeHandle(forwardedRef, () => inputRef.current as HTMLInputElement);

  const isControlled = value !== undefined;
  const [uncontrolledValue, setUncontrolledValue] = useState<string>(
    typeof defaultValue === "string" ? defaultValue : ""
  );

  const activeIso = isControlled ? (typeof value === "string" ? value : "") : uncontrolledValue;
  const today = useMemo(() => todayIso(), []);
  const parsedActive = useMemo(() => parseIsoDate(activeIso), [activeIso]);
  const parsedToday = useMemo(() => parseIsoDate(today)!, [today]);

  const [open, setOpen] = useState(false);
  const [viewYear, setViewYear] = useState<number>(
    parsedActive?.year ?? parsedToday.year
  );
  const [viewMonth, setViewMonth] = useState<number>(
    parsedActive?.month ?? parsedToday.month
  );
  const [popoverStyle, setPopoverStyle] = useState<CSSProperties>({});

  useEffect(() => {
    if (open) {
      const base = parseIsoDate(activeIso) ?? parsedToday;
      setViewYear(base.year);
      setViewMonth(base.month);
    }
  }, [open, activeIso, parsedToday]);

  useEffect(() => {
    if (!open) return;

    const updatePosition = () => {
      const rect = triggerRef.current?.getBoundingClientRect();
      if (!rect) return;
      const popoverWidth = 296;
      const estimatedHeight = 362;
      const spaceBelow = window.innerHeight - rect.bottom;
      const openAbove = spaceBelow < estimatedHeight && rect.top > spaceBelow;
      const top = openAbove
        ? Math.max(8, rect.top - estimatedHeight - 6)
        : Math.max(8, Math.min(window.innerHeight - estimatedHeight - 8, rect.bottom + 6));
      const left = Math.max(8, Math.min(rect.left, window.innerWidth - popoverWidth - 8));
      setPopoverStyle({
        position: "fixed",
        top,
        left,
        width: popoverWidth,
        zIndex: 90,
      });
    };

    updatePosition();

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setOpen(false);
        triggerRef.current?.focus();
      }
    };

    const onPointerDown = (e: MouseEvent) => {
      const target = e.target as Node;
      if (
        !triggerRef.current?.contains(target) &&
        !popoverRef.current?.contains(target)
      ) {
        setOpen(false);
      }
    };

    window.addEventListener("resize", updatePosition);
    window.addEventListener("scroll", updatePosition, true);
    document.addEventListener("keydown", onKeyDown);
    document.addEventListener("mousedown", onPointerDown);

    return () => {
      window.removeEventListener("resize", updatePosition);
      window.removeEventListener("scroll", updatePosition, true);
      document.removeEventListener("keydown", onKeyDown);
      document.removeEventListener("mousedown", onPointerDown);
    };
  }, [open]);

  const minStr = typeof min === "string" ? min : undefined;
  const maxStr = typeof max === "string" ? max : undefined;

  const isDisabledIso = (iso: string) => {
    if (minStr && iso < minStr) return true;
    if (maxStr && iso > maxStr) return true;
    return false;
  };

  const emitSelection = (nextIso: string) => {
    if (!isControlled) {
      setUncontrolledValue(nextIso);
    }
    const input = inputRef.current;
    if (input) {
      const descriptor = Object.getOwnPropertyDescriptor(
        window.HTMLInputElement.prototype,
        "value"
      );
      descriptor?.set?.call(input, nextIso);
      const ev = new Event("change", { bubbles: true });
      Object.defineProperty(ev, "target", { value: input, enumerable: true });
      onChange?.(ev as unknown as React.ChangeEvent<HTMLInputElement>);
    }
    setOpen(false);
  };

  const shiftMonth = (delta: number) => {
    const next = new Date(viewYear, viewMonth + delta, 1);
    setViewYear(next.getFullYear());
    setViewMonth(next.getMonth());
  };

  const cells = useMemo(() => buildCalendarGrid(viewYear, viewMonth), [viewYear, viewMonth]);

  const minYear = Math.min(2000, viewYear - 5);
  const maxYear = Math.max(2040, viewYear + 5);
  const yearChoices: number[] = [];
  for (let y = minYear; y <= maxYear; y += 1) {
    yearChoices.push(y);
  }

  const displayLabel = formatDisplayDate(activeIso);
  const hasExplicitWidth = /(?:^|\s)w-(auto|fit|min|max|\d+|\[|1\/)/.test(className);

  const popoverNode =
    open && typeof document !== "undefined"
      ? createPortal(
          <div
            ref={popoverRef}
            style={popoverStyle}
            role="dialog"
            aria-label="Choose date"
            className="rounded-2xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] shadow-modal p-3.5 text-[var(--text-primary)] animate-scale-in select-none"
          >
            {/* Header controls */}
            <div className="flex items-center justify-between gap-1.5 pb-3 border-b border-[var(--border-subtle)]">
              <button
                type="button"
                onClick={() => shiftMonth(-1)}
                aria-label="Previous month"
                className="p-1.5 rounded-lg border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-slate-100 dark:hover:bg-white/[0.06] transition-colors"
              >
                <ChevronLeft className="w-4 h-4" />
              </button>

              <div className="flex items-center gap-1.5">
                <select
                  aria-label="Calendar month"
                  value={viewMonth}
                  onChange={(e) => setViewMonth(Number(e.target.value))}
                  className="px-2 py-1 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-subtle)] text-xs font-semibold text-[var(--text-primary)] focus:outline-none focus:border-brand-500 cursor-pointer"
                >
                  {MONTHS.map((m, idx) => (
                    <option key={m} value={idx}>
                      {m}
                    </option>
                  ))}
                </select>
                <select
                  aria-label="Calendar year"
                  value={viewYear}
                  onChange={(e) => setViewYear(Number(e.target.value))}
                  className="px-2 py-1 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-subtle)] text-xs font-semibold font-mono text-[var(--text-primary)] focus:outline-none focus:border-brand-500 cursor-pointer"
                >
                  {yearChoices.map((y) => (
                    <option key={y} value={y}>
                      {y}
                    </option>
                  ))}
                </select>
              </div>

              <button
                type="button"
                onClick={() => shiftMonth(1)}
                aria-label="Next month"
                className="p-1.5 rounded-lg border border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-slate-100 dark:hover:bg-white/[0.06] transition-colors"
              >
                <ChevronRight className="w-4 h-4" />
              </button>
            </div>

            {/* Weekday labels */}
            <div className="grid grid-cols-7 gap-1 pt-2.5 pb-1">
              {WEEKDAYS.map((wd) => (
                <div
                  key={wd}
                  className="text-center text-[11px] font-semibold uppercase tracking-wider text-[var(--text-muted)]"
                >
                  {wd}
                </div>
              ))}
            </div>

            {/* Days grid */}
            <div className="grid grid-cols-7 gap-1">
              {cells.map((cell) => {
                const isSelected = cell.iso === activeIso;
                const isToday = cell.iso === today;
                const dayDisabled = isDisabledIso(cell.iso);
                return (
                  <button
                    key={cell.iso}
                    type="button"
                    disabled={dayDisabled}
                    onClick={() => emitSelection(cell.iso)}
                    aria-label={cell.iso}
                    aria-pressed={isSelected}
                    className={`h-8 w-full rounded-lg text-xs font-mono tabular-nums transition-all flex items-center justify-center ${
                      isSelected
                        ? "bg-brand-600 text-white font-semibold shadow-sm"
                        : dayDisabled
                          ? "text-[var(--text-muted)]/35 cursor-not-allowed"
                          : cell.inCurrentMonth
                            ? "text-[var(--text-primary)] hover:bg-brand-50 hover:text-brand-700 dark:hover:bg-brand-500/20 dark:hover:text-brand-300"
                            : "text-[var(--text-muted)]/55 hover:bg-slate-100 dark:hover:bg-white/[0.05]"
                    } ${isToday && !isSelected ? "ring-1 ring-brand-500/70 font-semibold text-brand-600 dark:text-brand-400" : ""}`}
                  >
                    {cell.day}
                  </button>
                );
              })}
            </div>

            {/* Footer actions */}
            <div className="flex items-center justify-between gap-2 pt-2.5 mt-2 border-t border-[var(--border-subtle)] text-xs">
              <button
                type="button"
                disabled={isDisabledIso(today)}
                onClick={() => emitSelection(today)}
                className="px-2.5 py-1 rounded-lg font-medium text-brand-600 dark:text-brand-400 hover:bg-brand-50 dark:hover:bg-brand-500/15 disabled:opacity-40 transition-colors"
              >
                Today
              </button>
              <span className="font-mono text-[11px] text-[var(--text-muted)]">
                {activeIso || "YYYY-MM-DD"}
              </span>
              {!required && activeIso ? (
                <button
                  type="button"
                  onClick={() => emitSelection("")}
                  className="px-2.5 py-1 rounded-lg font-medium text-[var(--text-muted)] hover:text-rose-600 hover:bg-rose-50 dark:hover:bg-rose-500/15 transition-colors"
                >
                  Clear
                </button>
              ) : (
                <button
                  type="button"
                  onClick={() => setOpen(false)}
                  className="px-2.5 py-1 rounded-lg font-medium text-[var(--text-secondary)] hover:bg-slate-100 dark:hover:bg-white/[0.06] transition-colors"
                >
                  Done
                </button>
              )}
            </div>
          </div>,
          document.body
        )
      : null;

  return (
    <div className={`relative inline-flex items-center ${hasExplicitWidth ? "" : "w-full"}`}>
      {/* Hidden backing input for react-hook-form refs, native validation, and automated tests */}
      <input
        ref={inputRef}
        type="date"
        name={name}
        value={isControlled ? activeIso : undefined}
        defaultValue={!isControlled ? defaultValue : undefined}
        onChange={(e) => {
          if (!isControlled) {
            setUncontrolledValue(e.target.value);
          }
          onChange?.(e);
        }}
        onBlur={onBlur}
        min={min}
        max={max}
        disabled={disabled}
        required={required}
        tabIndex={-1}
        aria-hidden="true"
        className="sr-only pointer-events-none"
        {...rest}
      />

      <button
        ref={triggerRef}
        id={id}
        type="button"
        disabled={disabled}
        aria-label={ariaLabel}
        aria-expanded={open}
        aria-haspopup="dialog"
        onClick={() => !disabled && setOpen((v) => !v)}
        className={`${triggerClassName || className} flex items-center gap-1.5 px-2.5 text-left cursor-pointer disabled:cursor-not-allowed`}
      >
        <CalendarIcon className="w-3.5 h-3.5 text-brand-500 shrink-0" />
        <span
          className={`truncate font-mono text-xs ${
            displayLabel ? "text-[var(--text-primary)]" : "text-[var(--text-muted)]"
          }`}
        >
          {displayLabel || placeholder}
        </span>
      </button>

      {popoverNode}
    </div>
  );
});
