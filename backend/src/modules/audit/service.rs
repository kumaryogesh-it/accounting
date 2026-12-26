use std::collections::HashMap;

use chrono::{NaiveDate, Utc};
use rust_decimal::Decimal;
use serde_json::json;
use sqlx::{PgExecutor, PgPool};
use uuid::Uuid;

use crate::common::{
    context::AuthContext,
    error::AppError,
    export::{render_csv, render_pdf, render_xlsx, ExportTable},
    pagination::{PaginatedResponse, PaginationParams},
};
use crate::modules::{
    audit::model::{
        AuditControlCheck, AuditEvent, AuditFinding, AuditLog, AuditLogFilter,
        AuditProvenanceChain, AuditWorkbenchReport, AuditWorkpaper, ProvenanceJournalSummary,
        UpsertWorkpaperRequest,
    },
    general_ledger::service::GeneralLedgerService,
    rbac::service::RbacService,
    reporting::{model::BalanceSheetQuery, service::ReportingService},
};

/// Computes deterministic Audit Health Score (0-100) based on failed controls and unresolved findings.
pub fn compute_audit_health_score(
    controls: &[AuditControlCheck],
    findings: &[AuditFinding],
) -> i32 {
    let mut score: i32 = 100;
    for c in controls {
        match c.status.as_str() {
            "failed" => score -= 20,
            "warning" => score -= 5,
            _ => {}
        }
    }
    for f in findings {
        if matches!(f.workpaper_status.as_str(), "cleared" | "resolved") {
            continue;
        }
        match f.severity.as_str() {
            "critical" => score -= 18,
            "high" => score -= 10,
            "medium" => score -= 4,
            "low" => score -= 1,
            _ => {}
        }
    }
    score.clamp(0, 100)
}

pub struct AuditService;

