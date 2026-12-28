import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useParams, Link, useNavigate } from "react-router-dom";
import { Archive, ArrowLeft, ArrowRight, Building2, Settings2 } from "lucide-react";
import { api, ApiError } from "../services/api";
import { useAuth } from "../hooks/useAuth";
import { useOptionalActiveOrg } from "../hooks/useActiveOrg";
import {
  Alert,
  Badge,
  Button,
  Card,
  CardBody,
  CardHeader,
  Checkbox,
  ConfirmDialog,
  Field,
  Input,
  PageHeader,
  PageSkeleton,
  Select,
  buttonClasses,
  statusBadgeVariant,
} from "../components/ui";

export function OrganizationDetailPage() {
  const { id } = useParams<{ id: string }>();
  const { hasPermission } = useAuth();
  const activeOrgCtx = useOptionalActiveOrg();
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const [notice, setNotice] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [confirmArchive, setConfirmArchive] = useState(false);

  const { data: org, isLoading } = useQuery({
    queryKey: ["organization", id],
    queryFn: () => api.getOrganization(id!),
    enabled: Boolean(id),
  });

  const { data: currencies } = useQuery({
    queryKey: ["currencies"],
    queryFn: api.listCurrencies,
  });

  const [name, setName] = useState<string | null>(null);
  const [legalName, setLegalName] = useState<string | null>(null);
  const [taxId, setTaxId] = useState<string | null>(null);
  const [countryCode, setCountryCode] = useState<string | null>(null);
  const [functionalCurrency, setFunctionalCurrency] = useState<string | null>(null);

  const [basis, setBasis] = useState<string | null>(null);
  const [framework, setFramework] = useState<string | null>(null);
  const [timezone, setTimezone] = useState<string | null>(null);
  const [defaultLanguage, setDefaultLanguage] = useState<string | null>(null);
  const [fiscalMonth, setFiscalMonth] = useState<number | null>(null);
  const [requireApproval, setRequireApproval] = useState<boolean | null>(null);

  const profileMutation = useMutation({
    mutationFn: (body: {
      name?: string;
      legal_name?: string;
      tax_id?: string;
      country_code?: string;
      functional_currency?: string;
    }) => api.updateOrganization(id!, body),
    onSuccess: () => {
      setErrorMsg(null);
      setNotice("Organization profile updated.");
      queryClient.invalidateQueries({ queryKey: ["organization", id] });
      queryClient.invalidateQueries({ queryKey: ["organizations"] });
      queryClient.invalidateQueries({ queryKey: ["accounting-summary", id] });
      queryClient.invalidateQueries({ queryKey: ["exchange-rates", id] });
      queryClient.invalidateQueries({ queryKey: ["revaluations", id] });
    },
    onError: (err) => {
      setErrorMsg(err instanceof ApiError ? err.message : "Failed to update organization");
    },
  });

  const settingsMutation = useMutation({
    mutationFn: (body: {
      default_language?: string;
      accounting_basis?: string;
      accounting_framework?: string;
      timezone?: string;
      fiscal_year_start_month?: number;
      require_journal_approval?: boolean;
    }) => api.updateOrganizationSettings(id!, body),
    onSuccess: () => {
      setErrorMsg(null);
      setNotice("Organization settings saved.");
      queryClient.invalidateQueries({ queryKey: ["organization", id] });
    },
    onError: (err) => {
      setErrorMsg(err instanceof ApiError ? err.message : "Failed to save settings");
    },
  });

  const archiveMutation = useMutation({
    mutationFn: () => api.archiveOrganization(id!),
    onSuccess: () => {
      setConfirmArchive(false);
      setNotice("Organization archived.");
      queryClient.invalidateQueries({ queryKey: ["organization", id] });
      queryClient.invalidateQueries({ queryKey: ["organizations"] });
    },
    onError: (err) => {
      setConfirmArchive(false);
      setErrorMsg(err instanceof ApiError ? err.message : "Failed to archive organization");
    },
  });

  if (isLoading || !org) {
    return <PageSkeleton />;
  }

  const effectiveName = name ?? org.name;
  const effectiveLegalName = legalName ?? org.legal_name;
  const effectiveTaxId = taxId ?? org.tax_id ?? "";
  const effectiveCountry = countryCode ?? org.country_code;
  const effectiveCurrency = functionalCurrency ?? org.functional_currency;

  const currencyChoices =
    currencies && currencies.length > 0
      ? currencies
      : [
          {
            code: org.functional_currency,
            name: org.functional_currency,
            symbol: "",
            decimal_places: 2,
            is_active: true,
          },
        ];

  const effectiveBasis = basis ?? org.settings.accounting_basis;
  const effectiveFramework = framework ?? org.settings.accounting_framework;
  const effectiveTimezone = timezone ?? org.settings.timezone;
  const effectiveLanguage = defaultLanguage ?? org.settings.default_language;
  const effectiveFiscalMonth = fiscalMonth ?? org.settings.fiscal_year_start_month;
  const effectiveApproval = requireApproval ?? org.settings.require_journal_approval;

  const canEdit = hasPermission("organization:update") && org.status === "active";

  return (
    <div className="space-y-6 animate-fade-up">
      <PageHeader
        breadcrumbs={[
          { label: "Companies", to: "/organizations" },
          { label: org.code },
        ]}
        title={org.name}
        subtitle={`${org.legal_name} · ${org.code} · ${org.functional_currency} (${org.country_code})`}
        badge={
          <Badge variant={statusBadgeVariant(org.status)} dot>
            {org.status}
          </Badge>
        }
        actions={
          <div className="flex flex-wrap items-center gap-2">
            <Link to="/organizations" className={buttonClasses("outline", "sm")}>
              <ArrowLeft className="w-3.5 h-3.5" />
              All Companies
            </Link>
            {org.status === "active" && activeOrgCtx && activeOrgCtx.activeOrgId !== org.id && (
              <Button
                size="sm"
                onClick={() => {
                  activeOrgCtx.setActiveOrgId(org.id);
                  navigate("/");
                }}
              >
                Work on This Company
                <ArrowRight className="w-3.5 h-3.5" />
              </Button>
            )}
            {org.status === "active" && hasPermission("organization:archive") && (
              <Button
                size="sm"
                variant="outline"
                className="text-rose-600 dark:text-rose-400 border-rose-200 dark:border-rose-500/30 hover:bg-rose-50 dark:hover:bg-rose-500/10"
                icon={<Archive className="w-3.5 h-3.5" />}
                onClick={() => setConfirmArchive(true)}
              >
                Archive Organization
              </Button>
            )}
          </div>
        }
      />

      {notice && <Alert tone="success">{notice}</Alert>}
      {errorMsg && <Alert tone="error">{errorMsg}</Alert>}

      <Card>
        <CardHeader
          title="Entity Profile"
          subtitle="Registered legal metadata and statutory identifiers"
          icon={<Building2 className="w-4 h-4" />}
        />
        <CardBody className="space-y-5">
          <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
            <Field label="Display Name">
              <Input
                type="text"
                value={effectiveName}
                onChange={(e) => setName(e.target.value)}
                disabled={!canEdit}
              />
            </Field>
            <Field label="Legal Name">
              <Input
                type="text"
                value={effectiveLegalName}
                onChange={(e) => setLegalName(e.target.value)}
                disabled={!canEdit}
              />
            </Field>
            <Field label="Tax ID / VAT / GST">
              <Input
                type="text"
                value={effectiveTaxId}
                onChange={(e) => setTaxId(e.target.value)}
                disabled={!canEdit}
                className="font-mono"
              />
            </Field>
            <Field label="Country Code (ISO-2)">
              <Input
                type="text"
                maxLength={2}
                value={effectiveCountry}
                onChange={(e) => setCountryCode(e.target.value.toUpperCase())}
                disabled={!canEdit}
                className="uppercase font-mono"
              />
            </Field>
            <Field label="Base / Functional Currency" className="md:col-span-2">
              <Select
                aria-label="Base Currency"
                value={effectiveCurrency}
                onChange={(e) => setFunctionalCurrency(e.target.value)}
                disabled={!canEdit}
                className="font-mono"
              >
                {currencyChoices.map((c) => (
                  <option key={c.code} value={c.code}>
                    {c.code} {c.name !== c.code ? `— ${c.name}` : ""}
                  </option>
                ))}
              </Select>
            </Field>
          </div>

          {canEdit && (
            <div className="flex justify-end">
              <Button
                variant="secondary"
                loading={profileMutation.isPending}
                onClick={() =>
                  profileMutation.mutate({
                    name: effectiveName,
                    legal_name: effectiveLegalName,
                    tax_id: effectiveTaxId || undefined,
                    country_code: effectiveCountry,
                    ...(effectiveCurrency !== org.functional_currency
                      ? { functional_currency: effectiveCurrency }
                      : {}),
                  })
                }
              >
                {profileMutation.isPending ? "Saving..." : "Update Profile"}
              </Button>
            </div>
          )}
        </CardBody>
      </Card>

      <Card>
        <CardHeader
          title="Accounting & Localization Settings"
          subtitle="Framework policies, fiscal calendar, default locale, and approval controls"
          icon={<Settings2 className="w-4 h-4" />}
        />
        <CardBody className="space-y-5">
          <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
            <Field label="Accounting Basis">
              <Select
                value={effectiveBasis}
                onChange={(e) => setBasis(e.target.value)}
                disabled={!hasPermission("organization:update")}
              >
                <option value="accrual">Accrual</option>
                <option value="cash">Cash</option>
              </Select>
            </Field>

            <Field label="Accounting Framework">
              <Select
                value={effectiveFramework}
                onChange={(e) => setFramework(e.target.value)}
                disabled={!hasPermission("organization:update")}
              >
                <option value="ifrs">IFRS</option>
                <option value="ifrs_sme">IFRS for SMEs</option>
                <option value="us_gaap">US GAAP</option>
                <option value="local">Local GAAP</option>
              </Select>
            </Field>

            <Field label="Timezone">
              <Input
                type="text"
                value={effectiveTimezone}
                onChange={(e) => setTimezone(e.target.value)}
                disabled={!hasPermission("organization:update")}
              />
            </Field>

            <Field label="Default Language">
              <Select
                value={effectiveLanguage}
                onChange={(e) => setDefaultLanguage(e.target.value)}
                disabled={!hasPermission("organization:update")}
              >
                <option value="en">English (en)</option>
                <option value="ar">Arabic (ar)</option>
                <option value="es">Spanish (es)</option>
                <option value="fr">French (fr)</option>
                <option value="hi">Hindi (hi)</option>
              </Select>
            </Field>

            <Field label="Fiscal Year Start Month">
              <Input
                type="number"
                min={1}
                max={12}
                value={effectiveFiscalMonth}
                onChange={(e) => setFiscalMonth(Number(e.target.value))}
                disabled={!hasPermission("organization:update")}
              />
            </Field>

            <div className="pt-5">
              <Checkbox
                id="requireApproval"
                checked={effectiveApproval}
                onChange={(e) => setRequireApproval(e.target.checked)}
                disabled={!hasPermission("organization:update")}
                label="Require approval before posting journal entries"
                hint="Enforces maker-checker separation before hitting General Ledger"
              />
            </div>
          </div>

          {hasPermission("organization:update") && (
            <div className="flex justify-end">
              <Button
                loading={settingsMutation.isPending}
                onClick={() =>
                  settingsMutation.mutate({
                    default_language: effectiveLanguage,
                    accounting_basis: effectiveBasis,
                    accounting_framework: effectiveFramework,
                    timezone: effectiveTimezone,
                    fiscal_year_start_month: effectiveFiscalMonth,
                    require_journal_approval: effectiveApproval,
                  })
                }
              >
                {settingsMutation.isPending ? "Saving..." : "Save Settings"}
              </Button>
            </div>
          )}
        </CardBody>
      </Card>

      <ConfirmDialog
        open={confirmArchive}
        onClose={() => setConfirmArchive(false)}
        onConfirm={() => archiveMutation.mutate()}
        loading={archiveMutation.isPending}
        title="Archive Organization?"
        message={`Archiving ${org.name} (${org.code}) prevents new transactions while keeping posted accounting records immutable and auditable.`}
        confirmLabel="Archive Organization"
      />
    </div>
  );
}
