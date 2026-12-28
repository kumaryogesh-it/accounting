import { useState, useEffect } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useForm } from "react-hook-form";
import { zodResolver } from "@hookform/resolvers/zod";
import { z } from "zod";
import { Link, useNavigate, useSearchParams } from "react-router-dom";
import { ArrowRight, Building2, ChevronLeft, ChevronRight, Plus } from "lucide-react";
import { api, ApiError } from "../services/api";
import { useAuth } from "../hooks/useAuth";
import { useOptionalActiveOrg } from "../hooks/useActiveOrg";
import { useI18n } from "../hooks/useI18n";
import {
  Alert,
  Badge,
  Button,
  Card,
  CardBody,
  CardHeader,
  EmptyState,
  Field,
  Input,
  PageHeader,
  SearchInput,
  Select,
  Table,
  TableContainer,
  TableSkeleton,
  Tbody,
  Td,
  Th,
  Thead,
  Tr,
  buttonClasses,
  statusBadgeVariant,
} from "../components/ui";

const createOrgSchema = z.object({
  name: z.string().min(2),
  code: z.string().min(2).max(64),
  legal_name: z.string().min(2),
  tax_id: z.string().optional(),
  country_code: z.string().length(2),
  functional_currency: z.string().length(3),
  accounting_basis: z.enum(["accrual", "cash"]),
  accounting_framework: z.enum(["ifrs", "ifrs_sme", "us_gaap", "local"]),
  fiscal_year_start_month: z.coerce.number().min(1).max(12),
  coa_template: z.enum(["", "ifrs_standard", "us_gaap_standard"]),
  generate_fiscal_year: z.string().optional(),
});

type CreateOrgForm = z.infer<typeof createOrgSchema>;

