# Financial Reporting & Multi-Format Export Engine

Implemented in `backend/src/modules/reporting/service.rs` and `backend/src/common/export.rs`. All figures are calculated strictly in Rust from posted General Ledger journal lines (`je.status IN ('posted', 'reversed')`) using exact `rust_decimal::Decimal` arithmetic.

---

## 1. Centralized Reporting Functions (`ReportingService`)

- **`ReportingService::profit_and_loss(pool, ctx, org_id, query: ProfitAndLossQuery) -> Result<ProfitAndLossReport, AppError>`**:
  - Aggregates posted net movements per account over `[from_date, to_date]` across `revenue`, `cost_of_goods_sold`, `expenses`, `other_income`, and `other_expenses`.
  - Computes:
    - `gross_profit = total_revenue - total_cogs`
    - `gross_margin_percent = (gross_profit / total_revenue * 100).round_dp(2)` (when revenue > 0)
    - `operating_income = gross_profit - total_operating_expenses`
    - `net_profit = operating_income + total_other_income - total_other_expenses`
  - Supports optional `[compare_from_date, compare_to_date]` comparative column & variance (`amount - comparative_amount`), `% of revenue`, and `reporting_currency` translation via `CurrencyService::resolve_rate_internal`.

- **`ReportingService::balance_sheet(pool, ctx, org_id, query: BalanceSheetQuery) -> Result<BalanceSheetReport, AppError>`**:
  - Computes cumulative posted balances `<= as_of_date` grouped by Current Assets, Non-Current Assets, Current Liabilities, Non-Current Liabilities, and Equity (`reporting_classification` / `account_type`).
  - Automatically includes cumulative Net Income (`total_revenue + other_income - cogs - expenses - other_expenses <= as_of_date`) as `current_period_earnings` (`NET_INCOME`).
  - Enforces accounting identity `is_balanced = (total_assets == total_liabilities + total_equity)`.

- **`ReportingService::cash_flow(pool, ctx, org_id, query: CashFlowQuery) -> Result<CashFlowReport, AppError>`**:
  - Supports both `method = "indirect"` and `method = "direct"`:
    - **Indirect**: Starts from `net_profit` for `[from_date, to_date]`, adds working-capital deltas (Receivables, Inventory/Prepaid, Payables/Accrued), Investing movements (Non-Current Asset deltas), and Financing movements (Long-Term Liabilities & Equity deltas).
    - **Direct**: Categorizes counter-lines of posted journals touching cash/bank accounts (`code LIKE '10%' OR reporting_classification ILIKE '%cash%'`) directly into Operating, Investing, and Financing cash inflows/outflows.
  - Verifies `reconciles_to_cash = (opening_cash_balance + net_change_in_cash == closing_cash_balance)`.

- **`ReportingService::ledger_activity(pool, ctx, org_id, query: LedgerActivityQuery) -> Result<LedgerActivityReport, AppError>`**:
  - Aggregates per-ledger activity across `chart_of_accounts` for `[from_date, to_date]`: prior opening balance, `COUNT(DISTINCT je.id)` (`transaction_count`), `COUNT(jl.id)` (`journal_line_count`), period debits/credits, signed `net_change`, `closing_balance`, and `last_transaction_date`, with `account_type`, `search`, `include_zero_activity`, and `reporting_currency` translation (`compute_ledger_balances`).

- **`ReportingService::export_report(pool, ctx, org_id, query: ExportReportQuery) -> Result<ExportedFile, AppError>`**:
  - Exports `profit_and_loss`, `balance_sheet`, `cash_flow`, `trial_balance`, `ledger_summary`, `ar_aging`, or `ap_aging` into `csv` (`render_csv`), `xlsx` (`render_xlsx`), `pdf` (`render_pdf`), or `json` (`serde_json::to_vec_pretty`).
  - Preserves report title, organization name/code, period/as-of date, currency code, and UTC generation timestamp.
