use std::collections::BTreeMap;

use chrono::{Datelike, NaiveDate};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Postgres, Transaction};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::common::error::AppError;
use crate::modules::currencies::service::CurrencyService;

#[derive(Debug, Clone)]
pub struct BillingLineInput {
    pub description: String,
    pub quantity: Decimal,
    pub unit_price: Decimal,
    pub tax_rate: Decimal,
    pub account_id: Uuid,
}

#[derive(Debug, Clone)]
pub struct ComputedBillingLine {
    pub line_number: i32,
    pub description: String,
    pub quantity: Decimal,
    pub unit_price: Decimal,
    pub tax_rate: Decimal,
    pub line_subtotal: Decimal,
    pub tax_amount: Decimal,
    pub line_total: Decimal,
    pub account_id: Uuid,
}

#[derive(Debug, Clone)]
pub struct ComputedBillingTotals {
    pub lines: Vec<ComputedBillingLine>,
    pub subtotal: Decimal,
    pub tax_total: Decimal,
    pub total_amount: Decimal,
    pub functional_total: Decimal,
}

/// Computes deterministic line and document totals using exact `Decimal` arithmetic.
pub fn compute_billing_totals(
    inputs: &[BillingLineInput],
    exchange_rate: Decimal,
    tx_dp: u32,
    fn_dp: u32,
) -> Result<ComputedBillingTotals, AppError> {
    if inputs.is_empty() {
        return Err(AppError::Validation(
            "At least one line item is required".to_string(),
        ));
    }
    if exchange_rate <= Decimal::ZERO {
        return Err(AppError::Validation(
            "exchange_rate must be greater than zero".to_string(),
        ));
    }

    let hundred = Decimal::from(100);
    let mut lines = Vec::with_capacity(inputs.len());
    let mut subtotal = Decimal::ZERO;
    let mut tax_total = Decimal::ZERO;

    for (idx, item) in inputs.iter().enumerate() {
        let line_no = (idx + 1) as i32;
        if item.description.trim().is_empty() {
            return Err(AppError::Validation(format!(
                "Line {}: description cannot be empty",
                line_no
            )));
        }
        if item.quantity <= Decimal::ZERO {
            return Err(AppError::Validation(format!(
                "Line {}: quantity must be greater than zero",
                line_no
            )));
        }
        if item.unit_price < Decimal::ZERO {
            return Err(AppError::Validation(format!(
                "Line {}: unit_price cannot be negative",
                line_no
            )));
        }
        if item.tax_rate < Decimal::ZERO || item.tax_rate > hundred {
            return Err(AppError::Validation(format!(
                "Line {}: tax_rate must be between 0 and 100",
                line_no
            )));
        }

        let line_subtotal = (item.quantity * item.unit_price).round_dp(tx_dp);
        let tax_amount = (line_subtotal * item.tax_rate / hundred).round_dp(tx_dp);
        let line_total = line_subtotal + tax_amount;

        subtotal += line_subtotal;
        tax_total += tax_amount;

        lines.push(ComputedBillingLine {
            line_number: line_no,
            description: item.description.trim().to_string(),
            quantity: item.quantity,
            unit_price: item.unit_price,
            tax_rate: item.tax_rate,
            line_subtotal,
            tax_amount,
            line_total,
            account_id: item.account_id,
        });
    }

    let total_amount = subtotal + tax_total;
    if total_amount <= Decimal::ZERO {
        return Err(AppError::Validation(
            "Document total must be greater than zero".to_string(),
        ));
    }

    let functional_total = (total_amount * exchange_rate).round_dp(fn_dp);

    Ok(ComputedBillingTotals {
        lines,
        subtotal,
        tax_total,
        total_amount,
        functional_total,
    })
}

