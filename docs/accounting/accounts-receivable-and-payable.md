# Accounts Receivable, Accounts Payable, Invoicing & Bills

All payable and receivable documents operate over the shared double-entry engine (`JournalService::post_system_journal_tx` / `JournalService::reverse_tx`) and shared exact decimal calculations in `backend/src/common/billing.rs`.

---

## 1. Accounts Receivable (`backend/src/modules/accounts_receivable/service.rs`)

- **Customer Directory (`Customers`)**:
  - `AccountsReceivableService::list_customers`, `get_customer`, `create_customer`, `update_customer` (validates unique customer `code` per organization, payment terms, default AR account, optional currency).
- **Sales Invoices Lifecycle (`draft` → `approved` → `sent` → `partial` / `paid` | `cancelled`)**:
  - `list_invoices`, `get_invoice`, `create_invoice`, `update_invoice` (draft-only edits; totals calculated via `compute_billing_totals`).
  - `approve_invoice`: Atomically transitions `draft` → `approved` and posts double-entry journal:
    - **Debit**: Accounts Receivable (`1200` or customer override) for `functional_total`
    - **Credit**: Revenue account(s) per line subtotal + Sales Tax Payable (`2200`) for `tax_total`
  - `send_invoice`: Marks `approved` invoice as `sent` with `sent_at` timestamp.
  - `record_payment`: Accepts full or partial receipt (`<= total_amount - amount_paid`), generates sequential `PAY-YYYY-NNNNN`, updates `amount_paid` & status (`partial` or `paid`), and posts:
    - **Debit**: Cash / Bank account (`1010` or selected account) for `functional_amount`
    - **Credit**: Accounts Receivable (`1200`) for `functional_amount`
  - `cancel_invoice`: Blocked if any payment has been recorded; cancels draft or reverses the posted GL invoice journal (`JournalService::reverse_tx`) if already approved/sent.
- **AR Aging & Statements**:
  - `get_aging`: Computes open invoice aging across `current`, `1-30`, `31-60`, `61-90`, and `90+` days (`build_aging_report`).
  - `get_customer_statement`: Returns chronological invoices, payments, and running customer receivable balance.

---

## 2. Accounts Payable (`backend/src/modules/accounts_payable/service.rs`)

- **Supplier Directory (`Suppliers`)**:
  - `AccountsPayableService::list_suppliers`, `get_supplier`, `create_supplier`, `update_supplier`.
- **Supplier Bills Lifecycle (`draft` → `approved` → `partial` / `paid` | `cancelled`)**:
  - `list_bills`, `get_bill`, `create_bill`, `update_bill` (draft-only edits via `compute_billing_totals`).
  - `approve_bill`: Atomically transitions `draft` → `approved` and posts double-entry journal:
    - **Debit**: Expense / Asset account(s) per line subtotal + Input Tax (`1400` / tax account)
    - **Credit**: Accounts Payable (`2000` or supplier override) for `functional_total`
  - `pay_bill`: Validates `amount <= remaining_balance`, generates sequential `PAY-YYYY-NNNNN`, updates status (`partial` or `paid`), and posts:
    - **Debit**: Accounts Payable (`2000`) for `functional_amount`
    - **Credit**: Cash / Bank account (`1010` or selected account) for `functional_amount`
  - `cancel_bill`: Blocked if payments exist; cancels draft or reverses posted bill journal via `JournalService::reverse_tx`.
- **AP Aging & Statements**:
  - `get_aging`: Open supplier bills bucketed into `current`, `1-30`, `31-60`, `61-90`, and `90+` days.
  - `get_supplier_statement`: Chronological bills, vendor payments, and running payable balance.
