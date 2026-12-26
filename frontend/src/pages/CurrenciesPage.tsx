import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { ArrowRightLeft, Coins, Plus, RefreshCw } from "lucide-react";
import { api, ApiError } from "../services/api";
import { useActiveOrg } from "../hooks/useActiveOrg";
import { useAuth } from "../hooks/useAuth";
import { useI18n } from "../hooks/useI18n";
import type { ConvertCurrencyResponse } from "../types/api";

export function CurrenciesPage() {
  const { activeOrg, activeOrgId } = useActiveOrg();
  const { hasPermission } = useAuth();
  const { t } = useI18n();
  const queryClient = useQueryClient();

  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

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

  // Revaluation state
  const [revalCurrency, setRevalCurrency] = useState("EUR");
  const [revalDate, setRevalDate] = useState("2026-12-26");
  const [closingRate, setClosingRate] = useState("");

  const { data: currencies } = useQuery({
    queryKey: ["currencies"],
    queryFn: api.listCurrencies,
  });

  const { data: rates } = useQuery({
    queryKey: ["exchange-rates", activeOrgId],
    queryFn: () => api.listExchangeRates(activeOrgId!),
    enabled: Boolean(activeOrgId),
  });

  const { data: revaluations } = useQuery({
    queryKey: ["revaluations", activeOrgId],
    queryFn: () => api.listRevaluations(activeOrgId!),
    enabled: Boolean(activeOrgId),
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
      <div className="p-8 bg-white rounded-xl border border-slate-200 text-sm text-slate-500">
        Select an active organization to manage multi-currency rates and FX revaluations.
      </div>
    );
  }

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-bold text-slate-900">{t.currencies.title}</h1>
        <p className="text-sm text-slate-500 mt-1">
          {activeOrg?.name} · Functional Currency:{" "}
          <span className="font-semibold text-slate-800">{activeOrg?.functional_currency}</span> —{" "}
          {t.currencies.subtitle}
        </p>
      </div>

      {notice && (
        <div className="p-3 rounded-lg bg-emerald-50 border border-emerald-200 text-sm text-emerald-800">
          {notice}
        </div>
      )}
      {errorMsg && (
        <div className="p-3 rounded-lg bg-red-50 border border-red-200 text-sm text-red-700">
          {errorMsg}
        </div>
      )}

      <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
        <div className="bg-white rounded-xl border border-slate-200 p-6 space-y-4">
          <h2 className="text-base font-semibold text-slate-900 flex items-center gap-2">
            <ArrowRightLeft className="w-4 h-4 text-brand-600" />
            {t.currencies.converter}
          </h2>
          <div className="grid grid-cols-3 gap-3">
            <input
              type="text"
              value={convAmount}
              onChange={(e) => setConvAmount(e.target.value)}
              className="px-3 py-2 border border-slate-300 rounded-lg text-sm font-mono"
            />
            <select
              value={convFrom}
              onChange={(e) => setConvFrom(e.target.value)}
              className="px-3 py-2 border border-slate-300 rounded-lg text-sm bg-white"
            >
              {currencies?.map((c) => (
                <option key={c.code} value={c.code}>
                  {c.code}
                </option>
              ))}
            </select>
            <select
              value={convTo}
              onChange={(e) => setConvTo(e.target.value)}
              className="px-3 py-2 border border-slate-300 rounded-lg text-sm bg-white"
            >
              {currencies?.map((c) => (
                <option key={c.code} value={c.code}>
                  {c.code}
                </option>
              ))}
            </select>
          </div>

          <div className="flex items-center justify-between">
            <button
              type="button"
              disabled={convertMutation.isPending}
              onClick={() => convertMutation.mutate()}
              className="px-4 py-2 rounded-lg bg-brand-600 hover:bg-brand-700 text-white text-sm font-medium"
            >
              Convert
            </button>
            {convResult && (
              <div className="text-right">
                <div className="text-lg font-bold font-mono text-slate-900">
                  {convResult.converted_amount} {convResult.to_currency}
                </div>
                <div className="text-xs text-slate-500">
                  Rate {convResult.rate_used} ({convResult.effective_date} · {convResult.source})
                </div>
              </div>
            )}
          </div>
        </div>

        {hasPermission("currency:manage") && (
          <div className="bg-white rounded-xl border border-slate-200 p-6 space-y-4">
            <h2 className="text-base font-semibold text-slate-900 flex items-center gap-2">
              <RefreshCw className="w-4 h-4 text-emerald-600" />
              {t.currencies.revaluation}
            </h2>
            <div className="grid grid-cols-3 gap-3">
              <select
                value={revalCurrency}
                onChange={(e) => setRevalCurrency(e.target.value)}
                className="px-3 py-2 border border-slate-300 rounded-lg text-sm bg-white"
              >
                {currencies
                  ?.filter((c) => c.code !== activeOrg?.functional_currency)
                  .map((c) => (
                    <option key={c.code} value={c.code}>
                      {c.code}
                    </option>
                  ))}
              </select>
              <input
                type="date"
                value={revalDate}
                onChange={(e) => setRevalDate(e.target.value)}
                className="px-3 py-2 border border-slate-300 rounded-lg text-sm"
              />
              <input
                type="text"
                value={closingRate}
                onChange={(e) => setClosingRate(e.target.value)}
                placeholder="Closing rate (auto)"
                className="px-3 py-2 border border-slate-300 rounded-lg text-sm font-mono"
              />
            </div>
            <button
              type="button"
              disabled={revalMutation.isPending}
              onClick={() => revalMutation.mutate()}
              className="px-4 py-2 rounded-lg bg-slate-900 hover:bg-slate-800 text-white text-sm font-medium"
            >
              {t.currencies.runRevaluation}
            </button>
          </div>
        )}
      </div>

      {hasPermission("currency:manage") && (
        <div className="bg-white rounded-xl border border-slate-200 p-6 space-y-4">
          <h2 className="text-base font-semibold text-slate-900 flex items-center gap-2">
            <Plus className="w-4 h-4 text-brand-600" />
            {t.currencies.addRate}
          </h2>
          <div className="grid grid-cols-1 md:grid-cols-6 gap-3">
            <select
              value={fromCurrency}
              onChange={(e) => setFromCurrency(e.target.value)}
              className="px-3 py-2 border border-slate-300 rounded-lg text-sm bg-white"
            >
              {currencies?.map((c) => (
                <option key={c.code} value={c.code}>
                  From: {c.code}
                </option>
              ))}
            </select>
            <select
              value={toCurrency}
              onChange={(e) => setToCurrency(e.target.value)}
              className="px-3 py-2 border border-slate-300 rounded-lg text-sm bg-white"
            >
              {currencies?.map((c) => (
                <option key={c.code} value={c.code}>
                  To: {c.code}
                </option>
              ))}
            </select>
            <input
              type="text"
              value={rateValue}
              onChange={(e) => setRateValue(e.target.value)}
              placeholder="1.0850"
              className="px-3 py-2 border border-slate-300 rounded-lg text-sm font-mono"
            />
            <input
              type="date"
              value={effectiveDate}
              onChange={(e) => setEffectiveDate(e.target.value)}
              className="px-3 py-2 border border-slate-300 rounded-lg text-sm"
            />
            <select
              value={rateType}
              onChange={(e) => setRateType(e.target.value)}
              className="px-3 py-2 border border-slate-300 rounded-lg text-sm bg-white"
            >
              <option value="spot">Spot</option>
              <option value="daily">Daily</option>
              <option value="monthly">Monthly</option>
              <option value="closing">Closing</option>
            </select>
            <button
              type="button"
              disabled={rateMutation.isPending}
              onClick={() => rateMutation.mutate()}
              className="px-4 py-2 rounded-lg bg-brand-600 hover:bg-brand-700 text-white text-sm font-medium"
            >
              Save Rate
            </button>
          </div>
        </div>
      )}

      <div className="bg-white rounded-xl border border-slate-200 overflow-hidden">
        <div className="px-6 py-4 border-b border-slate-200 font-semibold text-slate-900 flex items-center gap-2">
          <Coins className="w-4 h-4 text-slate-500" />
          Historical & Active Exchange Rates
        </div>
        <table className="w-full text-sm text-left">
          <thead className="bg-slate-50 border-b border-slate-200 text-slate-600">
            <tr>
              <th className="px-5 py-3 font-medium">Pair</th>
              <th className="px-5 py-3 font-medium text-right">Rate</th>
              <th className="px-5 py-3 font-medium">Effective Date</th>
              <th className="px-5 py-3 font-medium">Type</th>
              <th className="px-5 py-3 font-medium">Source</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-100">
            {rates?.map((r) => (
              <tr key={r.id}>
                <td className="px-5 py-3 font-mono font-semibold text-slate-900">
                  {r.from_currency} → {r.to_currency}
                </td>
                <td className="px-5 py-3 font-mono text-right">{r.rate}</td>
                <td className="px-5 py-3 text-xs text-slate-600">{r.effective_date}</td>
                <td className="px-5 py-3 text-xs capitalize">{r.rate_type}</td>
                <td className="px-5 py-3 text-xs text-slate-500">{r.source}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>

      {revaluations && revaluations.length > 0 && (
        <div className="bg-white rounded-xl border border-slate-200 overflow-hidden">
          <div className="px-6 py-4 border-b border-slate-200 font-semibold text-slate-900">
            FX Revaluation History
          </div>
          <table className="w-full text-sm text-left">
            <thead className="bg-slate-50 border-b border-slate-200 text-slate-600">
              <tr>
                <th className="px-5 py-3 font-medium">Date</th>
                <th className="px-5 py-3 font-medium">Pair</th>
                <th className="px-5 py-3 font-medium text-right">Closing Rate</th>
                <th className="px-5 py-3 font-medium text-right">Unrealized FX Gain / Loss</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100">
              {revaluations.map((rv) => (
                <tr key={rv.id}>
                  <td className="px-5 py-3 text-xs text-slate-600">{rv.revaluation_date}</td>
                  <td className="px-5 py-3 font-mono font-medium">
                    {rv.foreign_currency} → {rv.functional_currency}
                  </td>
                  <td className="px-5 py-3 font-mono text-right">{rv.closing_rate}</td>
                  <td className="px-5 py-3 font-mono text-right font-semibold">
                    {rv.unrealized_gain_loss} {rv.functional_currency}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
}
