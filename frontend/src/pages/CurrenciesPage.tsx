import { useEffect, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { ArrowRightLeft, Coins, Plus, RefreshCw } from "lucide-react";
import { api, ApiError } from "../services/api";
import { useActiveOrg } from "../hooks/useActiveOrg";
import { useAuth } from "../hooks/useAuth";
import { useI18n } from "../hooks/useI18n";
import type {
  ConvertCurrencyResponse,
  CurrencyRevaluation,
  ExchangeRate,
} from "../types/api";
import {
  Alert,
  Badge,
  Button,
  Card,
  CardBody,
  CardHeader,
  DataTable,
  Field,
  Input,
  NoActiveOrgCard,
  PageHeader,
  Select,
} from "../components/ui";

export function CurrenciesPage() {
  const { activeOrg, activeOrgId } = useActiveOrg();
  const { hasPermission } = useAuth();
  const { t } = useI18n();
  const queryClient = useQueryClient();

  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [selectedBaseCurrency, setSelectedBaseCurrency] = useState(
    activeOrg?.functional_currency ?? "USD"
  );

  // Add rate state
  const [fromCurrency, setFromCurrency] = useState(
    activeOrg?.functional_currency === "EUR" ? "USD" : "EUR"
  );
  const [toCurrency, setToCurrency] = useState(activeOrg?.functional_currency ?? "USD");
  const [rateValue, setRateValue] = useState("1.0850");
  const [effectiveDate, setEffectiveDate] = useState("2026-12-26");
  const [rateType, setRateType] = useState("spot");

  // Converter state
  const [convAmount, setConvAmount] = useState("1000.00");
  const [convFrom, setConvFrom] = useState(
    activeOrg?.functional_currency === "EUR" ? "USD" : "EUR"
  );
  const [convTo, setConvTo] = useState(activeOrg?.functional_currency ?? "USD");
  const [convResult, setConvResult] = useState<ConvertCurrencyResponse | null>(null);

  useEffect(() => {
    if (activeOrg?.functional_currency) {
      setSelectedBaseCurrency(activeOrg.functional_currency);
      setToCurrency(activeOrg.functional_currency);
      setConvTo(activeOrg.functional_currency);
      setFromCurrency(activeOrg.functional_currency === "EUR" ? "USD" : "EUR");
      setConvFrom(activeOrg.functional_currency === "EUR" ? "USD" : "EUR");
    }
  }, [activeOrg?.functional_currency]);

  // Revaluation state
  const [revalCurrency, setRevalCurrency] = useState("EUR");
  const [revalDate, setRevalDate] = useState("2026-12-26");
  const [closingRate, setClosingRate] = useState("");

  const { data: currencies } = useQuery({
    queryKey: ["currencies"],
    queryFn: api.listCurrencies,
  });

  const { data: rates, isLoading: ratesLoading } = useQuery({
    queryKey: ["exchange-rates", activeOrgId],
    queryFn: () => api.listExchangeRates(activeOrgId!),
    enabled: Boolean(activeOrgId),
  });

  const { data: revaluations } = useQuery({
    queryKey: ["revaluations", activeOrgId],
    queryFn: () => api.listRevaluations(activeOrgId!),
    enabled: Boolean(activeOrgId),
  });

  const baseCurrencyMutation = useMutation({
    mutationFn: (currencyCode: string) =>
      api.updateOrganization(activeOrgId!, { functional_currency: currencyCode }),
    onSuccess: (updated) => {
      setErrorMsg(null);
      setNotice(`Base currency updated to ${updated.functional_currency}.`);
      queryClient.invalidateQueries({ queryKey: ["organizations"] });
      queryClient.invalidateQueries({ queryKey: ["organization", activeOrgId] });
      queryClient.invalidateQueries({ queryKey: ["accounting-summary", activeOrgId] });
      queryClient.invalidateQueries({ queryKey: ["exchange-rates", activeOrgId] });
      queryClient.invalidateQueries({ queryKey: ["revaluations", activeOrgId] });
    },
    onError: (err) =>
      setErrorMsg(err instanceof ApiError ? err.message : "Failed to update base currency"),
  });

  const rateMutation = useMutation({
    mutationFn: () =>
      api.setExchangeRate(activeOrgId!, {
        from_currency: fromCurrency,
        to_currency: toCurrency,
        rate: rateValue,
        effective_date: effectiveDate,
        rate_type: rateType,
      }),
    onSuccess: () => {
      setErrorMsg(null);
      setNotice("Exchange rate recorded.");
      queryClient.invalidateQueries({ queryKey: ["exchange-rates", activeOrgId] });
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Failed to save rate"),
  });

  const convertMutation = useMutation({
    mutationFn: () =>
      api.convertCurrency(activeOrgId!, {
        amount: convAmount,
        from_currency: convFrom,
        to_currency: convTo,
      }),
    onSuccess: (res) => {
      setErrorMsg(null);
      setConvResult(res);
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Conversion failed"),
  });

  const revalMutation = useMutation({
    mutationFn: () =>
      api.runRevaluation(activeOrgId!, {
        foreign_currency: revalCurrency,
        revaluation_date: revalDate,
        closing_rate: closingRate.trim() || undefined,
      }),
    onSuccess: (res) => {
      setErrorMsg(null);
      setNotice(
        `Revaluation completed: unrealized gain/loss ${res.unrealized_gain_loss} ${res.functional_currency}`
      );
      queryClient.invalidateQueries({ queryKey: ["revaluations", activeOrgId] });
      queryClient.invalidateQueries({ queryKey: ["journals", activeOrgId] });
      queryClient.invalidateQueries({ queryKey: ["trial-balance", activeOrgId] });
      queryClient.invalidateQueries({ queryKey: ["accounting-summary", activeOrgId] });
    },
    onError: (err) => setErrorMsg(err instanceof ApiError ? err.message : "Revaluation failed"),
  });

  if (!activeOrgId) {
    return (
      <NoActiveOrgCard description="Select an active organization to manage multi-currency rates and FX revaluations." />
    );
  }

  return (
    <div className="space-y-6 animate-fade-up">
      <PageHeader
        title={t.currencies.title}
        subtitle={`${activeOrg?.name ?? ""} — ${t.currencies.subtitle}`}
        badge={
          <Badge variant="brand" dot>
            Base: {activeOrg?.functional_currency}
          </Badge>
        }
      />

      {notice && <Alert tone="success">{notice}</Alert>}
      {errorMsg && <Alert tone="error">{errorMsg}</Alert>}

      <Card>
        <CardHeader
          title="Company Base Currency"
          subtitle="Change the default functional and reporting currency used across ledgers, dashboards, and FX conversions"
          icon={<Coins className="w-4 h-4" />}
          action={
            <Badge variant="brand" dot>
              Current: {activeOrg?.functional_currency}
            </Badge>
          }
        />
        <CardBody>
          <div className="flex flex-wrap items-end gap-4">
            <Field label="Select Base Currency" className="w-full sm:w-72">
              <Select
                aria-label="Base Currency"
                value={selectedBaseCurrency}
                onChange={(e) => setSelectedBaseCurrency(e.target.value)}
                disabled={!hasPermission("organization:update")}
                className="font-mono"
              >
                {(currencies ?? []).map((c) => (
                  <option key={c.code} value={c.code}>
                    {c.code} — {c.name} ({c.symbol})
                  </option>
                ))}
              </Select>
            </Field>
            {hasPermission("organization:update") && (
              <Button
                loading={baseCurrencyMutation.isPending}
                disabled={selectedBaseCurrency === activeOrg?.functional_currency}
                onClick={() => baseCurrencyMutation.mutate(selectedBaseCurrency)}
              >
                {baseCurrencyMutation.isPending ? "Updating..." : "Update Base Currency"}
              </Button>
            )}
          </div>
        </CardBody>
      </Card>

      <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
        <Card>
          <CardHeader
            title={t.currencies.converter}
            subtitle="Deterministic conversion using effective organization FX rates"
            icon={<ArrowRightLeft className="w-4 h-4" />}
          />
          <CardBody className="space-y-4">
            <div className="grid grid-cols-3 gap-3">
              <Field label="Amount">
                <Input
                  type="text"
                  value={convAmount}
                  onChange={(e) => setConvAmount(e.target.value)}
                  className="font-mono"
                />
              </Field>
              <Field label="From">
                <Select value={convFrom} onChange={(e) => setConvFrom(e.target.value)}>
                  {currencies?.map((c) => (
                    <option key={c.code} value={c.code}>
                      {c.code}
                    </option>
                  ))}
                </Select>
              </Field>
              <Field label="To">
                <Select value={convTo} onChange={(e) => setConvTo(e.target.value)}>
                  {currencies?.map((c) => (
                    <option key={c.code} value={c.code}>
                      {c.code}
                    </option>
                  ))}
                </Select>
              </Field>
            </div>

            <div className="flex flex-wrap items-center justify-between gap-3 pt-1">
              <Button loading={convertMutation.isPending} onClick={() => convertMutation.mutate()}>
                Convert
              </Button>
              {convResult && (
                <div className="text-right">
                  <div className="text-lg font-bold font-mono text-[var(--text-primary)] tabular-nums">
                    {convResult.converted_amount} {convResult.to_currency}
                  </div>
                  <div className="text-xs text-[var(--text-muted)] font-mono">
                    Rate {convResult.rate_used} ({convResult.effective_date} · {convResult.source})
                  </div>
                </div>
              )}
            </div>
          </CardBody>
        </Card>

        {hasPermission("currency:manage") && (
          <Card>
            <CardHeader
              title={t.currencies.revaluation}
              subtitle="Recognize unrealized FX gains/losses at closing rate into GL"
              icon={<RefreshCw className="w-4 h-4" />}
            />
            <CardBody className="space-y-4">
              <div className="grid grid-cols-1 sm:grid-cols-3 gap-3">
                <Field label="Foreign Currency">
                  <Select value={revalCurrency} onChange={(e) => setRevalCurrency(e.target.value)}>
                    {currencies
                      ?.filter((c) => c.code !== activeOrg?.functional_currency)
                      .map((c) => (
                        <option key={c.code} value={c.code}>
                          {c.code}
                        </option>
                      ))}
                  </Select>
                </Field>
                <Field label="Revaluation Date">
                  <Input
                    type="date"
                    value={revalDate}
                    onChange={(e) => setRevalDate(e.target.value)}
                  />
                </Field>
                <Field label="Closing Rate">
                  <Input
                    type="text"
                    value={closingRate}
                    onChange={(e) => setClosingRate(e.target.value)}
                    placeholder="Closing rate (auto)"
                    className="font-mono"
                  />
                </Field>
              </div>
              <Button
                variant="secondary"
                loading={revalMutation.isPending}
                onClick={() => revalMutation.mutate()}
                icon={<RefreshCw className="w-3.5 h-3.5" />}
              >
                {t.currencies.runRevaluation}
              </Button>
            </CardBody>
          </Card>
        )}
      </div>

      {hasPermission("currency:manage") && (
        <Card>
          <CardHeader
            title={t.currencies.addRate}
            subtitle="Record spot, daily, monthly, or closing exchange rates"
            icon={<Plus className="w-4 h-4" />}
          />
          <CardBody>
            <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-6 gap-3 items-end">
              <Field label="From">
                <Select value={fromCurrency} onChange={(e) => setFromCurrency(e.target.value)}>
                  {currencies?.map((c) => (
                    <option key={c.code} value={c.code}>
                      From: {c.code}
                    </option>
                  ))}
                </Select>
              </Field>
              <Field label="To">
                <Select value={toCurrency} onChange={(e) => setToCurrency(e.target.value)}>
                  {currencies?.map((c) => (
                    <option key={c.code} value={c.code}>
                      To: {c.code}
                    </option>
                  ))}
                </Select>
              </Field>
              <Field label="Rate">
                <Input
                  type="text"
                  value={rateValue}
                  onChange={(e) => setRateValue(e.target.value)}
                  placeholder="1.0850"
                  className="font-mono"
                />
              </Field>
              <Field label="Effective Date">
                <Input
                  type="date"
                  value={effectiveDate}
                  onChange={(e) => setEffectiveDate(e.target.value)}
                />
              </Field>
              <Field label="Rate Type">
                <Select value={rateType} onChange={(e) => setRateType(e.target.value)}>
                  <option value="spot">Spot</option>
                  <option value="daily">Daily</option>
                  <option value="monthly">Monthly</option>
                  <option value="closing">Closing</option>
                </Select>
              </Field>
              <Button loading={rateMutation.isPending} onClick={() => rateMutation.mutate()}>
                Save Rate
              </Button>
            </div>
          </CardBody>
        </Card>
      )}

      <DataTable<ExchangeRate>
        data={rates ?? []}
        rowKey={(r) => r.id}
        loading={ratesLoading}
        searchPlaceholder="Filter exchange rate history..."
        searchFilter={(r, q) =>
          `${r.from_currency} ${r.to_currency} ${r.rate_type} ${r.source}`.toLowerCase().includes(q)
        }
        emptyIcon={<Coins className="w-5 h-5" />}
        emptyTitle="No exchange rates recorded yet"
        columns={[
          {
            key: "pair",
            header: "Pair",
            sortValue: (r) => `${r.from_currency}-${r.to_currency}`,
            render: (r) => (
              <span className="font-mono font-semibold text-[var(--text-primary)]">
                {r.from_currency} → {r.to_currency}
              </span>
            ),
          },
          {
            key: "rate",
            header: "Rate",
            align: "right",
            sortValue: (r) => Number(r.rate),
            render: (r) => <span className="font-mono tabular-nums">{r.rate}</span>,
          },
          {
            key: "date",
            header: "Effective Date",
            sortValue: (r) => r.effective_date,
            render: (r) => (
              <span className="font-mono text-xs text-[var(--text-secondary)]">
                {r.effective_date}
              </span>
            ),
          },
          {
            key: "type",
            header: "Type",
            render: (r) => <Badge variant="neutral">{r.rate_type}</Badge>,
          },
          {
            key: "source",
            header: "Source",
            render: (r) => (
              <span className="text-xs font-mono text-[var(--text-muted)]">{r.source}</span>
            ),
          },
        ]}
      />

      {revaluations && revaluations.length > 0 && (
        <DataTable<CurrencyRevaluation>
          data={revaluations}
          rowKey={(rv) => rv.id}
          hideToolbar
          columns={[
            {
              key: "date",
              header: "Revaluation Date",
              sortValue: (rv) => rv.revaluation_date,
              render: (rv) => (
                <span className="font-mono text-xs text-[var(--text-secondary)]">
                  {rv.revaluation_date}
                </span>
              ),
            },
            {
              key: "pair",
              header: "Currency Pair",
              render: (rv) => (
                <span className="font-mono font-medium">
                  {rv.foreign_currency} → {rv.functional_currency}
                </span>
              ),
            },
            {
              key: "closing_rate",
              header: "Closing Rate",
              align: "right",
              render: (rv) => <span className="font-mono tabular-nums">{rv.closing_rate}</span>,
            },
            {
              key: "fx",
              header: "Unrealized FX Gain / Loss",
              align: "right",
              render: (rv) => (
                <span className="font-mono font-semibold tabular-nums">
                  {rv.unrealized_gain_loss} {rv.functional_currency}
                </span>
              ),
            },
          ]}
        />
      )}
    </div>
  );
}