impl AuditService {
    /// Writes an immutable audit log entry within the provided executor (pool or active transaction).
    pub async fn record<'e, E>(
        executor: E,
        ctx: &AuthContext,
        event: AuditEvent<'_>,
    ) -> Result<(), AppError>
    where
        E: PgExecutor<'e>,
    {
        sqlx::query(
            r#"
            INSERT INTO audit_logs (
                tenant_id, organization_id, user_id, action, resource_type, resource_id,
                previous_values, new_values, source_interface, mcp_client_name, mcp_token_id,
                ip_address, request_id
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(event.organization_id)
        .bind(ctx.user_id)
        .bind(event.action)
        .bind(event.resource_type)
        .bind(event.resource_id)
        .bind(event.previous_values)
        .bind(event.new_values)
        .bind(ctx.source_interface.as_str())
        .bind(&ctx.mcp_client_name)
        .bind(ctx.mcp_token_id)
        .bind(&ctx.ip_address)
        .bind(&ctx.request_id)
        .execute(executor)
        .await?;

        Ok(())
    }

    /// Queries immutable audit logs strictly scoped to the caller's tenant.
    pub async fn list(
        pool: &PgPool,
        ctx: &AuthContext,
        filter: AuditLogFilter,
        pagination: PaginationParams,
    ) -> Result<PaginatedResponse<AuditLog>, AppError> {
        RbacService::require_permission(pool, ctx, filter.organization_id, "audit:read").await?;

        if let Some(org_id) = filter.organization_id {
            if !ctx.token_allows_organization(org_id) {
                return Err(AppError::Forbidden(
                    "Token is not scoped for this organization".to_string(),
                ));
            }
        }

        let (page, per_page, offset) = pagination.normalized();
        let search = filter
            .search
            .as_deref()
            .map(|s| format!("%{}%", s.trim()))
            .filter(|s| s != "%%");

        let total: (i64,) = sqlx::query_as(
            r#"
            SELECT COUNT(*)
            FROM audit_logs
            WHERE tenant_id = $1
              AND ($2::uuid IS NULL OR organization_id = $2)
              AND ($3::text IS NULL OR resource_type = $3)
              AND ($4::text IS NULL OR action = $4)
              AND ($5::text IS NULL OR source_interface = $5)
              AND ($6::text IS NULL OR action ILIKE $6 OR resource_type ILIKE $6 OR COALESCE(mcp_client_name, '') ILIKE $6)
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(filter.organization_id)
        .bind(&filter.resource_type)
        .bind(&filter.action)
        .bind(&filter.source_interface)
        .bind(search.as_deref())
        .fetch_one(pool)
        .await?;

        let items = sqlx::query_as::<_, AuditLog>(
            r#"
            SELECT id, tenant_id, organization_id, user_id, action, resource_type, resource_id,
                   previous_values, new_values, source_interface, mcp_client_name, mcp_token_id,
                   ip_address, request_id, created_at
            FROM audit_logs
            WHERE tenant_id = $1
              AND ($2::uuid IS NULL OR organization_id = $2)
              AND ($3::text IS NULL OR resource_type = $3)
              AND ($4::text IS NULL OR action = $4)
              AND ($5::text IS NULL OR source_interface = $5)
              AND ($6::text IS NULL OR action ILIKE $6 OR resource_type ILIKE $6 OR COALESCE(mcp_client_name, '') ILIKE $6)
            ORDER BY created_at DESC
            LIMIT $7 OFFSET $8
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(filter.organization_id)
        .bind(&filter.resource_type)
        .bind(&filter.action)
        .bind(&filter.source_interface)
        .bind(search.as_deref())
        .bind(per_page)
        .bind(offset)
        .fetch_all(pool)
        .await?;

        Ok(PaginatedResponse {
            items,
            page,
            per_page,
            total: total.0,
        })
    }

    pub async fn list_workpapers(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
    ) -> Result<Vec<AuditWorkpaper>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "audit:read").await?;
        let rows = sqlx::query_as::<_, AuditWorkpaper>(
            r#"
            SELECT id, tenant_id, organization_id, finding_key, category, severity, status,
                   title, resource_type, resource_id, auditor_notes, reviewed_by, reviewed_at,
                   created_at, updated_at
            FROM audit_workpapers
            WHERE tenant_id = $1 AND organization_id = $2
            ORDER BY updated_at DESC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }

    pub async fn upsert_workpaper(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: UpsertWorkpaperRequest,
    ) -> Result<AuditWorkpaper, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "audit:review").await?;

        let key = req.finding_key.trim().to_string();
        if key.is_empty() || req.title.trim().is_empty() {
            return Err(AppError::Validation(
                "finding_key and title are required".into(),
            ));
        }
        let status = req.status.trim().to_ascii_lowercase();
        if !matches!(
            status.as_str(),
            "open" | "in_review" | "cleared" | "flagged" | "resolved"
        ) {
            return Err(AppError::Validation(
                "status must be open, in_review, cleared, flagged, or resolved".into(),
            ));
        }
        let severity = req.severity.trim().to_ascii_lowercase();
        if !matches!(
            severity.as_str(),
            "critical" | "high" | "medium" | "low" | "info"
        ) {
            return Err(AppError::Validation(
                "severity must be critical, high, medium, low, or info".into(),
            ));
        }

        let mut tx = pool.begin().await?;
        let wp = sqlx::query_as::<_, AuditWorkpaper>(
            r#"
            INSERT INTO audit_workpapers (
                tenant_id, organization_id, finding_key, category, severity, status,
                title, resource_type, resource_id, auditor_notes, reviewed_by, reviewed_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, NOW())
            ON CONFLICT (organization_id, finding_key)
            DO UPDATE SET
                status = EXCLUDED.status,
                severity = EXCLUDED.severity,
                auditor_notes = EXCLUDED.auditor_notes,
                reviewed_by = EXCLUDED.reviewed_by,
                reviewed_at = NOW()
            RETURNING id, tenant_id, organization_id, finding_key, category, severity, status,
                      title, resource_type, resource_id, auditor_notes, reviewed_by, reviewed_at,
                      created_at, updated_at
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&key)
        .bind(req.category.trim())
        .bind(&severity)
        .bind(&status)
        .bind(req.title.trim())
        .bind(req.resource_type.as_deref())
        .bind(req.resource_id)
        .bind(req.auditor_notes.trim())
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        Self::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "audit.workpaper_updated",
                resource_type: "audit_workpaper",
                resource_id: Some(wp.id),
                previous_values: None,
                new_values: Some(json!({
                    "finding_key": wp.finding_key,
                    "status": wp.status,
                    "severity": wp.severity
                })),
            },
        )
        .await?;

        tx.commit().await?;
        Ok(wp)
    }

    /// Runs automated financial integrity, segregation of duties, anomaly, duplicate, and compliance checks.
    pub async fn run_workbench(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
    ) -> Result<AuditWorkbenchReport, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "audit:read").await?;

        let (org_name, currency_code): (String, String) = sqlx::query_as(
            "SELECT name, functional_currency FROM organizations WHERE id = $1 AND tenant_id = $2",
        )
        .bind(org_id)
        .bind(ctx.tenant_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Organization not found".into()))?;

        let workpapers = Self::list_workpapers(pool, ctx, org_id).await?;
        let wp_map: HashMap<&str, &AuditWorkpaper> = workpapers
            .iter()
            .map(|w| (w.finding_key.as_str(), w))
            .collect();

        let mut controls: Vec<AuditControlCheck> = Vec::new();
        let mut findings: Vec<AuditFinding> = Vec::new();

        // 1. Double-Entry Equilibrium & Trial Balance Check
        let unbalanced_je_rows: Vec<(Uuid, String, Decimal, Decimal, NaiveDate)> = sqlx::query_as(
            r#"
            SELECT id, journal_number, total_debit, total_credit, posting_date
            FROM journal_entries
            WHERE tenant_id = $1 AND organization_id = $2
              AND status IN ('posted', 'reversed')
              AND total_debit <> total_credit
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;

        let tb_balanced = GeneralLedgerService::trial_balance(pool, ctx, org_id, None)
            .await
            .map(|tb| tb.is_balanced)
            .unwrap_or(false);

        for (je_id, num, dr, cr, pdate) in &unbalanced_je_rows {
            findings.push(AuditFinding {
                finding_key: format!("unbalanced_je:{}", je_id),
                category: "integrity".into(),
                severity: "critical".into(),
                title: format!("Unbalanced posted journal {}", num),
                description: format!("Debits ({}) do not equal Credits ({}).", dr, cr),
                recommendation: "Investigate immediately and post corrective journal.".into(),
                resource_type: Some("journal_entry".into()),
                resource_id: Some(*je_id),
                reference: Some(num.clone()),
                amount: Some((*dr - *cr).abs()),
                currency_code: Some(currency_code.clone()),
                event_date: Some(*pdate),
                workpaper_status: "open".into(),
                auditor_notes: String::new(),
            });
        }

        let de_issues = unbalanced_je_rows.len() + usize::from(!tb_balanced);
        controls.push(AuditControlCheck {
            check_code: "CTRL-DE-01".into(),
            title: "Double-Entry & Trial Balance Equilibrium".into(),
            category: "integrity".into(),
            status: if de_issues == 0 { "passed".into() } else { "failed".into() },
            summary: if de_issues == 0 {
                "All posted journal entries balance (Debits = Credits) and Trial Balance reconciles."
                    .into()
            } else {
                format!("Detected {} double-entry or trial balance discrepancies.", de_issues)
            },
            issue_count: de_issues,
        });

        // 2. Balance Sheet Equation Identity
        let today = Utc::now().date_naive();
        let bs_balanced = ReportingService::balance_sheet(
            pool,
            ctx,
            org_id,
            BalanceSheetQuery {
                as_of_date: Some(today),
                comparative_as_of_date: None,
                reporting_currency: None,
            },
        )
        .await
        .map(|bs| bs.is_balanced)
        .unwrap_or(true);

        controls.push(AuditControlCheck {
            check_code: "CTRL-BS-02".into(),
            title: "Balance Sheet Equation (A = L + E)".into(),
            category: "integrity".into(),
            status: if bs_balanced { "passed".into() } else { "failed".into() },
            summary: if bs_balanced {
                "Assets reconcile cleanly to Liabilities + Equity including Current Period Earnings."
                    .into()
            } else {
                "Balance Sheet out of balance; inspect retained earnings or unmapped account types."
                    .into()
            },
            issue_count: usize::from(!bs_balanced),
        });

        // 3. Segregation of Duties (Creator == Approver/Poster on manual JEs, Bills, Invoices)
        let sod_jes: Vec<(Uuid, String, Decimal, NaiveDate)> = sqlx::query_as(
            r#"
            SELECT id, journal_number, total_debit, posting_date
            FROM journal_entries
            WHERE tenant_id = $1 AND organization_id = $2
              AND source_type = 'manual'
              AND status IN ('posted', 'reversed')
              AND created_by IS NOT NULL
              AND (approved_by = created_by OR posted_by = created_by)
            ORDER BY posting_date DESC
            LIMIT 25
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;

        for (je_id, num, amt, dt) in &sod_jes {
            findings.push(AuditFinding {
                finding_key: format!("sod_je:{}", je_id),
                category: "segregation_of_duties".into(),
                severity: "medium".into(),
                title: format!("Self-approved/posted manual journal {}", num),
                description: "The same user created and approved/posted this manual journal entry."
                    .into(),
                recommendation:
                    "Verify secondary supervisor review or enforce dual-control policy.".into(),
                resource_type: Some("journal_entry".into()),
                resource_id: Some(*je_id),
                reference: Some(num.clone()),
                amount: Some(*amt),
                currency_code: Some(currency_code.clone()),
                event_date: Some(*dt),
                workpaper_status: "open".into(),
                auditor_notes: String::new(),
            });
        }

        let sod_bills: Vec<(Uuid, String, Decimal, NaiveDate)> = sqlx::query_as(
            r#"
            SELECT id, bill_number, total_amount, issue_date
            FROM bills
            WHERE tenant_id = $1 AND organization_id = $2
              AND status IN ('approved', 'partially_paid', 'paid')
              AND created_by IS NOT NULL AND approved_by = created_by
            ORDER BY issue_date DESC
            LIMIT 25
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;

        for (bid, bnum, amt, dt) in &sod_bills {
            findings.push(AuditFinding {
                finding_key: format!("sod_bill:{}", bid),
                category: "segregation_of_duties".into(),
                severity: "medium".into(),
                title: format!("Self-approved supplier bill {}", bnum),
                description: "Same user entered and approved vendor payable liability.".into(),
                recommendation: "Confirm vendor invoice matches purchase order and dual sign-off."
                    .into(),
                resource_type: Some("bill".into()),
                resource_id: Some(*bid),
                reference: Some(bnum.clone()),
                amount: Some(*amt),
                currency_code: Some(currency_code.clone()),
                event_date: Some(*dt),
                workpaper_status: "open".into(),
                auditor_notes: String::new(),
            });
        }

        let sod_count = sod_jes.len() + sod_bills.len();
        controls.push(AuditControlCheck {
            check_code: "CTRL-SOD-03".into(),
            title: "Segregation of Duties (Maker vs Checker)".into(),
            category: "segregation_of_duties".into(),
            status: if sod_count == 0 {
                "passed".into()
            } else {
                "warning".into()
            },
            summary: if sod_count == 0 {
                "All reviewed manual journals and supplier bills had independent creator and approver."
                    .into()
            } else {
                format!(
                    "{} posted manual journals or bills were both created and approved by the same user.",
                    sod_count
                )
            },
            issue_count: sod_count,
        });

        // 4. Duplicate Bill / Invoice Risk Detection (Same party + amount within 7 days)
        let dup_bills: Vec<(Uuid, String, Uuid, String, Decimal, NaiveDate)> = sqlx::query_as(
            r#"
            SELECT b1.id, b1.bill_number, b2.id, b2.bill_number, b1.total_amount, b1.issue_date
            FROM bills b1
            JOIN bills b2
              ON b1.organization_id = b2.organization_id
             AND b1.supplier_id = b2.supplier_id
             AND b1.id < b2.id
             AND b1.total_amount = b2.total_amount
             AND ABS(b1.issue_date - b2.issue_date) <= 7
            WHERE b1.tenant_id = $1 AND b1.organization_id = $2
              AND b1.status <> 'cancelled' AND b2.status <> 'cancelled'
            LIMIT 20
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;

        for (b1_id, b1_num, _b2_id, b2_num, amt, dt) in &dup_bills {
            findings.push(AuditFinding {
                finding_key: format!("dup_bill:{}", b1_id),
                category: "duplicate_risk".into(),
                severity: "high".into(),
                title: format!(
                    "Potential duplicate supplier bills: {} & {}",
                    b1_num, b2_num
                ),
                description: format!(
                    "Identical vendor amount {} within 7 days across two active bills.",
                    amt
                ),
                recommendation: "Verify vendor statements to ensure payment is not duplicated."
                    .into(),
                resource_type: Some("bill".into()),
                resource_id: Some(*b1_id),
                reference: Some(format!("{} / {}", b1_num, b2_num)),
                amount: Some(*amt),
                currency_code: Some(currency_code.clone()),
                event_date: Some(*dt),
                workpaper_status: "open".into(),
                auditor_notes: String::new(),
            });
        }

        controls.push(AuditControlCheck {
            check_code: "CTRL-DUP-04".into(),
            title: "Duplicate Vendor Bill Detection".into(),
            category: "duplicate_risk".into(),
            status: if dup_bills.is_empty() {
                "passed".into()
            } else {
                "warning".into()
            },
            summary: if dup_bills.is_empty() {
                "No same-supplier duplicate amounts detected within 7-day rolling windows.".into()
            } else {
                format!(
                    "Found {} potential duplicate supplier bill pair(s).",
                    dup_bills.len()
                )
            },
            issue_count: dup_bills.len(),
        });

        // 5. Large Round-Sum & Statistical Outlier Check
        let outlier_jes: Vec<(Uuid, String, Decimal, NaiveDate, String)> = sqlx::query_as(
            r#"
            WITH stats AS (
                SELECT COALESCE(AVG(total_debit), 0) AS avg_amt
                FROM journal_entries
                WHERE tenant_id = $1 AND organization_id = $2 AND status IN ('posted', 'reversed')
            )
            SELECT je.id, je.journal_number, je.total_debit, je.posting_date, je.description
            FROM journal_entries je, stats
            WHERE je.tenant_id = $1 AND je.organization_id = $2
              AND je.status IN ('posted', 'reversed')
              AND (
                  (stats.avg_amt > 0 AND je.total_debit > stats.avg_amt * 3 AND je.total_debit >= 1000)
                  OR (je.source_type = 'manual' AND je.total_debit >= 5000 AND MOD(je.total_debit, 1000) = 0)
              )
            ORDER BY je.total_debit DESC
            LIMIT 20
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;

        for (je_id, num, amt, dt, desc) in &outlier_jes {
            findings.push(AuditFinding {
                finding_key: format!("outlier_je:{}", je_id),
                category: "anomaly".into(),
                severity: "medium".into(),
                title: format!("High-value / round-sum journal {}: {}", num, desc),
                description:
                    "Exceeds 3x average transaction size or is a large round-thousand manual entry."
                        .into(),
                recommendation: "Inspect supporting voucher, contract, or approval authorization."
                    .into(),
                resource_type: Some("journal_entry".into()),
                resource_id: Some(*je_id),
                reference: Some(num.clone()),
                amount: Some(*amt),
                currency_code: Some(currency_code.clone()),
                event_date: Some(*dt),
                workpaper_status: "open".into(),
                auditor_notes: String::new(),
            });
        }

        controls.push(AuditControlCheck {
            check_code: "CTRL-ANOM-05".into(),
            title: "Outlier & Round-Dollar Entry Screening".into(),
            category: "anomaly".into(),
            status: if outlier_jes.is_empty() {
                "passed".into()
            } else {
                "warning".into()
            },
            summary: if outlier_jes.is_empty() {
                "No high-magnitude (>3x mean) or suspicious round-sum manual entries flagged."
                    .into()
            } else {
                format!(
                    "Flagged {} high-value or round-sum transaction(s) for sampling.",
                    outlier_jes.len()
                )
            },
            issue_count: outlier_jes.len(),
        });

        // 6. Cutoff, Weekend & Backdated Posting Check
        let cutoff_jes: Vec<(Uuid, String, Decimal, NaiveDate, String)> = sqlx::query_as(
            r#"
            SELECT id, journal_number, total_debit, posting_date, description
            FROM journal_entries
            WHERE tenant_id = $1 AND organization_id = $2
              AND status IN ('posted', 'reversed')
              AND (
                  EXTRACT(DOW FROM posting_date) IN (0, 6)
                  OR ABS((created_at AT TIME ZONE 'UTC')::date - posting_date) > 30
              )
            ORDER BY posting_date DESC
            LIMIT 20
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;

        for (je_id, num, amt, dt, desc) in &cutoff_jes {
            findings.push(AuditFinding {
                finding_key: format!("cutoff_je:{}", je_id),
                category: "period_cutoff".into(),
                severity: "low".into(),
                title: format!("Weekend / backdated posting {}: {}", num, desc),
                description:
                    "Posted on a weekend or dated >30 days apart from system creation timestamp."
                        .into(),
                recommendation: "Confirm period cutoff accuracy and accrued vs cash timing.".into(),
                resource_type: Some("journal_entry".into()),
                resource_id: Some(*je_id),
                reference: Some(num.clone()),
                amount: Some(*amt),
                currency_code: Some(currency_code.clone()),
                event_date: Some(*dt),
                workpaper_status: "open".into(),
                auditor_notes: String::new(),
            });
        }

        controls.push(AuditControlCheck {
            check_code: "CTRL-CUTOFF-06".into(),
            title: "Period Cutoff, Weekend & Backdate Review".into(),
            category: "period_cutoff".into(),
            status: if cutoff_jes.is_empty() {
                "passed".into()
            } else {
                "warning".into()
            },
            summary: if cutoff_jes.is_empty() {
                "No weekend postings or >30-day backdated entries found.".into()
            } else {
                format!(
                    "Detected {} weekend or backdated posting(s) for cutoff review.",
                    cutoff_jes.len()
                )
            },
            issue_count: cutoff_jes.len(),
        });

        // 7. Bank Reconciliation & Unmatched Cash Statement Hygiene
        let unmatched_bank_count: i64 = sqlx::query_scalar(
            r#"
            SELECT COUNT(*)
            FROM bank_transactions
            WHERE tenant_id = $1 AND organization_id = $2 AND status = 'unmatched'
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_one(pool)
        .await?;

        if unmatched_bank_count > 0 {
            findings.push(AuditFinding {
                finding_key: format!("bank_unmatched:{}", org_id),
                category: "reconciliation".into(),
                severity: "low".into(),
                title: format!(
                    "{} unmatched bank statement transaction(s)",
                    unmatched_bank_count
                ),
                description:
                    "Imported bank feed rows are not yet matched or reconciled to GL entries."
                        .into(),
                recommendation:
                    "Complete Bank Reconciliation before locking the accounting period.".into(),
                resource_type: Some("organization".into()),
                resource_id: Some(org_id),
                reference: None,
                amount: None,
                currency_code: Some(currency_code.clone()),
                event_date: Some(today),
                workpaper_status: "open".into(),
                auditor_notes: String::new(),
            });
        }

        controls.push(AuditControlCheck {
            check_code: "CTRL-BANK-07".into(),
            title: "Bank Statement Reconciliation Completeness".into(),
            category: "reconciliation".into(),
            status: if unmatched_bank_count == 0 {
                "passed".into()
            } else {
                "warning".into()
            },
            summary: if unmatched_bank_count == 0 {
                "All imported bank statement rows are reconciled with GL cash lines.".into()
            } else {
                format!(
                    "{} bank statement transaction(s) remain unmatched.",
                    unmatched_bank_count
                )
            },
            issue_count: unmatched_bank_count as usize,
        });

        // 8. Statutory Tax / Payroll & AI-Assisted Audit Trail Oversight
        let unfiled_tax_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM tax_returns WHERE tenant_id = $1 AND organization_id = $2 AND status = 'draft'",
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_one(pool)
        .await?;

        let mcp_events_count: i64 = sqlx::query_scalar(
            r#"
            SELECT COUNT(*)
            FROM audit_logs
            WHERE tenant_id = $1 AND organization_id = $2
              AND source_interface IN ('mcp_http', 'mcp_stdio')
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_one(pool)
        .await?;

        if unfiled_tax_count > 0 {
            findings.push(AuditFinding {
                finding_key: format!("tax_unfiled:{}", org_id),
                category: "tax_compliance".into(),
                severity: "medium".into(),
                title: format!(
                    "{} draft GST/VAT tax return(s) awaiting filing",
                    unfiled_tax_count
                ),
                description:
                    "Compiled statutory tax returns have not yet been marked filed/settled.".into(),
                recommendation: "Review return boxes in Taxation and submit/settle GL liability."
                    .into(),
                resource_type: Some("organization".into()),
                resource_id: Some(org_id),
                reference: None,
                amount: None,
                currency_code: Some(currency_code.clone()),
                event_date: Some(today),
                workpaper_status: "open".into(),
                auditor_notes: String::new(),
            });
        }

        controls.push(AuditControlCheck {
            check_code: "CTRL-TAX-08".into(),
            title: "Statutory Tax Filings & AI/MCP Auditability".into(),
            category: "tax_compliance".into(),
            status: if unfiled_tax_count == 0 {
                "passed".into()
            } else {
                "warning".into()
            },
            summary: format!(
                "{} draft tax return(s) pending; {} AI/MCP agent operations recorded immutably.",
                unfiled_tax_count, mcp_events_count
            ),
            issue_count: unfiled_tax_count as usize,
        });

        // Overlay saved auditor workpapers onto findings
        let mut open_findings_count = 0usize;
        let mut cleared_findings_count = 0usize;
        for f in &mut findings {
            if let Some(wp) = wp_map.get(f.finding_key.as_str()) {
                f.workpaper_status = wp.status.clone();
                f.auditor_notes = wp.auditor_notes.clone();
            }
            if matches!(f.workpaper_status.as_str(), "cleared" | "resolved") {
                cleared_findings_count += 1;
            } else {
                open_findings_count += 1;
            }
        }

        let controls_passed = controls.iter().filter(|c| c.status == "passed").count();
        let total_controls = controls.len();
        let health_score = compute_audit_health_score(&controls, &findings);

        Ok(AuditWorkbenchReport {
            organization_id: org_id,
            organization_name: org_name,
            currency_code,
            health_score,
            controls_passed,
            total_controls,
            open_findings_count,
            cleared_findings_count,
            mcp_assisted_events_count: mcp_events_count,
            generated_at: Utc::now(),
            control_checks: controls,
            findings,
            workpapers,
        })
    }

    /// Traces full audit provenance from a financial document through GL Journal to immutable audit logs.
    pub async fn trace_provenance(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        resource_type: &str,
        resource_id: Uuid,
    ) -> Result<AuditProvenanceChain, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "audit:read").await?;

        let rtype = resource_type.trim().to_ascii_lowercase();
        let mut doc_number: Option<String> = None;
        let mut doc_status: Option<String> = None;
        let mut doc_amount: Option<Decimal> = None;
        let mut je_id: Option<Uuid> = None;

        match rtype.as_str() {
            "journal_entry" => {
                je_id = Some(resource_id);
            }
            "invoice" => {
                let row: Option<(String, String, Decimal, Option<Uuid>)> = sqlx::query_as(
                    "SELECT invoice_number, status, total_amount, journal_entry_id FROM invoices WHERE id = $1 AND tenant_id = $2 AND organization_id = $3",
                )
                .bind(resource_id)
                .bind(ctx.tenant_id)
                .bind(org_id)
                .fetch_optional(pool)
                .await?;
                if let Some((num, st, amt, jid)) = row {
                    doc_number = Some(num);
                    doc_status = Some(st);
                    doc_amount = Some(amt);
                    je_id = jid;
                }
            }
            "bill" => {
                let row: Option<(String, String, Decimal, Option<Uuid>)> = sqlx::query_as(
                    "SELECT bill_number, status, total_amount, journal_entry_id FROM bills WHERE id = $1 AND tenant_id = $2 AND organization_id = $3",
                )
                .bind(resource_id)
                .bind(ctx.tenant_id)
                .bind(org_id)
                .fetch_optional(pool)
                .await?;
                if let Some((num, st, amt, jid)) = row {
                    doc_number = Some(num);
                    doc_status = Some(st);
                    doc_amount = Some(amt);
                    je_id = jid;
                }
            }
            "inventory_movement" => {
                let row: Option<(String, String, Decimal, Option<Uuid>)> = sqlx::query_as(
                    "SELECT movement_number, movement_type, total_cost, journal_entry_id FROM inventory_movements WHERE id = $1 AND tenant_id = $2 AND organization_id = $3",
                )
                .bind(resource_id)
                .bind(ctx.tenant_id)
                .bind(org_id)
                .fetch_optional(pool)
                .await?;
                if let Some((num, st, amt, jid)) = row {
                    doc_number = Some(num);
                    doc_status = Some(st);
                    doc_amount = Some(amt);
                    je_id = jid;
                }
            }
            "payroll_run" => {
                let row: Option<(String, String, Decimal, Option<Uuid>)> = sqlx::query_as(
                    "SELECT run_number, status, total_net, accrual_journal_entry_id FROM payroll_runs WHERE id = $1 AND tenant_id = $2 AND organization_id = $3",
                )
                .bind(resource_id)
                .bind(ctx.tenant_id)
                .bind(org_id)
                .fetch_optional(pool)
                .await?;
                if let Some((num, st, amt, jid)) = row {
                    doc_number = Some(num);
                    doc_status = Some(st);
                    doc_amount = Some(amt);
                    je_id = jid;
                }
            }
            "tax_return" => {
                let row: Option<(String, String, Decimal, Option<Uuid>)> = sqlx::query_as(
                    "SELECT return_number, status, net_tax_payable, settlement_journal_entry_id FROM tax_returns WHERE id = $1 AND tenant_id = $2 AND organization_id = $3",
                )
                .bind(resource_id)
                .bind(ctx.tenant_id)
                .bind(org_id)
                .fetch_optional(pool)
                .await?;
                if let Some((num, st, amt, jid)) = row {
                    doc_number = Some(num);
                    doc_status = Some(st);
                    doc_amount = Some(amt);
                    je_id = jid;
                }
            }
            _ => {}
        }

        let journal = if let Some(jid) = je_id {
            #[derive(sqlx::FromRow)]
            struct ProvenanceJournalRow {
                id: Uuid,
                journal_number: String,
                posting_date: NaiveDate,
                status: String,
                description: String,
                total_debit: Decimal,
                total_credit: Decimal,
                line_count: i64,
            }
            let jrow = sqlx::query_as::<_, ProvenanceJournalRow>(
                r#"
                    SELECT je.id, je.journal_number, je.posting_date, je.status, je.description,
                           je.total_debit, je.total_credit, COUNT(jl.id) AS line_count
                    FROM journal_entries je
                    LEFT JOIN journal_lines jl ON jl.journal_entry_id = je.id
                    WHERE je.id = $1 AND je.tenant_id = $2 AND je.organization_id = $3
                    GROUP BY je.id
                    "#,
            )
            .bind(jid)
            .bind(ctx.tenant_id)
            .bind(org_id)
            .fetch_optional(pool)
            .await?;
            jrow.map(|r| ProvenanceJournalSummary {
                journal_id: r.id,
                journal_number: r.journal_number,
                posting_date: r.posting_date,
                status: r.status,
                description: r.description,
                total_debit: r.total_debit,
                total_credit: r.total_credit,
                is_balanced: r.total_debit == r.total_credit,
                line_count: r.line_count,
            })
        } else {
            None
        };

        let audit_events = sqlx::query_as::<_, AuditLog>(
            r#"
            SELECT id, tenant_id, organization_id, user_id, action, resource_type, resource_id,
                   previous_values, new_values, source_interface, mcp_client_name, mcp_token_id,
                   ip_address, request_id, created_at
            FROM audit_logs
            WHERE tenant_id = $1 AND (organization_id IS NULL OR organization_id = $2)
              AND (resource_id = $3 OR ($4::uuid IS NOT NULL AND resource_id = $4))
            ORDER BY created_at DESC
            LIMIT 50
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(resource_id)
        .bind(je_id)
        .fetch_all(pool)
        .await?;

        let workpapers = sqlx::query_as::<_, AuditWorkpaper>(
            r#"
            SELECT id, tenant_id, organization_id, finding_key, category, severity, status,
                   title, resource_type, resource_id, auditor_notes, reviewed_by, reviewed_at,
                   created_at, updated_at
            FROM audit_workpapers
            WHERE tenant_id = $1 AND organization_id = $2
              AND (resource_id = $3 OR ($4::uuid IS NOT NULL AND resource_id = $4))
            ORDER BY updated_at DESC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(resource_id)
        .bind(je_id)
        .fetch_all(pool)
        .await?;

        Ok(AuditProvenanceChain {
            organization_id: org_id,
            resource_type: rtype,
            resource_id,
            document_number: doc_number,
            document_status: doc_status,
            document_amount: doc_amount,
            journal,
            audit_events,
            workpapers,
        })
    }

    pub async fn export_audit_pack(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        format: &str,
    ) -> Result<(String, &'static str, Vec<u8>), AppError> {
        let fmt = format.trim().to_ascii_lowercase();
        if !matches!(fmt.as_str(), "csv" | "xlsx" | "pdf" | "json") {
            return Err(AppError::Validation(
                "format must be 'csv', 'xlsx', 'pdf', or 'json'".into(),
            ));
        }

        let rpt = Self::run_workbench(pool, ctx, org_id).await?;
        let mut rows: Vec<Vec<String>> = rpt
            .control_checks
            .iter()
            .map(|c| {
                vec![
                    c.check_code.clone(),
                    "Control".into(),
                    c.status.clone(),
                    c.title.clone(),
                    c.summary.clone(),
                ]
            })
            .collect();

        for f in &rpt.findings {
            rows.push(vec![
                f.finding_key.clone(),
                f.severity.clone(),
                f.workpaper_status.clone(),
                f.title.clone(),
                format!(
                    "{} ({})",
                    f.description,
                    f.amount
                        .map(|a| a.to_string())
                        .unwrap_or_else(|| "N/A".into())
                ),
            ]);
        }

        let table = ExportTable {
            title: format!(
                "Audit Readiness & Control Pack (Score: {}/100)",
                rpt.health_score
            ),
            organization_label: rpt.organization_name.clone(),
            period_label: format!(
                "{} / {} Controls Passed · {} Open Findings",
                rpt.controls_passed, rpt.total_controls, rpt.open_findings_count
            ),
            currency_code: rpt.currency_code.clone(),
            generated_at: rpt.generated_at.to_rfc3339(),
            headers: vec![
                "Code / Key".into(),
                "Kind / Severity".into(),
                "Status".into(),
                "Title".into(),
                "Details".into(),
            ],
            rows,
        };

        let (ext, ctype, bytes) = match fmt.as_str() {
            "csv" => ("csv", "text/csv; charset=utf-8", render_csv(&table)),
            "xlsx" => (
                "xlsx",
                "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
                render_xlsx(&table),
            ),
            "pdf" => ("pdf", "application/pdf", render_pdf(&table)),
            "json" => (
                "json",
                "application/json",
                serde_json::to_vec_pretty(&rpt).unwrap_or_default(),
            ),
            _ => unreachable!(),
        };

        Ok((format!("audit-pack.{}", ext), ctype, bytes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_audit_health_score_and_clears_reviewed_findings() {
        let controls = vec![
            AuditControlCheck {
                check_code: "CTRL-1".into(),
                title: "DE".into(),
                category: "integrity".into(),
                status: "passed".into(),
                summary: "".into(),
                issue_count: 0,
            },
            AuditControlCheck {
                check_code: "CTRL-2".into(),
                title: "SoD".into(),
                category: "segregation_of_duties".into(),
                status: "warning".into(),
                summary: "".into(),
                issue_count: 1,
            },
        ];
        let mut findings = vec![AuditFinding {
            finding_key: "sod:1".into(),
            category: "segregation_of_duties".into(),
            severity: "high".into(),
            title: "Self-approved".into(),
            description: "".into(),
            recommendation: "".into(),
            resource_type: None,
            resource_id: None,
            reference: None,
            amount: None,
            currency_code: None,
            event_date: None,
            workpaper_status: "open".into(),
            auditor_notes: "".into(),
        }];
        // 100 - 5 (warning) - 10 (open high) = 85
        assert_eq!(compute_audit_health_score(&controls, &findings), 85);

        findings[0].workpaper_status = "cleared".into();
        // Cleared findings don't deduct severity penalty: 100 - 5 = 95
        assert_eq!(compute_audit_health_score(&controls, &findings), 95);
    }
}