/// Resolves currency decimal places and FX exchange rate for an organization document or payment.
pub async fn resolve_org_fx(
    pool: &PgPool,
    tenant_id: Uuid,
    org_id: Uuid,
    currency_code: Option<&str>,
    as_of_date: NaiveDate,
    explicit_rate: Option<Decimal>,
) -> Result<(String, String, Decimal, u32, u32), AppError> {
    let (fn_ccy, fn_dp): (String, i16) = sqlx::query_as(
        r#"
        SELECT o.functional_currency, c.decimal_places
        FROM organizations o
        JOIN currencies c ON c.code = o.functional_currency
        WHERE o.id = $1 AND o.tenant_id = $2
        "#,
    )
    .bind(org_id)
    .bind(tenant_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Organization not found".to_string()))?;

    let doc_ccy = currency_code
        .map(|c| c.trim().to_uppercase())
        .filter(|c| !c.is_empty())
        .unwrap_or_else(|| fn_ccy.clone());

    let tx_dp: i16 = sqlx::query_scalar(
        "SELECT decimal_places FROM currencies WHERE code = $1 AND is_active = TRUE",
    )
    .bind(&doc_ccy)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::Validation(format!("Unsupported currency '{}'", doc_ccy)))?;

    let rate = if doc_ccy == fn_ccy {
        if let Some(r) = explicit_rate {
            if r != Decimal::ONE {
                return Err(AppError::Validation(
                    "exchange_rate must be 1 for functional currency".to_string(),
                ));
            }
        }
        Decimal::ONE
    } else if let Some(r) = explicit_rate {
        if r <= Decimal::ZERO {
            return Err(AppError::Validation(
                "exchange_rate must be greater than zero".to_string(),
            ));
        }
        r
    } else {
        CurrencyService::resolve_rate_internal(
            pool, tenant_id, org_id, &doc_ccy, &fn_ccy, as_of_date,
        )
        .await?
        .rate
    };

    Ok((fn_ccy, doc_ccy, rate, tx_dp as u32, fn_dp as u32))
}

/// Validates an explicitly provided active account ID or resolves a standard COA account by code.
pub async fn resolve_org_account_tx(
    tx: &mut Transaction<'_, Postgres>,
    tenant_id: Uuid,
    org_id: Uuid,
    explicit_id: Option<Uuid>,
    fallback_code: &str,
    label: &str,
) -> Result<Uuid, AppError> {
    if let Some(acc_id) = explicit_id {
        let is_active: Option<bool> = sqlx::query_scalar(
            "SELECT is_active FROM chart_of_accounts WHERE id = $1 AND tenant_id = $2 AND organization_id = $3",
        )
        .bind(acc_id)
        .bind(tenant_id)
        .bind(org_id)
        .fetch_optional(&mut **tx)
        .await?;

        match is_active {
            Some(true) => return Ok(acc_id),
            Some(false) => {
                return Err(AppError::Validation(format!(
                    "{} account is archived/inactive",
                    label
                )))
            }
            None => {
                return Err(AppError::Validation(format!(
                    "{} account does not belong to this organization",
                    label
                )))
            }
        }
    }

    sqlx::query_scalar(
        r#"
        SELECT id
        FROM chart_of_accounts
        WHERE tenant_id = $1 AND organization_id = $2 AND code = $3 AND is_active = TRUE
        LIMIT 1
        "#,
    )
    .bind(tenant_id)
    .bind(org_id)
    .bind(fallback_code)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(|| {
        AppError::Validation(format!(
            "Default {} account (code {}) not found in organization Chart of Accounts. Apply a COA template or specify an account.",
            label, fallback_code
        ))
    })
}

