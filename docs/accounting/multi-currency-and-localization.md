# Multi-Currency & Localization Architecture

## Multi-Currency Accounting

1. **ISO 4217 Currency Registry (`currencies`)**: Seeded with `USD`, `EUR`, `GBP`, `INR`, `AED`, `JPY`, `CAD`, `AUD`, `CHF`, `SGD`, `SAR`, `CNY`, `HKD`, `SEK`, `NZD`, `BRL`, `MXN`, `ZAR`.
2. **Historical Exchange Rates (`exchange_rates`)**:
   - Stores dated `spot`, `daily`, `monthly`, `manual`, and `closing` rates with `NUMERIC(28, 10)` precision.
   - `CurrencyService::resolve_rate_internal` resolves direct organization-specific or tenant-wide rates on or before `effective_date`, falling back to exact `1 / rate` inverse calculation.
   - Posted `journal_entries` persist `currency_code`, `exchange_rate`, `exchange_rate_date`, and `exchange_rate_source`, preserving historical rates permanently.
3. **Foreign Currency Revaluation (`currency_revaluations`)**:
   - `CurrencyService::revalue` evaluates open foreign-currency asset/liability ledger balances against the `closing_rate` and atomically posts a balanced double-entry journal to `4910 Unrealized FX Gain` (`other_income`) or `6910 Unrealized FX Loss` (`other_expenses`).

## Multi-Language & Regional Formatting

- **UI Localization (`frontend/src/localization/translations.ts`)**: Full translation parity across **English (`en`)**, **Arabic (`ar`, automatic RTL `dir="rtl"`)**, **Spanish (`es`)**, **French (`fr`)**, and **Hindi (`hi`)**.
- **User Preference Persistence**: `PATCH /api/v1/auth/me/preferences` persists each user's `preferred_language` in PostgreSQL.
- **Regional Display Formatting**: `organization_settings` stores `default_language`, `timezone`, `date_format`, `number_format`, `decimal_separator`, `thousands_separator`, `currency_symbol_position`, `first_day_of_week`, and `reporting_currency`. Canonical database values remain language-independent.
