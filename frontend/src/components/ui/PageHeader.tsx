import type { ReactNode } from "react";
import { Building2, ChevronRight } from "lucide-react";
import { Link, useInRouterContext } from "react-router-dom";
import { Card } from "./Card";
import { EmptyState } from "./EmptyState";
import { buttonClasses } from "./Button";

export function PageHeader({
  title,
  subtitle,
  badge,
  actions,
  breadcrumbs,
}: {
  title: ReactNode;
  subtitle?: ReactNode;
  badge?: ReactNode;
  actions?: ReactNode;
  breadcrumbs?: Array<{ label: string; to?: string }>;
}) {
  return (
    <div className="space-y-2 pb-1">
      {breadcrumbs && breadcrumbs.length > 0 && (
        <nav
          aria-label="Breadcrumb"
          className="flex flex-wrap items-center gap-1.5 text-xs text-[var(--text-muted)]"
        >
          {breadcrumbs.map((crumb, idx) => (
            <span key={`${crumb.label}-${idx}`} className="inline-flex items-center gap-1.5">
              {idx > 0 && <ChevronRight className="w-3 h-3 opacity-60" />}
              {crumb.to ? (
                <Link
                  to={crumb.to}
                  className="hover:text-[var(--text-primary)] transition-colors"
                >
                  {crumb.label}
                </Link>
              ) : (
                <span className="text-[var(--text-secondary)] font-medium">{crumb.label}</span>
              )}
            </span>
          ))}
        </nav>
      )}
      <div className="flex flex-wrap items-start justify-between gap-4">
        <div className="min-w-0 space-y-1">
          <div className="flex flex-wrap items-center gap-2.5">
            <h1 className="text-2xl font-semibold tracking-tight text-[var(--text-primary)]">
              {title}
            </h1>
            {badge}
          </div>
          {subtitle && (
            <p className="text-sm text-[var(--text-secondary)] max-w-3xl leading-relaxed">
              {subtitle}
            </p>
          )}
        </div>
        {actions && (
          <div className="flex flex-wrap items-center gap-2 min-w-0 max-w-full">{actions}</div>
        )}
      </div>
    </div>
  );
}

export function NoActiveOrgCard({
  description = "Select or create an active company from the top bar to continue.",
}: {
  description?: string;
}) {
  const inRouter = useInRouterContext();
  return (
    <Card>
      <EmptyState
        icon={<Building2 className="w-5 h-5" />}
        title="No Active Company Selected"
        description={description}
        action={
          inRouter ? (
            <Link to="/organizations" className={buttonClasses("outline", "sm")}>
              Manage Companies
            </Link>
          ) : (
            <a href="/organizations" className={buttonClasses("outline", "sm")}>
              Manage Companies
            </a>
          )
        }
      />
    </Card>
  );
}
