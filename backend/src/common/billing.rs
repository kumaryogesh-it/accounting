use chrono::{Datelike, NaiveDate};
use rust_decimal::Decimal;
use sqlx::{PgPool, Postgres, Transaction};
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

pub enum SequenceKind {
    Invoice,
    Bill,
    Payment,
}

/// Generates a sequential, unique per-organization document number (`INV-YYYY-00001`, `BILL-...`, `PAY-...`).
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
            sqlx::query_scalar("SELECT COUNT(*) FROM payments WHERE organization_id = $1 AND EXTRACT(YEAR FROM payment_date) = $2")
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
                SequenceKind::Payment => sqlx::query_scalar(
                    "SELECT id FROM payments WHERE organization_id = $1 AND payment_number = $2",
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
}
