use std::collections::HashMap;

use chrono::{Duration, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::{json, Value};

use super::model::ExtractedLineItem;

#[derive(Debug, Clone)]
pub struct ExtractedBillFields {
    pub supplier_name: Option<String>,
    pub supplier_tax_id: Option<String>,
    pub invoice_number: Option<String>,
    pub issue_date: Option<NaiveDate>,
    pub due_date: Option<NaiveDate>,
    pub currency_code: Option<String>,
    pub subtotal: Option<Decimal>,
    pub tax_total: Option<Decimal>,
    pub total_amount: Option<Decimal>,
    pub line_items: Vec<ExtractedLineItem>,
    pub field_confidences: HashMap<String, f64>,
    pub validation_warnings: Vec<String>,
}

#[derive(Deserialize)]
struct JsonInvoiceLine {
    description: Option<String>,
    quantity: Option<Decimal>,
    unit_price: Option<Decimal>,
    tax_rate: Option<Decimal>,
    line_total: Option<Decimal>,
}

#[derive(Deserialize)]
struct JsonInvoiceDoc {
    supplier_name: Option<String>,
    vendor: Option<String>,
    supplier_tax_id: Option<String>,
    tax_id: Option<String>,
    invoice_number: Option<String>,
    issue_date: Option<NaiveDate>,
    due_date: Option<NaiveDate>,
    currency: Option<String>,
    currency_code: Option<String>,
    subtotal: Option<Decimal>,
    tax_amount: Option<Decimal>,
    tax_total: Option<Decimal>,
    total_amount: Option<Decimal>,
    total: Option<Decimal>,
    lines: Option<Vec<JsonInvoiceLine>>,
    line_items: Option<Vec<JsonInvoiceLine>>,
}

/// Deterministically parses accounting & supplier bill fields from raw OCR text or JSON invoices.
pub fn extract_bill_fields(raw_text: &str, mime_type: &str) -> ExtractedBillFields {
    let trimmed = raw_text.trim();
    if (mime_type == "application/json" || trimmed.starts_with('{'))
        && try_extract_json(trimmed).is_some()
    {
        if let Some(parsed) = try_extract_json(trimmed) {
            return parsed;
        }
    }

    let lines: Vec<&str> = raw_text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();

    let mut supplier_name: Option<String> = None;
    let mut supplier_tax_id: Option<String> = None;
    let mut invoice_number: Option<String> = None;
    let mut issue_date: Option<NaiveDate> = None;
    let mut due_date: Option<NaiveDate> = None;
    let mut net_terms_days: Option<i64> = None;
    let mut currency_code: Option<String> = None;
    let mut subtotal: Option<Decimal> = None;
    let mut tax_total: Option<Decimal> = None;
    let mut total_amount: Option<Decimal> = None;
    let mut parsed_lines: Vec<ExtractedLineItem> = Vec::new();
    let mut prev_unparsed_desc: Option<String> = None;

    for line in &lines {
        let lower = line.to_ascii_lowercase();

        // Currency detection
        if currency_code.is_none() {
            currency_code = detect_currency(line);
        }

        // Supplier name
        if supplier_name.is_none() {
            if let Some(val) = after_any_prefix(
                line,
                &["supplier:", "vendor:", "from:", "billed by:", "merchant:"],
            ) {
                supplier_name = Some(val);
            }
        }

        // Supplier tax ID
        if supplier_tax_id.is_none() {
            if let Some(val) = after_any_prefix(
                line,
                &[
                    "gstin:", "vat id:", "vat no:", "ein:", "tax id:", "tax no:", "abn:",
                ],
            ) {
                supplier_tax_id = Some(val);
            }
        }

        // Invoice / Bill number
        if invoice_number.is_none() {
            if let Some(val) = after_any_prefix(
                line,
                &[
                    "invoice #:",
                    "invoice #",
                    "invoice no:",
                    "invoice number:",
                    "bill #:",
                    "bill no:",
                    "bill number:",
                    "receipt #:",
                    "inv #:",
                ],
            ) {
                let token = val
                    .split_whitespace()
                    .next()
                    .unwrap_or(&val)
                    .trim_matches(',');
                if !token.is_empty() {
                    invoice_number = Some(token.to_string());
                }
            } else if lower.contains("inv-") || lower.contains("bill-") {
                for tok in line.split_whitespace() {
                    let clean =
                        tok.trim_matches(|c: char| !c.is_alphanumeric() && c != '-' && c != '/');
                    let up = clean.to_ascii_uppercase();
                    if (up.starts_with("INV-") || up.starts_with("BILL-")) && clean.len() >= 5 {
                        invoice_number = Some(clean.to_string());
                        break;
                    }
                }
            }
        }

        // Dates & Net terms
        if due_date.is_none() && (lower.contains("due date") || lower.starts_with("due:")) {
            due_date = extract_date_in_str(line);
        } else if issue_date.is_none()
            && (lower.contains("invoice date")
                || lower.contains("bill date")
                || lower.starts_with("date:")
                || lower.starts_with("issued:"))
        {
            issue_date = extract_date_in_str(line);
        } else if issue_date.is_none() {
            if let Some(d) = extract_date_in_str(line) {
                issue_date = Some(d);
            }
        }

        if net_terms_days.is_none() && lower.contains("net ") {
            if let Some(pos) = lower.find("net ") {
                let num_str: String = lower[pos + 4..]
                    .chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect();
                if let Ok(days) = num_str.parse::<i64>() {
                    if (1..=365).contains(&days) {
                        net_terms_days = Some(days);
                    }
                }
            }
        }

        // Financial totals (order matters: check subtotal, itemized lines, then tax/total summaries)
        if lower.contains("subtotal") || lower.contains("sub-total") || lower.contains("sub total")
        {
            if let Some(amt) = extract_last_decimal(line) {
                subtotal = Some(amt);
            }
            prev_unparsed_desc = None;
        } else if let Some(item) = try_parse_line_item(line) {
            parsed_lines.push(item);
            prev_unparsed_desc = None;
        } else if let Some((qty, unit, tot)) = try_parse_numeric_triplet(line) {
            if let Some(desc) = prev_unparsed_desc.take() {
                parsed_lines.push(ExtractedLineItem {
                    description: desc,
                    quantity: qty,
                    unit_price: unit,
                    tax_rate: Decimal::ZERO,
                    line_total: tot,
                    expense_account_id: None,
                    tax_code_id: None,
                });
            }
        } else if (lower.contains("tax") || lower.contains("gst") || lower.contains("vat"))
            && !lower.contains("tax id")
            && !lower.contains("tax invoice")
            && !lower.contains("taxable")
            && !lower.contains("gstin")
            && !lower.contains("vat id")
            && !lower.contains("vat no")
        {
            if let Some(amt) = extract_last_decimal(line) {
                tax_total = Some(amt);
            }
            prev_unparsed_desc = None;
        } else if lower.starts_with("total")
            || lower.contains("total due")
            || lower.contains("grand total")
            || lower.contains("amount due")
            || lower.contains("balance due")
        {
            if let Some(amt) = extract_last_decimal(line) {
                total_amount = Some(amt);
            }
            prev_unparsed_desc = None;
        } else if !lower.starts_with("description")
            && !lower.starts_with("invoice")
            && !lower.starts_with("bill ")
            && !lower.starts_with("due ")
            && !lower.starts_with("date:")
            && !lower.starts_with("currency:")
            && !lower.starts_with("vendor:")
            && !lower.starts_with("supplier:")
            && !lower.starts_with("from:")
            && !lower.starts_with("billed by:")
            && !lower.starts_with("merchant:")
            && !lower.starts_with("terms:")
            && !lower.starts_with("payment terms:")
            && line.chars().any(|c| c.is_ascii_alphabetic())
        {
            prev_unparsed_desc = Some((*line).to_string());
        }
    }

    // Fallback supplier name from top non-generic header line
    if supplier_name.is_none() {
        for line in &lines {
            let l = line.to_ascii_lowercase();
            if line.len() >= 3
                && !l.starts_with("invoice")
                && !l.starts_with("tax invoice")
                && !l.starts_with("bill to")
                && !l.starts_with("date")
                && !l.contains("@")
                && extract_date_in_str(line).is_none()
            {
                supplier_name = Some((*line).to_string());
                break;
            }
        }
    }

    if issue_date.is_none() {
        issue_date = Some(Utc::now().date_naive());
    }
    if due_date.is_none() {
        if let Some(iss) = issue_date {
            due_date = Some(iss + Duration::days(net_terms_days.unwrap_or(30)));
        }
    }

    // Reconcile totals cleanly if subtotal/total partially present
    let tax = tax_total.unwrap_or(Decimal::ZERO);
    if total_amount.is_none() {
        if let Some(sub) = subtotal {
            total_amount = Some(sub + tax);
        } else if !parsed_lines.is_empty() {
            let sum_lines: Decimal = parsed_lines.iter().map(|l| l.line_total).sum();
            subtotal = Some(sum_lines);
            total_amount = Some(sum_lines + tax);
        }
    }
    if subtotal.is_none() {
        if let Some(tot) = total_amount {
            subtotal = Some((tot - tax).max(Decimal::ZERO));
        }
    }

    // If no itemized lines parsed, create one clean line matching extracted subtotal
    if parsed_lines.is_empty() {
        if let Some(sub) = subtotal.filter(|v| *v > Decimal::ZERO) {
            let desc = format!(
                "{}{}",
                supplier_name.as_deref().unwrap_or("Supplier Services"),
                invoice_number
                    .as_deref()
                    .map(|n| format!(" (Ref {})", n))
                    .unwrap_or_default()
            );
            let tax_rate = if tax > Decimal::ZERO && sub > Decimal::ZERO {
                ((tax / sub) * Decimal::from(100)).round_dp(4)
            } else {
                Decimal::ZERO
            };
            parsed_lines.push(ExtractedLineItem {
                description: desc,
                quantity: Decimal::ONE,
                unit_price: sub,
                tax_rate,
                line_total: sub + tax,
                expense_account_id: None,
                tax_code_id: None,
            });
        }
    } else if tax > Decimal::ZERO && parsed_lines.iter().all(|l| l.tax_rate == Decimal::ZERO) {
        if let Some(sub) = subtotal.filter(|v| *v > Decimal::ZERO) {
            let inferred_rate = ((tax / sub) * Decimal::from(100)).round_dp(4);
            for l in &mut parsed_lines {
                l.tax_rate = inferred_rate;
            }
        }
    }

    let mut warnings = Vec::new();
    if supplier_name.is_none() {
        warnings
            .push("Could not confidently detect supplier name; please select or enter one.".into());
    }
    if total_amount.unwrap_or(Decimal::ZERO) <= Decimal::ZERO {
        warnings.push(
            "Could not detect a positive invoice total; review extracted line amounts.".into(),
        );
    }
    if let (Some(sub), Some(tot)) = (subtotal, total_amount) {
        if (sub + tax - tot).abs() > Decimal::new(5, 2) {
            warnings.push(format!(
                "Extracted Subtotal ({}) + Tax ({}) differs slightly from Total ({}).",
                sub, tax, tot
            ));
        }
    }

    let mut conf = HashMap::new();
    conf.insert(
        "supplier_name".to_string(),
        if supplier_name.is_some() { 0.88 } else { 0.2 },
    );
    conf.insert(
        "invoice_number".to_string(),
        if invoice_number.is_some() { 0.92 } else { 0.3 },
    );
    conf.insert(
        "issue_date".to_string(),
        if issue_date.is_some() { 0.90 } else { 0.4 },
    );
    conf.insert(
        "total_amount".to_string(),
        if total_amount.unwrap_or(Decimal::ZERO) > Decimal::ZERO {
            0.91
        } else {
            0.25
        },
    );

    ExtractedBillFields {
        supplier_name,
        supplier_tax_id,
        invoice_number,
        issue_date,
        due_date,
        currency_code: currency_code.or_else(|| Some("USD".to_string())),
        subtotal,
        tax_total: Some(tax),
        total_amount,
        line_items: parsed_lines,
        field_confidences: conf,
        validation_warnings: warnings,
    }
}

fn try_extract_json(raw: &str) -> Option<ExtractedBillFields> {
    let doc: JsonInvoiceDoc = serde_json::from_str(raw).ok()?;
    let supplier_name = doc.supplier_name.or(doc.vendor);
    let supplier_tax_id = doc.supplier_tax_id.or(doc.tax_id);
    let currency_code = doc
        .currency_code
        .or(doc.currency)
        .map(|s| s.to_ascii_uppercase())
        .or_else(|| Some("USD".into()));
    let issue_date = doc.issue_date.or_else(|| Some(Utc::now().date_naive()));
    let due_date = doc
        .due_date
        .or_else(|| issue_date.map(|d| d + Duration::days(30)));
    let tax = doc.tax_total.or(doc.tax_amount).unwrap_or(Decimal::ZERO);
    let raw_lines = doc.lines.or(doc.line_items).unwrap_or_default();
    let line_items: Vec<ExtractedLineItem> = raw_lines
        .into_iter()
        .filter_map(|l| {
            let desc = l.description?.trim().to_string();
            let qty = l.quantity.unwrap_or(Decimal::ONE);
            let unit = l.unit_price.unwrap_or(Decimal::ZERO);
            let rate = l.tax_rate.unwrap_or(Decimal::ZERO);
            let tot = l.line_total.unwrap_or(qty * unit);
            Some(ExtractedLineItem {
                description: desc,
                quantity: qty,
                unit_price: unit,
                tax_rate: rate,
                line_total: tot,
                expense_account_id: None,
                tax_code_id: None,
            })
        })
        .collect();
    let subtotal = doc.subtotal.or_else(|| {
        if line_items.is_empty() {
            None
        } else {
            Some(line_items.iter().map(|l| l.quantity * l.unit_price).sum())
        }
    });
    let total_amount = doc
        .total_amount
        .or(doc.total)
        .or_else(|| subtotal.map(|s| s + tax));

    let mut conf = HashMap::new();
    conf.insert("json_structured".to_string(), 0.99);

    Some(ExtractedBillFields {
        supplier_name,
        supplier_tax_id,
        invoice_number: doc.invoice_number,
        issue_date,
        due_date,
        currency_code,
        subtotal,
        tax_total: Some(tax),
        total_amount,
        line_items,
        field_confidences: conf,
        validation_warnings: Vec::new(),
    })
}

fn after_any_prefix(line: &str, prefixes: &[&str]) -> Option<String> {
    let lower = line.to_ascii_lowercase();
    for p in prefixes {
        if let Some(idx) = lower.find(p) {
            let after = line[idx + p.len()..].trim();
            if !after.is_empty() {
                let after_lower = after.to_ascii_lowercase();
                let mut cutoff = after.len();
                for stop in [
                    "invoice number:",
                    "invoice no:",
                    "invoice #:",
                    "invoice #",
                    "invoice date:",
                    "bill number:",
                    "bill no:",
                    "bill #:",
                    "bill date:",
                    "due date:",
                    "payment terms:",
                    "terms:",
                    "currency:",
                    "date:",
                ] {
                    if let Some(pos) = after_lower.find(stop) {
                        if pos > 0 && pos < cutoff {
                            cutoff = pos;
                        }
                    }
                }
                let cleaned = after[..cutoff].trim().trim_end_matches('|').trim();
                if !cleaned.is_empty() {
                    return Some(cleaned.to_string());
                }
            }
        }
    }
    None
}

fn detect_currency(line: &str) -> Option<String> {
    let upper = line.to_ascii_uppercase();
    for code in [
        "USD", "EUR", "GBP", "INR", "AED", "CAD", "AUD", "JPY", "CHF", "SGD",
    ] {
        if upper
            .split(|c: char| !c.is_ascii_alphabetic())
            .any(|t| t == code)
        {
            return Some(code.to_string());
        }
    }
    if line.contains('€') {
        Some("EUR".into())
    } else if line.contains('£') {
        Some("GBP".into())
    } else if line.contains('₹') {
        Some("INR".into())
    } else if line.contains('$') {
        Some("USD".into())
    } else {
        None
    }
}

fn extract_date_in_str(line: &str) -> Option<NaiveDate> {
    for tok in line.split_whitespace() {
        let clean = tok.trim_matches(|c: char| c == ',' || c == ';' || c == ':' || c == '.');
        for fmt in ["%Y-%m-%d", "%m/%d/%Y", "%d/%m/%Y", "%Y/%m/%d", "%d-%m-%Y"] {
            if let Ok(d) = NaiveDate::parse_from_str(clean, fmt) {
                return Some(d);
            }
        }
    }
    None
}

fn normalize_ocr_number_str(raw: &str) -> String {
    let mut s = raw
        .trim_start_matches(['$', '€', '£', '₹'])
        .replace(", ", "")
        .replace(',', "");
    // Handle OCR misreading thousands comma as period (e.g. "2.200.00" -> "2200.00")
    while s.matches('.').count() > 1 {
        if let Some(idx) = s.find('.') {
            s.remove(idx);
        }
    }
    s
}

fn extract_last_decimal(line: &str) -> Option<Decimal> {
    // Collapse OCR spaces right after thousands commas like "$1, 120.00" -> "$1,120.00"
    let mut compact = String::with_capacity(line.len());
    let chars: Vec<char> = line.chars().collect();
    let mut idx = 0;
    while idx < chars.len() {
        if chars[idx] == ','
            && idx > 0
            && chars[idx - 1].is_ascii_digit()
            && idx + 2 < chars.len()
            && chars[idx + 1] == ' '
            && chars[idx + 2].is_ascii_digit()
        {
            compact.push(',');
            idx += 2;
            continue;
        }
        compact.push(chars[idx]);
        idx += 1;
    }

    let mut found = None;
    for tok in compact.split_whitespace() {
        let stripped = normalize_ocr_number_str(tok);
        let clean: String = stripped
            .chars()
            .filter(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
            .collect();
        if clean.is_empty() || clean == "-" || clean == "." {
            continue;
        }
        if let Ok(d) = clean.parse::<Decimal>() {
            if d >= Decimal::ZERO {
                found = Some(d);
            }
        }
    }
    found
}

fn try_parse_numeric_triplet(line: &str) -> Option<(Decimal, Decimal, Decimal)> {
    let parts: Vec<&str> = if line.contains('|') {
        line.split('|')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect()
    } else {
        line.split_whitespace().collect()
    };
    if parts.len() != 3 {
        return None;
    }
    let qty = normalize_ocr_number_str(parts[0]).parse::<Decimal>().ok()?;
    let unit = normalize_ocr_number_str(parts[1]).parse::<Decimal>().ok()?;
    let tot = normalize_ocr_number_str(parts[2]).parse::<Decimal>().ok()?;
    if qty > Decimal::ZERO
        && unit > Decimal::ZERO
        && tot > Decimal::ZERO
        && (qty * unit - tot).abs() <= Decimal::new(10, 2)
    {
        Some((qty, unit, tot))
    } else {
        None
    }
}

fn try_parse_line_item(line: &str) -> Option<ExtractedLineItem> {
    // Expect pipe-delimited or space-separated columns ending with Qty, UnitPrice, Total OR Qty x Price
    let lower = line.to_ascii_lowercase();
    if lower.starts_with("description")
        || lower.starts_with("item")
        || lower.contains("date")
        || lower.contains("invoice")
        || lower.contains("bill ")
    {
        return None;
    }

    let parts: Vec<&str> = if line.contains('|') {
        line.split('|')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect()
    } else {
        line.split_whitespace().collect()
    };
    if parts.len() < 3 {
        return None;
    }

    let last = normalize_ocr_number_str(parts.last()?);
    let last_dec = last.parse::<Decimal>().ok()?;
    if last_dec <= Decimal::ZERO {
        return None;
    }

    // Check if previous 2 tokens look like Qty and UnitPrice
    let prev1 = normalize_ocr_number_str(parts[parts.len() - 2]);
    let prev2 = normalize_ocr_number_str(parts[parts.len() - 3]);

    if let (Ok(unit), Ok(qty)) = (prev1.parse::<Decimal>(), prev2.parse::<Decimal>()) {
        if qty > Decimal::ZERO
            && unit > Decimal::ZERO
            && (qty * unit - last_dec).abs() <= Decimal::new(10, 2)
        {
            let desc = parts[..parts.len() - 3].join(" ");
            if desc.len() >= 2 {
                return Some(ExtractedLineItem {
                    description: desc,
                    quantity: qty,
                    unit_price: unit,
                    tax_rate: Decimal::ZERO,
                    line_total: last_dec,
                    expense_account_id: None,
                    tax_code_id: None,
                });
            }
        }
    }

    None
}

pub fn serialized_warnings(warnings: &[String]) -> Value {
    json!(warnings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_supplier_dates_tax_and_lines_from_ocr_text() {
        let sample = "\
Vendor: Stratosphere Cloud LLC
Tax ID: US-EIN-882910
Invoice #: SC-2026-991
Invoice Date: 2026-12-10
Due Date: 2027-01-09
Currency: USD
Managed Kubernetes Nodes | 2 | 600.00 | 1200.00
Managed PostgreSQL Storage | 1 | 300.00 | 300.00
Subtotal: 1500.00
Tax (10%): 150.00
Total Due: $1,650.00
";
        let ext = extract_bill_fields(sample, "text/plain");
        assert_eq!(ext.supplier_name.as_deref(), Some("Stratosphere Cloud LLC"));
        assert_eq!(ext.supplier_tax_id.as_deref(), Some("US-EIN-882910"));
        assert_eq!(ext.invoice_number.as_deref(), Some("SC-2026-991"));
        assert_eq!(
            ext.issue_date,
            Some(NaiveDate::from_ymd_opt(2026, 12, 10).unwrap())
        );
        assert_eq!(
            ext.due_date,
            Some(NaiveDate::from_ymd_opt(2027, 1, 9).unwrap())
        );
        assert_eq!(ext.currency_code.as_deref(), Some("USD"));
        assert_eq!(ext.subtotal, Some(Decimal::new(150000, 2)));
        assert_eq!(ext.tax_total, Some(Decimal::new(15000, 2)));
        assert_eq!(ext.total_amount, Some(Decimal::new(165000, 2)));
        assert_eq!(ext.line_items.len(), 2);
        assert!(ext.validation_warnings.is_empty());
    }

    #[test]
    fn handles_gst_in_line_description_split_rows_and_spaced_commas() {
        let sample = "\
Vendor: Vanguard Tech Services Pvt Ltd
GSTIN: 27AABCV1234F1Z5
Invoice No: INV-2026-IN09
Invoice Date: 2026-12-11
Currency: INR
GST Reconciliation Retainer | 1 | 15000.00 | 15000.00
USB-C Docking Stations
2 100.00 200.00
Subtotal: $15, 200.00
GST (18%): INR 2,736.00
Grand Total: INR 17,936.00
";
        let ext = extract_bill_fields(sample, "text/plain");
        assert_eq!(ext.line_items.len(), 2);
        assert_eq!(ext.subtotal, Some(Decimal::new(1520000, 2)));
        assert_eq!(ext.tax_total, Some(Decimal::new(273600, 2)));
        assert_eq!(ext.total_amount, Some(Decimal::new(1793600, 2)));
    }

    #[test]
    fn splits_two_column_vendor_and_invoice_metadata_headers() {
        let sample = "\
Vendor: Nordic UX Studio LLC Invoice Number: BILL-2026-4410
Tax ID: US-EIN-91-2048192 Invoice Date: 2026-12-04
Currency: USD Terms: Net 30
Design System Audit | 1 | 1500.00 | 1500.00
Subtotal: $1,500.00
Total Due: $1,500.00
";
        let ext = extract_bill_fields(sample, "text/plain");
        assert_eq!(ext.supplier_name.as_deref(), Some("Nordic UX Studio LLC"));
        assert_eq!(ext.supplier_tax_id.as_deref(), Some("US-EIN-91-2048192"));
        assert_eq!(ext.invoice_number.as_deref(), Some("BILL-2026-4410"));
        assert_eq!(
            ext.due_date,
            Some(NaiveDate::from_ymd_opt(2027, 1, 3).unwrap())
        );
    }
}
