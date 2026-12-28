import {
  forwardRef,
  type InputHTMLAttributes,
  type ReactNode,
  type SelectHTMLAttributes,
  type TextareaHTMLAttributes,
} from "react";
import { Search } from "lucide-react";
import { DatePicker } from "./DatePicker";

export const FIELD_BASE_NO_WIDTH =
  "rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2 text-sm text-[var(--text-primary)] placeholder:text-[var(--text-muted)] transition-colors focus:outline-none focus:border-brand-500 focus:ring-2 focus:ring-brand-500/20 disabled:opacity-60";

export const FIELD_BASE = `w-full ${FIELD_BASE_NO_WIDTH}`;

function resolveFieldClass(className: string): string {
  const hasExplicitWidth = /(?:^|\s)w-(auto|fit|min|max|\d+|\[|1\/)/.test(className);
  return `${hasExplicitWidth ? FIELD_BASE_NO_WIDTH : FIELD_BASE} ${className}`;
}

export function Field({
  label,
  hint,
  error,
  children,
  className = "",
}: {
  label?: string;
  hint?: string;
  error?: string;
  children: ReactNode;
  className?: string;
}) {
  return (
    <div className={`space-y-1.5 ${className}`}>
      {label && (
        <label className="block text-xs font-medium text-[var(--text-secondary)]">
          {label}
        </label>
      )}
      {children}
      {hint && !error && <p className="text-[11px] text-[var(--text-muted)]">{hint}</p>}
      {error && <p className="text-[11px] text-rose-600 dark:text-rose-400">{error}</p>}
    </div>
  );
}

export const Input = forwardRef<HTMLInputElement, InputHTMLAttributes<HTMLInputElement>>(
  function Input({ className = "", type, ...rest }, ref) {
    if (type === "date") {
      return (
        <DatePicker
          ref={ref}
          triggerClassName={resolveFieldClass(className)}
          className={className}
          {...rest}
        />
      );
    }
    return <input ref={ref} type={type} className={resolveFieldClass(className)} {...rest} />;
  }
);

export const Select = forwardRef<HTMLSelectElement, SelectHTMLAttributes<HTMLSelectElement>>(
  function Select({ className = "", children, ...rest }, ref) {
    return (
      <select ref={ref} className={resolveFieldClass(className)} {...rest}>
        {children}
      </select>
    );
  }
);

export const Textarea = forwardRef<HTMLTextAreaElement, TextareaHTMLAttributes<HTMLTextAreaElement>>(
  function Textarea({ className = "", ...rest }, ref) {
    return <textarea ref={ref} className={resolveFieldClass(className)} {...rest} />;
  }
);

export function SearchInput({
  className = "",
  ...rest
}: InputHTMLAttributes<HTMLInputElement>) {
  return (
    <div className={`relative ${className}`}>
      <Search className="w-3.5 h-3.5 text-[var(--text-muted)] absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
      <input
        type="text"
        className={`${FIELD_BASE} pl-8`}
        {...rest}
      />
    </div>
  );
}

export function Checkbox({
  id,
  label,
  hint,
  className = "",
  ...rest
}: InputHTMLAttributes<HTMLInputElement> & { label?: ReactNode; hint?: ReactNode }) {
  return (
    <label
      htmlFor={id}
      className={`inline-flex items-start gap-2.5 cursor-pointer select-none ${className}`}
    >
      <input
        id={id}
        type="checkbox"
        className="mt-0.5 h-4 w-4 rounded border-[var(--border-strong)] text-brand-600 focus:ring-brand-500/30 bg-[var(--bg-surface)] accent-brand-600"
        {...rest}
      />
      {(label || hint) && (
        <span className="text-sm text-[var(--text-primary)] leading-snug">
          {label && <span className="font-medium block">{label}</span>}
          {hint && <span className="text-xs text-[var(--text-muted)] block">{hint}</span>}
        </span>
      )}
    </label>
  );
}