/// Validates an explicit active account ID or resolves the first matching COA account from `fallback_codes`.
pub async fn resolve_org_account_codes_tx(
    tx: &mut Transaction<'_, Postgres>,
    tenant_id: Uuid,
    org_id: Uuid,
    explicit_id: Option<Uuid>,
    fallback_codes: &[&str],
    label: &str,
) -> Result<Uuid, AppError> {
    if let Some(acc_id) = explicit_id {
        return resolve_org_account_tx(tx, tenant_id, org_id, Some(acc_id), "", label).await;
    }
    for code in fallback_codes {
        let found: Option<Uuid> = sqlx::query_scalar(
            r#"
            SELECT id
            FROM chart_of_accounts
            WHERE tenant_id = $1 AND organization_id = $2 AND code = $3 AND is_active = TRUE
            LIMIT 1
            "#,
        )
        .bind(tenant_id)
        .bind(org_id)
        .bind(*code)
        .fetch_optional(&mut **tx)
        .await?;
        if let Some(id) = found {
            return Ok(id);
        }
    }
    Err(AppError::Validation(format!(
        "Default {} account (codes {:?}) not found in organization Chart of Accounts. Apply a COA template or specify an account.",
        label, fallback_codes
    )))
}

pub enum SequenceKind {
    Invoice,
    Bill,
    Payment,
    Receipt,
    Quote,
    PurchaseOrder,
    CreditNote,
    DebitNote,
}

/// Generates a sequential, unique per-organization document number (`INV-YYYY-00001`, `BILL-...`, `PAY-...`, `RCP-...`, `QUO-...`, `PO-...`, `CN-...`, `DN-...`).
pub async fn next_document_number_tx(
    tx: &mut Transaction<'_, Postgres>,
    kind: SequenceKind,
    org_id: Uuid,
    date: NaiveDate,
) -> Result<String, AppError> {
    let year = date.year();
    let count: i64 = match kind {
        SequenceKind::Invoice => {
            sqlx::query_scalar("SELECT COUNT(*) FROM invoices WHERE organization_id = $1 AND EXTRACT(YEAR FROM issue_date) = $2")
                .bind(org_id)
                .bind(year)
                .fetch_one(&mut **tx)
                .await?
        }
        SequenceKind::Bill => {
            sqlx::query_scalar("SELECT COUNT(*) FROM bills WHERE organization_id = $1 AND EXTRACT(YEAR FROM issue_date) = $2")
                .bind(org_id)
                .bind(year)
                .fetch_one(&mut **tx)
                .await?
        }
        SequenceKind::Payment => {
            sqlx::query_scalar("SELECT COUNT(*) FROM payments WHERE organization_id = $1 AND payment_type = 'supplier_payment' AND EXTRACT(YEAR FROM payment_date) = $2")
                .bind(org_id)
                .bind(year)
                .fetch_one(&mut **tx)
                .await?
        }
        SequenceKind::Receipt => {
            sqlx::query_scalar("SELECT COUNT(*) FROM payments WHERE organization_id = $1 AND payment_type = 'customer_receipt' AND EXTRACT(YEAR FROM payment_date) = $2")
                .bind(org_id)
                .bind(year)
                .fetch_one(&mut **tx)
                .await?
        }
        SequenceKind::Quote => {
            sqlx::query_scalar("SELECT COUNT(*) FROM quotes WHERE organization_id = $1 AND EXTRACT(YEAR FROM issue_date) = $2")
                .bind(org_id)
                .bind(year)
                .fetch_one(&mut **tx)
                .await?
        }
        SequenceKind::PurchaseOrder => {
            sqlx::query_scalar("SELECT COUNT(*) FROM purchase_orders WHERE organization_id = $1 AND EXTRACT(YEAR FROM issue_date) = $2")
                .bind(org_id)
                .bind(year)
                .fetch_one(&mut **tx)
                .await?
        }
        SequenceKind::CreditNote => {
            sqlx::query_scalar("SELECT COUNT(*) FROM credit_notes WHERE organization_id = $1 AND EXTRACT(YEAR FROM issue_date) = $2")
                .bind(org_id)
                .bind(year)
                .fetch_one(&mut **tx)
                .await?
        }
        SequenceKind::DebitNote => {
            sqlx::query_scalar("SELECT COUNT(*) FROM debit_notes WHERE organization_id = $1 AND EXTRACT(YEAR FROM issue_date) = $2")
                .bind(org_id)
                .bind(year)
                .fetch_one(&mut **tx)
                .await?
        }
    };

    let prefix = match kind {
        SequenceKind::Invoice => "INV",
        SequenceKind::Bill => "BILL",
        SequenceKind::Payment => "PAY",
        SequenceKind::Receipt => "RCP",
        SequenceKind::Quote => "QUO",
        SequenceKind::PurchaseOrder => "PO",
        SequenceKind::CreditNote => "CN",
        SequenceKind::DebitNote => "DN",
    };

    let mut seq = count + 1;
    loop {
        let candidate = format!("{}-{}-{:05}", prefix, year, seq);
        let exists: Option<Uuid> =
            match kind {
                SequenceKind::Invoice => sqlx::query_scalar(
                    "SELECT id FROM invoices WHERE organization_id = $1 AND invoice_number = $2",
                )
                .bind(org_id)
                .bind(&candidate)
                .fetch_optional(&mut **tx)
                .await?,
                SequenceKind::Bill => {
                    sqlx::query_scalar(
                        "SELECT id FROM bills WHERE organization_id = $1 AND bill_number = $2",
                    )
                    .bind(org_id)
                    .bind(&candidate)
                    .fetch_optional(&mut **tx)
                    .await?
                }
                SequenceKind::Payment | SequenceKind::Receipt => sqlx::query_scalar(
                    "SELECT id FROM payments WHERE organization_id = $1 AND payment_number = $2",
                )
                .bind(org_id)
                .bind(&candidate)
                .fetch_optional(&mut **tx)
                .await?,
                SequenceKind::Quote => sqlx::query_scalar(
                    "SELECT id FROM quotes WHERE organization_id = $1 AND quote_number = $2",
                )
                .bind(org_id)
                .bind(&candidate)
                .fetch_optional(&mut **tx)
                .await?,
                SequenceKind::PurchaseOrder => sqlx::query_scalar(
                    "SELECT id FROM purchase_orders WHERE organization_id = $1 AND po_number = $2",
                )
                .bind(org_id)
                .bind(&candidate)
                .fetch_optional(&mut **tx)
                .await?,
                SequenceKind::CreditNote => sqlx::query_scalar(
                    "SELECT id FROM credit_notes WHERE organization_id = $1 AND credit_note_number = $2",
                )
                .bind(org_id)
                .bind(&candidate)
                .fetch_optional(&mut **tx)
                .await?,
                SequenceKind::DebitNote => sqlx::query_scalar(
                    "SELECT id FROM debit_notes WHERE organization_id = $1 AND debit_note_number = $2",
                )
                .bind(org_id)
                .bind(&candidate)
                .fetch_optional(&mut **tx)
                .await?,
            };
        if exists.is_none() {
            return Ok(candidate);
        }
        seq += 1;
    }
}