export function OrganizationsPage() {
  const { t } = useI18n();
  const { hasPermission } = useAuth();
  const activeOrgCtx = useOptionalActiveOrg();
  const navigate = useNavigate();
  const [searchParams, setSearchParams] = useSearchParams();
  const queryClient = useQueryClient();

  const [statusFilter, setStatusFilter] = useState<string>("");
  const [search, setSearch] = useState<string>("");
  const [page, setPage] = useState<number>(1);
  const perPage = 25;
  const defaultFiscalYear = String(new Date().getFullYear());
  const [showCreate, setShowCreate] = useState(() => searchParams.get("create") === "1");
  const [formError, setFormError] = useState<string | null>(null);
  const [createdBanner, setCreatedBanner] = useState<{ id: string; name: string; code: string } | null>(
    null
  );

  useEffect(() => {
    if (searchParams.get("create") === "1") {
      setShowCreate(true);
    }
  }, [searchParams]);

  const { data: orgs, isLoading } = useQuery({
    queryKey: ["organizations", { status: statusFilter, search, page, per_page: perPage }],
    queryFn: () =>
      api.listOrganizations({
        status: statusFilter || undefined,
        search: search || undefined,
        page,
        per_page: perPage,
      }),
  });

  const { data: currencies } = useQuery({
    queryKey: ["currencies"],
    queryFn: api.listCurrencies,
  });

  const form = useForm<CreateOrgForm>({
    resolver: zodResolver(createOrgSchema),
    defaultValues: {
      country_code: "US",
      functional_currency: "USD",
      accounting_basis: "accrual",
      accounting_framework: "ifrs",
      fiscal_year_start_month: 1,
      coa_template: "ifrs_standard",
      generate_fiscal_year: defaultFiscalYear,
    },
  });

  const createMutation = useMutation({
    mutationFn: (vals: CreateOrgForm) => {
      const fiscalYearNum = vals.generate_fiscal_year?.trim()
        ? Number(vals.generate_fiscal_year.trim())
        : undefined;
      return api.createOrganization({
        name: vals.name,
        code: vals.code,
        legal_name: vals.legal_name,
        tax_id: vals.tax_id || undefined,
        country_code: vals.country_code,
        functional_currency: vals.functional_currency,
        accounting_basis: vals.accounting_basis,
        accounting_framework: vals.accounting_framework,
        fiscal_year_start_month: vals.fiscal_year_start_month,
        coa_template: vals.coa_template === "" ? "none" : vals.coa_template,
        generate_fiscal_year:
          fiscalYearNum && !Number.isNaN(fiscalYearNum) ? fiscalYearNum : undefined,
      });
    },
    onSuccess: (created) => {
      activeOrgCtx?.activateNewOrganization(created);
      queryClient.invalidateQueries({ queryKey: ["organizations"] });
      queryClient.invalidateQueries({ queryKey: ["organizations-mcp-scope"] });
      queryClient.invalidateQueries({ queryKey: ["accounts"] });
      queryClient.invalidateQueries({ queryKey: ["periods"] });
      queryClient.invalidateQueries({ queryKey: ["journals"] });
      queryClient.invalidateQueries({ queryKey: ["accounting-summary"] });
      setFormError(null);
      setShowCreate(false);
      setPage(1);
      if (searchParams.get("create")) {
        setSearchParams({});
      }
      setCreatedBanner({ id: created.id, name: created.name, code: created.code });
      form.reset({
        country_code: "US",
        functional_currency: "USD",
        accounting_basis: "accrual",
        accounting_framework: "ifrs",
        fiscal_year_start_month: 1,
        coa_template: "ifrs_standard",
        generate_fiscal_year: defaultFiscalYear,
      });
    },
    onError: (err) => {
      setFormError(err instanceof ApiError ? err.message : "Failed to create organization");
    },
  });

  const handleWorkOnCompany = (orgId: string) => {
    activeOrgCtx?.setActiveOrgId(orgId);
    navigate("/");
  };

  return (
    <div className="space-y-6 animate-fade-up">
      <PageHeader
        title={t.organizations.title}
        subtitle={t.organizations.subtitle}
        badge={
          <Badge variant="neutral" dot>
            {orgs?.total ?? 0} entities
          </Badge>
        }
        actions={
          hasPermission("organization:create") && (
            <Button
              onClick={() => {
                setFormError(null);
                setShowCreate((v) => !v);
              }}
              icon={<Plus className="w-4 h-4" />}
            >
              {t.organizations.createBtn}
            </Button>
          )
        }
      />

      {createdBanner && (
        <Alert
          tone="success"
          action={
            <div className="flex flex-wrap gap-2">
              <Link to="/" className={buttonClasses("primary", "sm")}>
                Open Dashboard
              </Link>
              <Link to="/accounting/accounts" className={buttonClasses("outline", "sm")}>
                Chart of Accounts
              </Link>
              <Link to="/accounting/journals" className={buttonClasses("outline", "sm")}>
                Record Journal
              </Link>
            </div>
          }
        >
          Company <strong>{createdBanner.name}</strong> ({createdBanner.code}) created and set as
          your active working company.
        </Alert>
      )}

      {showCreate && (
        <Card>
          <CardHeader
            title="Create New Organization"
            subtitle="Provision a legal entity with starter Chart of Accounts and 12 fiscal periods"
            icon={<Building2 className="w-4 h-4" />}
          />
          <CardBody className="space-y-4">
            {formError && <Alert tone="error">{formError}</Alert>}
            <form
              onSubmit={form.handleSubmit((vals) => createMutation.mutate(vals))}
              className="grid grid-cols-1 md:grid-cols-3 gap-4"
            >
              <Field label="Display Name" error={form.formState.errors.name?.message}>
                <Input {...form.register("name")} placeholder="Acme US" />
              </Field>
              <Field label="Code" error={form.formState.errors.code?.message}>
                <Input {...form.register("code")} placeholder="ACME-US" className="uppercase font-mono" />
              </Field>
              <Field label="Legal Name" error={form.formState.errors.legal_name?.message}>
                <Input {...form.register("legal_name")} placeholder="Acme United States Inc." />
              </Field>
              <Field label="Country Code (ISO-2)" error={form.formState.errors.country_code?.message}>
                <Input
                  {...form.register("country_code")}
                  maxLength={2}
                  className="uppercase font-mono"
                />
              </Field>
              <Field label="Functional Currency">
                <Select {...form.register("functional_currency")}>
                  {currencies?.map((c) => (
                    <option key={c.code} value={c.code}>
                      {c.code} — {c.name} ({c.symbol})
                    </option>
                  ))}
                </Select>
              </Field>
              <Field label="Tax ID">
                <Input {...form.register("tax_id")} placeholder="Optional" />
              </Field>
              <Field label="Accounting Basis">
                <Select {...form.register("accounting_basis")}>
                  <option value="accrual">Accrual</option>
                  <option value="cash">Cash</option>
                </Select>
              </Field>
              <Field label="Accounting Framework">
                <Select {...form.register("accounting_framework")}>
                  <option value="ifrs">IFRS</option>
                  <option value="ifrs_sme">IFRS for SMEs</option>
                  <option value="us_gaap">US GAAP</option>
                  <option value="local">Local GAAP</option>
                </Select>
              </Field>
              <Field label="Fiscal Year Start Month">
                <Input type="number" min={1} max={12} {...form.register("fiscal_year_start_month")} />
              </Field>
              <Field label="Starter Chart of Accounts">
                <Select {...form.register("coa_template")}>
                  <option value="ifrs_standard">IFRS Standard Accounts</option>
                  <option value="us_gaap_standard">US GAAP Standard Accounts</option>
                  <option value="">Empty (Configure Later)</option>
                </Select>
              </Field>
              <Field label="Generate 12 Monthly Periods (Year)">
                <Input
                  type="number"
                  min={2000}
                  max={2100}
                  placeholder="2026 (optional)"
                  {...form.register("generate_fiscal_year")}
                />
              </Field>

              <div className="md:col-span-3 text-xs text-[var(--text-muted)]">
                Unlimited companies supported — every new company automatically receives full access
                to Accounting, Invoicing, Bills, Banking, Inventory, Payroll, Taxation, Reporting,
                OCR/AI, Integrations, and MCP tools, plus country tax codes.
              </div>
              <div className="md:col-span-3 flex justify-end gap-2 pt-2">
                <Button variant="outline" onClick={() => setShowCreate(false)}>
                  Cancel
                </Button>
                <Button type="submit" loading={createMutation.isPending}>
                  {createMutation.isPending ? "Creating..." : "Create Organization"}
                </Button>
              </div>
            </form>
          </CardBody>
        </Card>
      )}

      <div className="flex flex-wrap gap-3">
        <SearchInput
          className="flex-1 min-w-[240px]"
          value={search}
          onChange={(e) => {
            setSearch(e.target.value);
            setPage(1);
          }}
          placeholder={t.organizations.searchPlaceholder}
        />
        <Select
          aria-label="Filter organizations by status"
          className="w-auto min-w-[160px]"
          value={statusFilter}
          onChange={(e) => {
            setStatusFilter(e.target.value);
            setPage(1);
          }}
        >
          <option value="">{t.organizations.allStatuses}</option>
          <option value="active">{t.organizations.active}</option>
          <option value="archived">{t.organizations.archived}</option>
        </Select>
      </div>

      <TableContainer>
        {isLoading ? (
          <TableSkeleton rows={4} columns={6} />
        ) : !orgs || orgs.items.length === 0 ? (
          <EmptyState
            icon={<Building2 className="w-5 h-5" />}
            title="No organizations found"
            description="Create your first legal entity to begin accounting operations."
          />
        ) : (
          <Table>
            <Thead>
              <Tr>
                <Th>Organization</Th>
                <Th>Code</Th>
                <Th>Country</Th>
                <Th>Currency</Th>
                <Th>Status</Th>
                <Th align="right">Actions</Th>
              </Tr>
            </Thead>
            <Tbody>
              {orgs.items.map((org) => {
                const isActiveOrg = activeOrgCtx?.activeOrgId === org.id;
                return (
                  <Tr key={org.id} className="hover:bg-[var(--bg-hover)] transition-colors">
                    <Td>
                      <div className="flex items-center gap-3">
                        <div className="w-8 h-8 rounded-lg bg-brand-50 dark:bg-brand-500/15 text-brand-600 dark:text-brand-400 flex items-center justify-center shrink-0">
                          <Building2 className="w-4 h-4" />
                        </div>
                        <div>
                          <div className="flex items-center gap-2">
                            <span className="font-medium text-[var(--text-primary)]">{org.name}</span>
                            {isActiveOrg && (
                              <Badge variant="brand" dot>
                                Active
                              </Badge>
                            )}
                          </div>
                          <div className="text-xs text-[var(--text-muted)]">{org.legal_name}</div>
                        </div>
                      </div>
                    </Td>
                    <Td className="font-mono text-xs text-[var(--text-secondary)]">{org.code}</Td>
                    <Td>{org.country_code}</Td>
                    <Td className="font-mono font-medium">{org.functional_currency}</Td>
                    <Td>
                      <Badge variant={statusBadgeVariant(org.status)} dot>
                        {org.status}
                      </Badge>
                    </Td>
                    <Td align="right">
                      <div className="inline-flex items-center justify-end gap-2">
                        {org.status === "active" && !isActiveOrg && activeOrgCtx && (
                          <Button
                            size="sm"
                            variant="outline"
                            onClick={() => handleWorkOnCompany(org.id)}
                          >
                            Work on Company
                            <ArrowRight className="w-3 h-3" />
                          </Button>
                        )}
                        <Link
                          to={`/organizations/${org.id}`}
                          className={buttonClasses("ghost", "sm", "text-brand-600 dark:text-brand-400")}
                        >
                          Manage
                        </Link>
                      </div>
                    </Td>
                  </Tr>
                );
              })}
            </Tbody>
          </Table>
        )}
        {orgs && orgs.total > perPage && (
          <div className="px-4 py-2.5 border-t border-[var(--border-subtle)] flex items-center justify-between text-xs text-[var(--text-muted)]">
            <span className="font-mono tabular-nums">
              Page {orgs.page} of {Math.max(1, Math.ceil(orgs.total / perPage))} ({orgs.total} companies)
            </span>
            <div className="flex items-center gap-1.5">
              <button
                type="button"
                disabled={orgs.page <= 1}
                onClick={() => setPage((p) => Math.max(1, p - 1))}
                className="p-1.5 rounded-lg border border-[var(--border-subtle)] hover:bg-slate-100 dark:hover:bg-white/5 disabled:opacity-40 transition-colors"
                aria-label="Previous organizations page"
              >
                <ChevronLeft className="w-3.5 h-3.5" />
              </button>
              <button
                type="button"
                disabled={orgs.page >= Math.ceil(orgs.total / perPage)}
                onClick={() => setPage((p) => p + 1)}
                className="p-1.5 rounded-lg border border-[var(--border-subtle)] hover:bg-slate-100 dark:hover:bg-white/5 disabled:opacity-40 transition-colors"
                aria-label="Next organizations page"
              >
                <ChevronRight className="w-3.5 h-3.5" />
              </button>
            </div>
          </div>
        )}
      </TableContainer>
    </div>
  );
}
