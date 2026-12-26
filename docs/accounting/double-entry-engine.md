# Double-Entry Accounting Engine (Core Ledger)

## 1. Core Invariants & Precision

1. **Exact Decimal Precision**: All monetary amounts use `rust_decimal::Decimal` in Rust and `NUMERIC(19, 4)` in PostgreSQL (`NUMERIC(28, 10)` for exchange rates). Floating-point arithmetic is never permitted.
2. **Two-Layer Double-Entry Enforcement**:
   - **Application Layer (`validate_double_entry_lines`)**: Rejects journals with `< 2` lines, negative/zero/two-sided lines, `exchange_rate <= 0`, unbalanced transaction amounts (`SUM(debit) != SUM(credit)`), or unbalanced functional amounts (`SUM(functional_debit) != SUM(functional_credit)`).
   - **Database Layer (`migrations/0007_create_core_accounting.sql`)**: `CHECK` constraints on `journal_lines` (`(debit_amount > 0 AND credit_amount = 0) OR (credit_amount > 0 AND debit_amount = 0)`) and PostgreSQL `BEFORE INSERT/UPDATE/DELETE` triggers (`trigger_enforce_journal_invariants` and `trigger_protect_posted_journal_lines`) independently verify debits == credits, open accounting period status, and posted entry immutability.

---

## 2. Chart of Accounts (`backend/src/modules/chart_of_accounts/service.rs`)

- **`normal_balance_for_type(account_type)`**:
  - `assets`, `expenses`, `cost_of_goods_sold`, `other_expenses` → `"debit"`
  - `liabilities`, `equity`, `revenue`, `other_income` → `"credit"`
- **`compute_net_balance(normal_balance, opening, debits, credits)`**:
  - `debit` normal: `opening + debits - credits`
  - `credit` normal: `opening + credits - debits`
- **`ChartOfAccountsService`**:
  - `list`, `get`, `get_hierarchy` (recursive parent-child tree), `get_balance` (aggregated from posted/reversed `journal_lines`), `create`, `update`, `archive` (blocked if linked to journal activity or active children), `apply_template` (`ifrs_standard` or `us_gaap_standard`).

---

## 3. Accounting Periods (`backend/src/modules/accounting_periods/service.rs`)

- **`AccountingPeriodService`**:
  - `list`, `create` (checks non-overlapping dates within organization), `generate_fiscal_year` (generates 12 monthly open periods `YYYY-01`..`YYYY-12`), `lock` (`locked`), `close` (`closed`), `reopen` (`open`).
  - Journal posting (`JournalService::resolve_period_tx`) resolves the matching period for `posting_date` and rejects posting into `locked` or `closed` periods.

---

## 4. Journal Entries & System Posting (`backend/src/modules/journal_entries/service.rs`)

- **Lifecycle States**: `draft` → `pending_approval` → `approved` → `posted` → `reversed`.
- **`JournalService` Public & Internal Functions**:
  - `list`, `get`: Filtered/paginated retrieval of `JournalEntry` + ordered `JournalLine` items.
  - `create`: Validates lines & FX rate, resolves open period, inserts `draft` header + lines, writes `audit_logs`.
  - `update` & `delete_draft`: Permitted exclusively on `draft` or `pending_approval` entries.
  - `validate`: Non-mutating validation returning `JournalValidationResult` (balance check, account active/currency checks, period open check).
  - `submit`: `draft` → `pending_approval`.
  - `approve`: `draft` | `pending_approval` → `approved`.
  - `post`: Enforces `organization_settings.require_journal_approval` (when `true`, requires `approved`), validates double-entry & open period, freezes historical FX rate/source, sets `status = 'posted'`.
  - `post_system_journal_tx(tx, ctx, org_id, params: SystemJournalParams)`: Atomic transactional posting engine invoked by AP/AR invoicing, payments, bank adjustments, and FX revaluation to generate and post balanced `source_type` entries inside the caller's PostgreSQL transaction.
  - `reverse` & `reverse_tx`: Atomically creates and posts a mirror reversal journal (`source_type = 'reversal'`) swapping debits/credits for every line, marks the original entry `reversed`, and links `reversed_by_journal_id`.

---

## 5. General Ledger & Trial Balance (`backend/src/modules/general_ledger/service.rs`)

- **`GeneralLedgerService::list_entries`**: Queries posted & reversed journal lines ordered by posting date with account/date/search filters and pagination.
- **`GeneralLedgerService::trial_balance`**: Aggregates functional debits/credits per account across posted/reversed entries up to `as_of_date`, returning ending debit/credit columns and `is_balanced` (`total_debits == total_credits && total_ending_debits == total_ending_credits`).
- **`GeneralLedgerService::summary`**: Returns dashboard metrics (`total_assets`, `total_liabilities`, `total_equity`, `total_revenue`, `total_expenses`, `net_profit`, `posted_journal_count`, `draft_journal_count`, `trial_balance_balanced`).
