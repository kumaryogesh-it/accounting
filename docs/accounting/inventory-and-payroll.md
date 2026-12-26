# Inventory & Payroll Modules

Both Inventory Management and Payroll follow strict double-entry accounting invariants with `rust_decimal::Decimal` arithmetic, atomic database transactions (`JournalService::post_system_journal_tx` / `JournalService::reverse_tx`), tenant isolation, RBAC enforcement, immutable audit trails, and complete MCP tool parity.

---

## 1. Perpetual Inventory & Valuation (`modules/inventory/`)

### Business Rules & Mathematics
1. **Perpetual Weighted-Average Costing** (`compute_weighted_avg_update` in `backend/src/modules/inventory/service.rs`):
   - **Inbound movements** (`purchase_receipt`, `adjustment_in`, `opening_balance`):
     - Require explicit `unit_cost > 0`.
     - $\text{movement\_cost} = \text{round}_2(\text{quantity} \times \text{unit\_cost})$
     - $\text{new\_qty} = \text{old\_qty} + \text{quantity}$, $\text{new\_value} = \text{old\_value} + \text{movement\_cost}$
     - $\text{new\_avg\_cost} = \text{round}_4(\text{new\_value} / \text{new\_qty})$
   - **Outbound movements** (`sale_issue`, `adjustment_out`):
     - Rejects negative stock (`409 Conflict` when $\text{quantity} > \text{old\_qty}$).
     - Preserves current `unit_cost` on `old_avg_cost` and deducts $\text{movement\_cost} = \text{round}_2(\text{quantity} \times \text{old\_avg\_cost})$.
     - If $\text{new\_qty} = 0$, $\text{new\_value} = 0$ (avoiding residual rounding pennies).
2. **Double-Entry GL Postings**:
   - **Inbound Receipt**: `DR Inventory (1200)` / `CR Offset Account` (defaults to `2010 AP` for receipts/adjustments or `3100/3010 Retained Earnings / Owner Capital` for opening balances).
   - **Outbound Sale / Write-off**: `DR Cost of Goods Sold (5010)` / `CR Inventory (1200)`.
3. **Database Tables** (`migrations/0013_create_inventory_and_payroll.sql`):
   - `inventory_items`: Tracks SKU, `unit_of_measure`, `valuation_method`, `quantity_on_hand`, `unit_cost`, `total_value`, `sale_price`, `reorder_point`, `inventory_account_id`, `cogs_account_id`.
   - `inventory_movements`: Sequential `INV-YYYY-NNNNN` audit ledger of stock changes linked via `journal_entry_id`.

---

## 2. Payroll & Compensation (`modules/payroll/`)

### Business Rules & Mathematics
1. **Exact Gross-to-Net Engine** (`compute_payroll_line` in `backend/src/modules/payroll/service.rs`):
   - $\text{total\_gross} = \text{base\_salary} + \text{bonus}$
   - $\text{employee\_tax} = \text{round}_{dp}(\text{total\_gross} \times \text{tax\_rate\_percent} / 100)$
   - $\text{net\_pay} = \text{total\_gross} - \text{employee\_tax} - \text{other\_deductions}$ (must be $\ge 0$)
   - $\text{employer\_tax} = \text{round}_{dp}(\text{total\_gross} \times \text{employer\_tax\_rate\_percent} / 100)$
2. **Lifecycle & Double-Entry Journals**:
   - **`draft` (`create_run`)**: Computes payslip lines across active employees into `payroll_runs` + `payroll_run_lines`. No GL impact yet.
   - **`approved` (`approve_run`)**: Atomically posts the balanced payroll accrual journal via `JournalService::post_system_journal_tx`:
     - **Debit**: `6010 Payroll & Salaries Expense` = $\sum \text{gross} + \sum \text{employer\_taxes}$
     - **Credit**: `2100 Accrued Expenses / Salaries Payable` = $\sum \text{net\_pay}$
     - **Credit**: `2200 Tax & Withholdings Payable` = $\sum (\text{employee\_tax} + \text{other\_deductions} + \text{employer\_tax})$
   - **`paid` (`pay_run`)**: Atomically posts the cash disbursement journal:
     - **Debit**: `2100 Salaries Payable` = $\sum \text{net\_pay}$
     - **Credit**: `1010 Cash & Bank` = $\sum \text{net\_pay}$
   - **`cancelled` (`cancel_run`)**: Rejects cancellation of `paid` runs; if `approved`, automatically reverses `accrual_journal_entry_id` via `JournalService::reverse_tx`.
3. **Database Tables** (`migrations/0013_create_inventory_and_payroll.sql`):
   - `employees`, `payroll_runs` (`PR-YYYY-NNNNN`), `payroll_run_lines`.