#[derive(Debug, Clone, Default, Serialize, ToSchema)]
pub struct AgingBuckets {
    pub current: Decimal,
    pub days_1_30: Decimal,
    pub days_31_60: Decimal,
    pub days_61_90: Decimal,
    pub days_90_plus: Decimal,
    pub total: Decimal,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AgingPartySummary {
    pub party_id: Uuid,
    pub party_code: String,
    pub party_name: String,
    pub document_count: usize,
    pub buckets: AgingBuckets,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AgingDocumentItem {
    pub document_id: Uuid,
    pub document_number: String,
    pub party_id: Uuid,
    pub party_name: String,
    pub issue_date: NaiveDate,
    pub due_date: NaiveDate,
    pub days_overdue: i64,
    pub bucket: String,
    pub currency_code: String,
    pub total_amount: Decimal,
    pub amount_paid: Decimal,
    pub outstanding_amount: Decimal,
    pub functional_outstanding: Decimal,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AgingReport {
    pub organization_id: Uuid,
    pub functional_currency: String,
    pub as_of_date: NaiveDate,
    pub summary: AgingBuckets,
    pub parties: Vec<AgingPartySummary>,
    pub documents: Vec<AgingDocumentItem>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct StatementEntry {
    pub entry_date: NaiveDate,
    pub entry_type: String,
    pub reference: String,
    pub description: String,
    pub currency_code: String,
    pub debit_amount: Decimal,
    pub credit_amount: Decimal,
    pub running_balance: Decimal,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct PartyStatement {
    pub organization_id: Uuid,
    pub party_id: Uuid,
    pub party_code: String,
    pub party_name: String,
    pub currency_code: String,
    pub start_date: Option<NaiveDate>,
    pub end_date: Option<NaiveDate>,
    pub total_invoiced: Decimal,
    pub total_paid: Decimal,
    pub closing_balance: Decimal,
    pub entries: Vec<StatementEntry>,
}

#[derive(Debug, Clone, Deserialize, IntoParams)]
pub struct AgingQuery {
    pub as_of_date: Option<NaiveDate>,
}

#[derive(Debug, Clone, Deserialize, IntoParams)]
pub struct StatementQuery {
    pub start_date: Option<NaiveDate>,
    pub end_date: Option<NaiveDate>,
}

#[derive(sqlx::FromRow)]
pub struct OpenAgingRow {
    pub document_id: Uuid,
    pub document_number: String,
    pub party_id: Uuid,
    pub party_code: String,
    pub party_name: String,
    pub issue_date: NaiveDate,
    pub due_date: NaiveDate,
    pub currency_code: String,
    pub exchange_rate: Decimal,
    pub total_amount: Decimal,
    pub amount_paid: Decimal,
    pub status: String,
}

/// Classifies an amount into standard 30/60/90+ day aging buckets.
pub fn classify_aging_bucket(
    as_of_date: NaiveDate,
    due_date: NaiveDate,
    amount: Decimal,
    buckets: &mut AgingBuckets,
) -> (i64, &'static str) {
    let days_overdue = (as_of_date - due_date).num_days().max(0);
    let label = if days_overdue <= 0 {
        buckets.current += amount;
        "current"
    } else if days_overdue <= 30 {
        buckets.days_1_30 += amount;
        "1_30"
    } else if days_overdue <= 60 {
        buckets.days_31_60 += amount;
        "31_60"
    } else if days_overdue <= 90 {
        buckets.days_61_90 += amount;
        "61_90"
    } else {
        buckets.days_90_plus += amount;
        "90_plus"
    };
    buckets.total += amount;
    (days_overdue, label)
}

/// Shared pure builder for AR and AP aging schedules in functional currency.
pub fn build_aging_report(
    organization_id: Uuid,
    functional_currency: String,
    fn_dp: u32,
    as_of_date: NaiveDate,
    rows: Vec<OpenAgingRow>,
) -> AgingReport {
    let mut summary = AgingBuckets::default();
    let mut by_party: BTreeMap<(String, Uuid), AgingPartySummary> = BTreeMap::new();
    let mut documents = Vec::with_capacity(rows.len());

    for row in rows {
        let outstanding = row.total_amount - row.amount_paid;
        if outstanding <= Decimal::ZERO {
            continue;
        }
        let functional_outstanding = (outstanding * row.exchange_rate).round_dp(fn_dp);
        let (days_overdue, bucket) = classify_aging_bucket(
            as_of_date,
            row.due_date,
            functional_outstanding,
            &mut summary,
        );

        let party_entry = by_party
            .entry((row.party_name.clone(), row.party_id))
            .or_insert_with(|| AgingPartySummary {
                party_id: row.party_id,
                party_code: row.party_code.clone(),
                party_name: row.party_name.clone(),
                document_count: 0,
                buckets: AgingBuckets::default(),
            });
        party_entry.document_count += 1;
        classify_aging_bucket(
            as_of_date,
            row.due_date,
            functional_outstanding,
            &mut party_entry.buckets,
        );

        documents.push(AgingDocumentItem {
            document_id: row.document_id,
            document_number: row.document_number,
            party_id: row.party_id,
            party_name: row.party_name,
            issue_date: row.issue_date,
            due_date: row.due_date,
            days_overdue,
            bucket: bucket.to_string(),
            currency_code: row.currency_code,
            total_amount: row.total_amount,
            amount_paid: row.amount_paid,
            outstanding_amount: outstanding,
            functional_outstanding,
            status: row.status,
        });
    }

    AgingReport {
        organization_id,
        functional_currency,
        as_of_date,
        summary,
        parties: by_party.into_values().collect(),
        documents,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_exact_decimal_line_and_tax_totals() {
        let acct = Uuid::new_v4();
        let res = compute_billing_totals(
            &[
                BillingLineInput {
                    description: "Consulting Hours".to_string(),
                    quantity: Decimal::new(125, 1),     // 12.5
                    unit_price: Decimal::new(12000, 2), // 120.00 -> 1500.00
                    tax_rate: Decimal::new(10, 0),      // 10% -> 150.00
                    account_id: acct,
                },
                BillingLineInput {
                    description: "Support Fee".to_string(),
                    quantity: Decimal::ONE,
                    unit_price: Decimal::new(25050, 2), // 250.50
                    tax_rate: Decimal::ZERO,
                    account_id: acct,
                },
            ],
            Decimal::new(110, 2), // 1.10
            2,
            2,
        )
        .unwrap();

        assert_eq!(res.subtotal, Decimal::new(175050, 2)); // 1750.50
        assert_eq!(res.tax_total, Decimal::new(15000, 2)); // 150.00
        assert_eq!(res.total_amount, Decimal::new(190050, 2)); // 1900.50
        assert_eq!(res.functional_total, Decimal::new(209055, 2)); // 2090.55
    }

    #[test]
    fn builds_aging_buckets_and_totals_accurately() {
        let org_id = Uuid::new_v4();
        let cust_id = Uuid::new_v4();
        let as_of = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
        let rows = vec![
            OpenAgingRow {
                document_id: Uuid::new_v4(),
                document_number: "INV-1".to_string(),
                party_id: cust_id,
                party_code: "C1".to_string(),
                party_name: "Alpha".to_string(),
                issue_date: NaiveDate::from_ymd_opt(2026, 12, 15).unwrap(),
                due_date: NaiveDate::from_ymd_opt(2027, 1, 15).unwrap(),
                currency_code: "USD".to_string(),
                exchange_rate: Decimal::ONE,
                total_amount: Decimal::new(100000, 2),
                amount_paid: Decimal::ZERO,
                status: "sent".to_string(),
            },
            OpenAgingRow {
                document_id: Uuid::new_v4(),
                document_number: "INV-2".to_string(),
                party_id: cust_id,
                party_code: "C1".to_string(),
                party_name: "Alpha".to_string(),
                issue_date: NaiveDate::from_ymd_opt(2026, 10, 1).unwrap(),
                due_date: NaiveDate::from_ymd_opt(2026, 11, 15).unwrap(), // 46 days overdue
                currency_code: "USD".to_string(),
                exchange_rate: Decimal::ONE,
                total_amount: Decimal::new(50000, 2),
                amount_paid: Decimal::new(10000, 2),
                status: "partially_paid".to_string(),
            },
        ];

        let report = build_aging_report(org_id, "USD".to_string(), 2, as_of, rows);
        assert_eq!(report.summary.current, Decimal::new(100000, 2));
        assert_eq!(report.summary.days_31_60, Decimal::new(40000, 2));
        assert_eq!(report.summary.total, Decimal::new(140000, 2));
        assert_eq!(report.parties.len(), 1);
        assert_eq!(report.parties[0].document_count, 2);
    }
}
