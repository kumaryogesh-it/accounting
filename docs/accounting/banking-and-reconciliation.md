# Banking & Bank Reconciliation

Implemented in `backend/src/modules/banking/service.rs` using `migrations/0010_create_banking_and_reconciliation.sql`.

---

## 1. Core Design Principle

Bank reconciliation **never mutates posted general ledger entries**. Matching links statement rows to immutable posted GL lines, and any missing bank fees or interest adjustments generate new auditable double-entry journal entries via `JournalService::post_system_journal_tx`.

---

## 2. Service Functions (`BankingService`)

- **Bank Accounts**:
  - `list_bank_accounts`, `create_bank_account`: Validates unique `account_code` per organization and requires the linked `gl_account_id` to be an active `assets` account.
- **Statement Import & Duplicate Prevention**:
  - `parse_bank_statement_csv(csv_text)`: Header-aware CSV parser supporting quoted fields, normalized dates (`YYYY-MM-DD`, `MM/DD/YYYY`, `YYYY/MM/DD`), single signed `amount` or split `debit`/`credit` columns, `description`, `reference`, and `external_id`.
  - `import_transactions`: Computes a deterministic SHA-256 `import_hash` (`bank_account_id | transaction_date | amount | normalized_description | external_id`) and skips duplicates gracefully (`imported_count`, `skipped_duplicate_count`), returning `BankTransactionImportResult`.
  - `list_transactions`: Filters statement lines by date range and `unreconciled_only`.
- **Reconciliation Sessions (`in_progress` → `completed`)**:
  - `list_reconciliations`, `get_reconciliation`: Returns session totals (`opening_balance`, `statement_ending_balance`, `cleared_balance`, `difference`), active matches (`BankReconciliationMatchView`), unreconciled bank transactions, and unreconciled GL lines (`UnreconciledGlLine`).
  - `start_reconciliation`: Initializes an `in_progress` session and validates no overlapping active session conflict.
  - `auto_match`: Automatically matches unreconciled statement deposits/withdrawals against posted GL lines for the bank's `gl_account_id` having exact net amount equality (`debit - credit == bank_tx.amount`) within ±5 calendar days.
  - `match_item`: Supports manual and partial matching (`matched_amount`), preventing over-allocation beyond remaining unmatched statement or GL line amounts, and recomputes `cleared_balance = opening_balance + SUM(signed_matched_amount)` and `difference = statement_ending_balance - cleared_balance`.
  - `unmatch_item`: Removes a match inside an `in_progress` reconciliation and recalculates `cleared_balance` / `difference`.
  - `record_adjustment`: Creates and posts a balanced double-entry bank fee/interest journal (`amount > 0`: Debit Bank GL / Credit Offset Revenue; `amount < 0`: Debit Offset Expense / Credit Bank GL); if `bank_transaction_id` is supplied, automatically matches the adjustment to the statement row.
  - `complete_reconciliation`: Enforces `difference == 0` (rejects with `409 Conflict` otherwise), marks matched `bank_transactions` as `is_reconciled = TRUE`, sets session `status = 'completed'`, and records an audit event.
