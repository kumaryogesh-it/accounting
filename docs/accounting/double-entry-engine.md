# Double-Entry Accounting Engine (Phase 2)

## Core Double-Entry Principles

1. **Exact Decimal Precision**: All monetary amounts use `rust_decimal::Decimal` in Rust and `NUMERIC(19, 4)` in PostgreSQL (and `NUMERIC(28, 10)` for exchange rates). Floating-point types are never used.
2. **Two-Layer Invariant Enforcement**:
   - **Application Layer** (`JournalService` in `backend/src/modules/journal_entries/service.rs`): Validates at least 2 lines, strictly positive single-sided debit or credit per line, `SUM(debit_amount) == SUM(credit_amount) > 0`, `SUM(functional_debit) == SUM(functional_credit) > 0`, active/currency-compatible accounts, approval policy (`organization_settings.require_journal_approval`), and open accounting period.
   - **Database Layer** (`migrations/0007_create_core_accounting.sql`): `CHECK` constraints on `journal_lines` and `BEFORE INSERT/UPDATE/DELETE` triggers (`trigger_enforce_journal_invariants` and `trigger_protect_posted_journal_lines`) independently enforce balancing, open period status, and posted entry immutability.
3. **Immutable Posted Records & Reversals**:
   - Posted journals cannot be modified or deleted.
   - Corrections are performed via `JournalService::reverse` (`POST /journals/{id}/reverse` or MCP `journal_reverse`), which atomically generates and posts a mirror entry (`source_type = 'reversal'`) swapping debits and credits and marks the original entry `reversed`.
4. **General Ledger & Trial Balance**:
   - Both `GeneralLedgerService::list_entries` and `GeneralLedgerService::trial_balance` compute exclusively from posted/reversed `journal_lines`, guaranteeing Trial Balance `Total Debits = Total Credits`.
