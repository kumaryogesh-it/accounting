# GST / VAT & Country Tax Compliance (`taxation`)

The Taxation module implements configurable, versioned, country-specific GST, VAT, Sales Tax, and withholding tax rules (`migrations/0014_create_taxation.sql`), integrated directly with Accounts Receivable Invoices, Accounts Payable Bills, General Ledger double-entry postings, and MCP tools.

---

## 1. Country Tax Regimes (`modules/taxation/templates.rs`)

When an organization is created with a Chart of Accounts template (`OrganizationService::create`) or when `TaxationService::bootstrap_country_taxes` (`POST /tax/bootstrap` / MCP `tax_bootstrap_country`) is called, default tax codes and versioned rates are provisioned according to `organizations.country_code`:

| Country (`country_code`) | Regime & Authority | Return Form | Default Tax Codes Provisioned |
| :--- | :--- | :--- | :--- |
| **`IN` (India)** | **GST** — CBIC / GST Council | **GSTR-3B / GSTR-1** | `IN-GST-18` (9% CGST + 9% SGST / 18% IGST), `IN-GST-12`, `IN-GST-5`, `IN-GST-28`, `IN-GST-0` (Export/LUT), `IN-GST-EXEMPT`, `IN-TDS-10` (Sec 194J) |
| **`GB` (UK)** | **VAT** — HMRC (Making Tax Digital) | **UK MTD VAT Return (Boxes 1–9)** | `UK-VAT-20`, `UK-VAT-5`, `UK-VAT-0`, `UK-VAT-EX`, `UK-VAT-RC` (Reverse Charge 20%) |
| **`AE` (UAE)** | **VAT** — Federal Tax Authority (FTA) | **FTA VAT 201 Return** | `AE-VAT-5`, `AE-VAT-0`, `AE-VAT-RC`, `AE-VAT-EX` |
| **`DE`, `FR`, `NL`, `ES`, `IT`, `IE`, ... (EU)** | **VAT** — EU Member State Authority | Country VAT Return (`UStVA`, `CA3`, `BTW-aangifte`, `Modelo 303`) | Standard & Reduced VAT rates (e.g., 19%/7% DE, 20%/5.5% FR, 21%/9% NL), `{CC}-VAT-RC` (Intra-EU Reverse Charge), `{CC}-VAT-0` |
| **`SG` (Singapore)** | **GST** — IRAS | **IRAS GST F5 Return** | `SG-GST-9`, `SG-GST-0`, `SG-GST-EX` |
| **`AU` (Australia)** | **GST** — ATO | **BAS GST Return** | `AU-GST-10`, `AU-GST-FREE` |
| **`CA` (Canada)** | **GST/HST** — CRA | **GST34 / HST Return** | `CA-GST-5`, `CA-HST-13` (5% Federal + 8% Provincial), `CA-GST-0` |
| **`US` (United States)** | **Sales Tax** — State & Local | **US State Sales & Use Tax Return** | `US-ST-825` (6.25% State + 2.00% Local), `US-ST-625`, `US-USE-825`, `US-EXEMPT` |
| **Other Countries** | Configurable local VAT/GST | `{CC} VAT/GST Return` | `{CC}-TAX-10`, `{CC}-TAX-0` |

> **Compliance Disclaimer (SRS 14.3)**: The platform provides configurable tax workflows, effective-dated rate versioning, and statutory box schedules, while legal filing and jurisdiction-specific regulatory certification remain the responsibility of the entity and qualified tax advisors.

---

## 2. Rate Versioning & Deterministic Calculation (`modules/taxation/service.rs`)

- **Immutable Effective-Dated Rates (`tax_rates`)**: Publishing a new rate version via `add_rate_version` sets `effective_to = effective_from - 1 day` on prior open-ended versions without altering rates used on previously posted invoices or bills.
- **Pure Decimal Engine (`calculate_tax_pure`)**:
  - **Tax-Exclusive**: $\text{tax} = \text{round}_{dp}(\text{net} \times \text{rate} / 100)$, $\text{gross} = \text{net} + \text{tax}$.
  - **Tax-Inclusive**: $\text{net} = \text{round}_{dp}(\text{gross} \times 100 / (100 + \text{rate}))$, $\text{tax} = \text{gross} - \text{net}$.
  - **India GST Split**: Automatically splits into `CGST` + `SGST` for `supply_scope = "intra_state"` and combines into `IGST` for `supply_scope = "inter_state"`.

---

## 3. Invoice/Bill Integration & Periodic Return Settlement

1. **AR Invoices & AP Bills (`tax_code_id`)**: Lines accept an optional `tax_code_id`. When provided, `AccountsReceivableService` and `AccountsPayableService` resolve the effective rate from `tax_rates` as of `issue_date` via `TaxationService::resolve_effective_rate_tx`.
2. **Tax Return Generation (`generate_return`)**: Aggregates posted sales invoices (`output_tax_total`) and supplier bills (`input_tax_total`, `reverse_charge_tax_total`) converted to functional currency, computing `net_tax_payable = output_tax_total - input_tax_total` and populating country-specific `return_boxes` (e.g., GSTR-3B `3.1(a)` / `4(A)(5)` / `6.1` or HMRC Boxes `1`, `4`, `5`, `6`, `7`).
3. **Filing & Double-Entry Settlement (`file_return` -> `settle_return`)**:
   - **Tax Liability Payment (`net_tax_payable > 0`)**: `DR Tax Payable (2200)` / `CR Cash (1010)`.
   - **Tax Refund Received (`net_tax_payable < 0`)**: `DR Cash (1010)` / `CR Tax Payable (2200)`.
