use chrono::{Datelike, Duration, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

use crate::common::{
    billing::resolve_org_account_codes_tx,
    context::{AuthContext, SourceInterface},
    error::AppError,
};
use crate::config::AppConfig;
use crate::modules::{
    accounts_payable::service::AccountsPayableService,
    accounts_receivable::{model::RecordInvoicePaymentRequest, service::AccountsReceivableService},
    audit::{model::AuditEvent, service::AuditService},
    commercial::service::CommercialService,
    documents::{model::DocumentDetail, service::DocumentsService},
    journal_entries::{
        model::JournalLineInput,
        service::{JournalService, SystemJournalParams},
    },
    projects_orders::service::ProjectsOrdersService,
    rbac::service::RbacService,
    recurring::service::advance_schedule_date,
    reporting::service::ReportingService,
    taxation::templates::COMPLIANCE_DISCLAIMER,
};

use super::model::{
    CreatePortalTokenRequest, CreatePortalTokenResponse, CreateScheduledReportRequest,
    CreateWorkflowRuleRequest, DeductTdsRequest, DepositTdsRequest,
    GenerateIndiaComplianceDocRequest, Gstr2bEntryView, Gstr2bReconciliation,
    Gstr2bReconciliationDetail, IndiaEInvoiceRecord, PortalComment, PortalCommentRequest,
    PortalPayInvoiceRequest, PortalTokenRecord, PortalWorkspace, ReconcileGstr2bRequest,
    ScheduledReport, TdsDeduction, TdsSectionSpec, WorkflowExecution, WorkflowRule,
};

pub struct AutomationComplianceService;

fn hash_portal_token(raw: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(raw.as_bytes());
    hex::encode(hasher.finalize())
}

impl AutomationComplianceService {
    // =========================================================================
    // Workflow Rules & Scheduled Reports
    // =========================================================================

    pub async fn list_workflow_rules(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
    ) -> Result<Vec<WorkflowRule>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "workflow:read").await?;
        let rows = sqlx::query_as::<_, WorkflowRule>(
            r#"
            SELECT id, tenant_id, organization_id, name, trigger_event, threshold_amount,
                   overdue_days, action_type, webhook_url, is_active, execution_count,
                   last_executed_at, created_at, updated_at
            FROM workflow_rules
            WHERE tenant_id = $1 AND organization_id = $2
            ORDER BY created_at DESC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }

    pub async fn create_workflow_rule(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: CreateWorkflowRuleRequest,
    ) -> Result<WorkflowRule, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "workflow:manage").await?;
        let trigger = req.trigger_event.trim();
        let action = req.action_type.trim();
        if req.name.trim().is_empty() {
            return Err(AppError::Validation(
                "Workflow rule name is required".into(),
            ));
        }
        if !matches!(
            trigger,
            "bill_over_threshold"
                | "invoice_overdue_reminder"
                | "scheduled_digest"
                | "document_uploaded"
        ) {
            return Err(AppError::Validation("Unsupported trigger_event".into()));
        }
        if !matches!(
            action,
            "flag_approval" | "send_reminder_log" | "webhook_notify" | "email_digest_log"
        ) {
            return Err(AppError::Validation("Unsupported action_type".into()));
        }

        let row = sqlx::query_as::<_, WorkflowRule>(
            r#"
            INSERT INTO workflow_rules (
                tenant_id, organization_id, name, trigger_event, threshold_amount,
                overdue_days, action_type, webhook_url, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
            RETURNING id, tenant_id, organization_id, name, trigger_event, threshold_amount,
                      overdue_days, action_type, webhook_url, is_active, execution_count,
                      last_executed_at, created_at, updated_at
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(req.name.trim())
        .bind(trigger)
        .bind(req.threshold_amount)
        .bind(req.overdue_days.or(Some(7)))
        .bind(action)
        .bind(req.webhook_url.as_deref().map(str::trim))
        .bind(ctx.user_id)
        .fetch_one(pool)
        .await?;

        Ok(row)
    }

    pub async fn execute_workflow_rule(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        rule_id: Uuid,
        as_of_date: Option<NaiveDate>,
    ) -> Result<WorkflowExecution, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "workflow:manage").await?;
        let rule = sqlx::query_as::<_, WorkflowRule>(
            r#"
            SELECT id, tenant_id, organization_id, name, trigger_event, threshold_amount,
                   overdue_days, action_type, webhook_url, is_active, execution_count,
                   last_executed_at, created_at, updated_at
            FROM workflow_rules
            WHERE id = $1 AND tenant_id = $2 AND organization_id = $3
            "#,
        )
        .bind(rule_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Workflow rule not found".into()))?;

        let as_of = as_of_date.unwrap_or_else(|| Utc::now().date_naive());
        let (matched_count, summary, details) = match rule.trigger_event.as_str() {
            "bill_over_threshold" => {
                let threshold = rule.threshold_amount.unwrap_or(Decimal::new(100000, 2));
                let bills: Vec<(Uuid, String, Decimal)> = sqlx::query_as(
                    r#"
                    SELECT id, bill_number, total_amount
                    FROM bills
                    WHERE tenant_id = $1 AND organization_id = $2
                      AND status = 'draft' AND total_amount >= $3
                    "#,
                )
                .bind(ctx.tenant_id)
                .bind(org_id)
                .bind(threshold)
                .fetch_all(pool)
                .await?;
                let items: Vec<_> = bills
                    .iter()
                    .map(|(id, num, amt)| json!({ "bill_id": id, "bill_number": num, "total_amount": amt.to_string() }))
                    .collect();
                (
                    bills.len() as i32,
                    format!("Flagged {} draft bill(s) >= {}", bills.len(), threshold),
                    json!({ "threshold": threshold.to_string(), "bills": items }),
                )
            }
            "invoice_overdue_reminder" => {
                let days = rule.overdue_days.unwrap_or(7).max(0);
                let cutoff = as_of - Duration::days(i64::from(days));
                let invs: Vec<(Uuid, String, NaiveDate, Decimal)> = sqlx::query_as(
                    r#"
                    SELECT id, invoice_number, due_date, (total_amount - amount_paid)
                    FROM invoices
                    WHERE tenant_id = $1 AND organization_id = $2
                      AND status IN ('approved', 'sent', 'partially_paid')
                      AND due_date <= $3 AND (total_amount - amount_paid) > 0
                    "#,
                )
                .bind(ctx.tenant_id)
                .bind(org_id)
                .bind(cutoff)
                .fetch_all(pool)
                .await?;
                let items: Vec<_> = invs
                    .iter()
                    .map(|(id, num, due, bal)| json!({ "invoice_id": id, "invoice_number": num, "due_date": due.to_string(), "balance": bal.to_string() }))
                    .collect();
                (
                    invs.len() as i32,
                    format!(
                        "Queued payment reminders for {} overdue invoice(s)",
                        invs.len()
                    ),
                    json!({ "cutoff_date": cutoff.to_string(), "invoices": items }),
                )
            }
            _ => {
                let forecast = ReportingService::cash_flow_forecast(
                    pool,
                    ctx,
                    org_id,
                    crate::modules::reporting::model::CashFlowForecastQuery {
                        as_of_date: Some(as_of),
                    },
                )
                .await?;
                (
                    1,
                    format!(
                        "Generated digest: liquid cash {} {}",
                        forecast.current_cash_balance, forecast.currency_code
                    ),
                    serde_json::to_value(forecast).unwrap_or_else(|_| json!({})),
                )
            }
        };

        let mut tx = pool.begin().await?;
        let exec = sqlx::query_as::<_, WorkflowExecution>(
            r#"
            INSERT INTO workflow_executions (
                tenant_id, organization_id, rule_id, status, matched_count, summary, details_json
            )
            VALUES ($1, $2, $3, 'executed', $4, $5, $6)
            RETURNING id, rule_id, status, matched_count, summary, details_json, executed_at
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(rule.id)
        .bind(matched_count)
        .bind(&summary)
        .bind(&details)
        .fetch_one(&mut *tx)
        .await?;

        sqlx::query(
            "UPDATE workflow_rules SET execution_count = execution_count + 1, last_executed_at = NOW() WHERE id = $1",
        )
        .bind(rule.id)
        .execute(&mut *tx)
        .await?;

        AuditService::record(
            &mut *tx,
            ctx,
            AuditEvent {
                organization_id: Some(org_id),
                action: "workflow_rule.executed",
                resource_type: "workflow_rule",
                resource_id: Some(rule.id),
                previous_values: None,
                new_values: Some(json!({ "matched_count": matched_count, "summary": summary })),
            },
        )
        .await?;

        tx.commit().await?;
        Ok(exec)
    }

    pub async fn list_scheduled_reports(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
    ) -> Result<Vec<ScheduledReport>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "workflow:read").await?;
        let rows = sqlx::query_as::<_, ScheduledReport>(
            r#"
            SELECT id, tenant_id, organization_id, name, report_type, format, frequency,
                   recipient_email, next_run_date, is_active, last_sent_at, created_at
            FROM scheduled_reports
            WHERE tenant_id = $1 AND organization_id = $2
            ORDER BY next_run_date ASC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }

    pub async fn create_scheduled_report(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: CreateScheduledReportRequest,
    ) -> Result<ScheduledReport, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "workflow:manage").await?;
        let freq = req.frequency.trim().to_lowercase();
        let _ = advance_schedule_date(req.next_run_date, &freq)?;
        let row = sqlx::query_as::<_, ScheduledReport>(
            r#"
            INSERT INTO scheduled_reports (
                tenant_id, organization_id, name, report_type, format, frequency,
                recipient_email, next_run_date, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
            RETURNING id, tenant_id, organization_id, name, report_type, format, frequency,
                      recipient_email, next_run_date, is_active, last_sent_at, created_at
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(req.name.trim())
        .bind(req.report_type.trim())
        .bind(req.format.as_deref().unwrap_or("pdf").trim().to_lowercase())
        .bind(&freq)
        .bind(req.recipient_email.trim())
        .bind(req.next_run_date)
        .bind(ctx.user_id)
        .fetch_one(pool)
        .await?;

        Ok(row)
    }

    pub async fn run_due_scheduled_reports(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        as_of_date: Option<NaiveDate>,
    ) -> Result<Vec<ScheduledReport>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "workflow:manage").await?;
        let as_of = as_of_date.unwrap_or_else(|| Utc::now().date_naive());
        let due = sqlx::query_as::<_, ScheduledReport>(
            r#"
            SELECT id, tenant_id, organization_id, name, report_type, format, frequency,
                   recipient_email, next_run_date, is_active, last_sent_at, created_at
            FROM scheduled_reports
            WHERE tenant_id = $1 AND organization_id = $2
              AND is_active = TRUE AND next_run_date <= $3
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(as_of)
        .fetch_all(pool)
        .await?;

        let mut updated = Vec::new();
        for r in due {
            let next_d = advance_schedule_date(r.next_run_date, &r.frequency)?;
            let row = sqlx::query_as::<_, ScheduledReport>(
                r#"
                UPDATE scheduled_reports
                SET next_run_date = $2, last_sent_at = NOW()
                WHERE id = $1
                RETURNING id, tenant_id, organization_id, name, report_type, format, frequency,
                          recipient_email, next_run_date, is_active, last_sent_at, created_at
                "#,
            )
            .bind(r.id)
            .bind(next_d)
            .fetch_one(pool)
            .await?;
            updated.push(row);
        }
        Ok(updated)
    }

    // =========================================================================
    // Customer & Vendor Self-Service Portals
    // =========================================================================

    pub async fn list_portal_tokens(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
    ) -> Result<Vec<PortalTokenRecord>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "portal:manage").await?;
        let rows = sqlx::query_as::<_, PortalTokenRecord>(
            r#"
            SELECT pt.id, pt.tenant_id, pt.organization_id, pt.portal_type, pt.customer_id,
                   pt.supplier_id, COALESCE(c.name, s.name, '') AS party_name,
                   pt.label, pt.expires_at, pt.is_revoked, pt.created_at
            FROM portal_tokens pt
            LEFT JOIN customers c ON c.id = pt.customer_id
            LEFT JOIN suppliers s ON s.id = pt.supplier_id
            WHERE pt.tenant_id = $1 AND pt.organization_id = $2
            ORDER BY pt.created_at DESC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }

    pub async fn create_portal_token(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: CreatePortalTokenRequest,
    ) -> Result<CreatePortalTokenResponse, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "portal:manage").await?;
        let ptype = req.portal_type.trim().to_lowercase();
        let party_name = match ptype.as_str() {
            "customer" => {
                let cid = req.customer_id.ok_or_else(|| {
                    AppError::Validation("customer_id is required for customer portal".into())
                })?;
                AccountsReceivableService::get_customer(pool, ctx, org_id, cid)
                    .await?
                    .name
            }
            "vendor" => {
                let sid = req.supplier_id.ok_or_else(|| {
                    AppError::Validation("supplier_id is required for vendor portal".into())
                })?;
                AccountsPayableService::get_supplier(pool, ctx, org_id, sid)
                    .await?
                    .name
            }
            _ => {
                return Err(AppError::Validation(
                    "portal_type must be 'customer' or 'vendor'".into(),
                ))
            }
        };

        let raw_token = format!("pt_{}", Uuid::new_v4().simple());
        let token_hash = hash_portal_token(&raw_token);
        let ttl_days = req.expires_in_days.unwrap_or(30).clamp(1, 365);
        let expires_at = Utc::now() + Duration::days(ttl_days);
        let label = req
            .label
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| {
                format!(
                    "{} Portal - {}",
                    if ptype == "customer" {
                        "Customer"
                    } else {
                        "Vendor"
                    },
                    party_name
                )
            });

        let id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO portal_tokens (
                tenant_id, organization_id, portal_type, customer_id, supplier_id,
                token_hash, label, expires_at, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
            RETURNING id
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&ptype)
        .bind(req.customer_id)
        .bind(req.supplier_id)
        .bind(&token_hash)
        .bind(&label)
        .bind(expires_at)
        .bind(ctx.user_id)
        .fetch_one(pool)
        .await?;

        let record = sqlx::query_as::<_, PortalTokenRecord>(
            r#"
            SELECT pt.id, pt.tenant_id, pt.organization_id, pt.portal_type, pt.customer_id,
                   pt.supplier_id, COALESCE(c.name, s.name, '') AS party_name,
                   pt.label, pt.expires_at, pt.is_revoked, pt.created_at
            FROM portal_tokens pt
            LEFT JOIN customers c ON c.id = pt.customer_id
            LEFT JOIN suppliers s ON s.id = pt.supplier_id
            WHERE pt.id = $1
            "#,
        )
        .bind(id)
        .fetch_one(pool)
        .await?;

        Ok(CreatePortalTokenResponse {
            record,
            portal_token: raw_token,
        })
    }

    pub async fn revoke_portal_token(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        token_id: Uuid,
    ) -> Result<(), AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "portal:manage").await?;
        sqlx::query(
            "UPDATE portal_tokens SET is_revoked = TRUE WHERE id = $1 AND tenant_id = $2 AND organization_id = $3",
        )
        .bind(token_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .execute(pool)
        .await?;
        Ok(())
    }

    async fn resolve_portal_token(
        pool: &PgPool,
        raw_token: &str,
    ) -> Result<(PortalTokenRecord, AuthContext), AppError> {
        let hash = hash_portal_token(raw_token.trim());
        let row: Option<(PortalTokenRecord, Uuid)> = sqlx::query_as::<_, (Uuid, Uuid, Uuid, String, Option<Uuid>, Option<Uuid>, String, String, chrono::DateTime<Utc>, bool, chrono::DateTime<Utc>, Uuid)>(
            r#"
            SELECT pt.id, pt.tenant_id, pt.organization_id, pt.portal_type, pt.customer_id,
                   pt.supplier_id, COALESCE(c.name, s.name, '') AS party_name,
                   pt.label, pt.expires_at, pt.is_revoked, pt.created_at,
                   COALESCE(pt.created_by, (SELECT user_id FROM tenant_users WHERE tenant_id = pt.tenant_id LIMIT 1)) AS actor_id
            FROM portal_tokens pt
            LEFT JOIN customers c ON c.id = pt.customer_id
            LEFT JOIN suppliers s ON s.id = pt.supplier_id
            WHERE pt.token_hash = $1
            "#,
        )
        .bind(&hash)
        .fetch_optional(pool)
        .await?
        .map(|r| {
            (
                PortalTokenRecord {
                    id: r.0,
                    tenant_id: r.1,
                    organization_id: r.2,
                    portal_type: r.3,
                    customer_id: r.4,
                    supplier_id: r.5,
                    party_name: r.6,
                    label: r.7,
                    expires_at: r.8,
                    is_revoked: r.9,
                    created_at: r.10,
                },
                r.11,
            )
        });

        let (rec, actor_id) =
            row.ok_or_else(|| AppError::Unauthorized("Invalid portal access token".into()))?;
        if rec.is_revoked || rec.expires_at < Utc::now() {
            return Err(AppError::Unauthorized(
                "Portal link has expired or been revoked".into(),
            ));
        }
        let ctx = AuthContext {
            user_id: actor_id,
            tenant_id: rec.tenant_id,
            email: format!("portal+{}@external.local", rec.id),
            is_super_admin: false,
            source_interface: SourceInterface::RestApi,
            mcp_token_id: None,
            mcp_client_name: None,
            token_scopes: None,
            allowed_organization_ids: Some(vec![rec.organization_id]),
            ip_address: None,
            request_id: None,
        };
        Ok((rec, ctx))
    }

    pub async fn get_portal_workspace(
        pool: &PgPool,
        raw_token: &str,
    ) -> Result<PortalWorkspace, AppError> {
        let (rec, ctx) = Self::resolve_portal_token(pool, raw_token).await?;
        let org_name: String = sqlx::query_scalar("SELECT name FROM organizations WHERE id = $1")
            .bind(rec.organization_id)
            .fetch_one(pool)
            .await?;

        let summary_items = if rec.portal_type == "customer" {
            let cid = rec.customer_id.unwrap();
            let invoices: Vec<(Uuid, String, String, Decimal, Decimal, NaiveDate)> = sqlx::query_as(
                "SELECT id, invoice_number, status, total_amount, amount_paid, due_date FROM invoices WHERE organization_id = $1 AND customer_id = $2 ORDER BY issue_date DESC LIMIT 20",
            )
            .bind(rec.organization_id)
            .bind(cid)
            .fetch_all(pool)
            .await?;
            let quotes: Vec<(Uuid, String, String, Decimal)> = sqlx::query_as(
                "SELECT id, quote_number, status, total_amount FROM quotes WHERE organization_id = $1 AND customer_id = $2 ORDER BY issue_date DESC LIMIT 20",
            )
            .bind(rec.organization_id)
            .bind(cid)
            .fetch_all(pool)
            .await?;
            json!({
                "invoices": invoices.into_iter().map(|(id, num, st, tot, paid, due)| json!({"id": id, "invoice_number": num, "status": st, "total_amount": tot.to_string(), "amount_paid": paid.to_string(), "due_date": due})).collect::<Vec<_>>(),
                "quotes": quotes.into_iter().map(|(id, num, st, tot)| json!({"id": id, "quote_number": num, "status": st, "total_amount": tot.to_string()})).collect::<Vec<_>>(),
            })
        } else {
            let sid = rec.supplier_id.unwrap();
            let bills: Vec<(Uuid, String, String, Decimal, Decimal, NaiveDate)> = sqlx::query_as(
                "SELECT id, bill_number, status, total_amount, amount_paid, due_date FROM bills WHERE organization_id = $1 AND supplier_id = $2 ORDER BY issue_date DESC LIMIT 20",
            )
            .bind(rec.organization_id)
            .bind(sid)
            .fetch_all(pool)
            .await?;
            let pos: Vec<(Uuid, String, String, Decimal)> = sqlx::query_as(
                "SELECT id, po_number, status, total_amount FROM purchase_orders WHERE organization_id = $1 AND supplier_id = $2 ORDER BY issue_date DESC LIMIT 20",
            )
            .bind(rec.organization_id)
            .bind(sid)
            .fetch_all(pool)
            .await?;
            json!({
                "bills": bills.into_iter().map(|(id, num, st, tot, paid, due)| json!({"id": id, "bill_number": num, "status": st, "total_amount": tot.to_string(), "amount_paid": paid.to_string(), "due_date": due})).collect::<Vec<_>>(),
                "purchase_orders": pos.into_iter().map(|(id, num, st, tot)| json!({"id": id, "po_number": num, "status": st, "total_amount": tot.to_string()})).collect::<Vec<_>>(),
            })
        };

        let party_id = rec.customer_id.or(rec.supplier_id).unwrap();
        let comments = sqlx::query_as::<_, PortalComment>(
            r#"
            SELECT id, author_type, author_name, resource_type, resource_id, comment, created_at
            FROM portal_comments
            WHERE tenant_id = $1 AND organization_id = $2 AND portal_token_id = $3
            ORDER BY created_at DESC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(rec.organization_id)
        .bind(rec.id)
        .fetch_all(pool)
        .await?;

        Ok(PortalWorkspace {
            portal_type: rec.portal_type,
            organization_id: rec.organization_id,
            organization_name: org_name,
            party_id,
            party_name: rec.party_name,
            summary_items,
            comments,
        })
    }

    pub async fn portal_add_comment(
        pool: &PgPool,
        raw_token: &str,
        req: PortalCommentRequest,
    ) -> Result<PortalComment, AppError> {
        let (rec, _ctx) = Self::resolve_portal_token(pool, raw_token).await?;
        let row = sqlx::query_as::<_, PortalComment>(
            r#"
            INSERT INTO portal_comments (
                tenant_id, organization_id, portal_token_id, author_type, author_name,
                resource_type, resource_id, comment
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            RETURNING id, author_type, author_name, resource_type, resource_id, comment, created_at
            "#,
        )
        .bind(rec.tenant_id)
        .bind(rec.organization_id)
        .bind(rec.id)
        .bind(&rec.portal_type)
        .bind(&rec.party_name)
        .bind(req.resource_type.trim())
        .bind(req.resource_id)
        .bind(req.comment.trim())
        .fetch_one(pool)
        .await?;
        Ok(row)
    }

    pub async fn portal_accept_quote(
        pool: &PgPool,
        raw_token: &str,
        quote_id: Uuid,
    ) -> Result<serde_json::Value, AppError> {
        let (rec, ctx) = Self::resolve_portal_token(pool, raw_token).await?;
        if rec.portal_type != "customer" {
            return Err(AppError::Forbidden("Customer portal required".into()));
        }
        let q = CommercialService::get_quote(pool, &ctx, rec.organization_id, quote_id).await?;
        if Some(q.quote.customer_id) != rec.customer_id {
            return Err(AppError::Forbidden(
                "Quote belongs to another customer".into(),
            ));
        }
        let res = CommercialService::transition_quote(
            pool,
            &ctx,
            rec.organization_id,
            quote_id,
            "accept",
        )
        .await?;
        Ok(serde_json::to_value(res).unwrap_or_else(|_| json!({})))
    }

    pub async fn portal_pay_invoice(
        pool: &PgPool,
        raw_token: &str,
        req: PortalPayInvoiceRequest,
    ) -> Result<serde_json::Value, AppError> {
        let (rec, ctx) = Self::resolve_portal_token(pool, raw_token).await?;
        if rec.portal_type != "customer" {
            return Err(AppError::Forbidden("Customer portal required".into()));
        }
        let inv =
            AccountsReceivableService::get_invoice(pool, &ctx, rec.organization_id, req.invoice_id)
                .await?;
        if Some(inv.invoice.customer_id) != rec.customer_id {
            return Err(AppError::Forbidden(
                "Invoice belongs to another customer".into(),
            ));
        }
        let paid = AccountsReceivableService::record_payment(
            pool,
            &ctx,
            rec.organization_id,
            req.invoice_id,
            RecordInvoicePaymentRequest {
                payment_date: Utc::now().date_naive(),
                amount: req.amount,
                cash_account_id: None,
                exchange_rate: None,
                payment_method: Some(req.payment_method.unwrap_or_else(|| "online_link".into())),
                reference: req.reference.or_else(|| Some("PORTAL-PAY-LINK".into())),
                notes: Some("Paid via Customer Self-Service Portal Link".into()),
            },
        )
        .await?;
        Ok(serde_json::to_value(paid).unwrap_or_else(|_| json!({})))
    }

    pub async fn portal_upload_vendor_bill(
        pool: &PgPool,
        config: &AppConfig,
        raw_token: &str,
        file_name: &str,
        mime_type: Option<&str>,
        bytes: Vec<u8>,
    ) -> Result<DocumentDetail, AppError> {
        let (rec, ctx) = Self::resolve_portal_token(pool, raw_token).await?;
        if rec.portal_type != "vendor" {
            return Err(AppError::Forbidden("Vendor portal required".into()));
        }
        DocumentsService::store_uploaded_bytes(
            pool,
            config,
            &ctx,
            rec.organization_id,
            file_name,
            mime_type,
            Some("supplier_invoice"),
            bytes,
            true,
        )
        .await
    }

    // =========================================================================
    // India Compliance Pack (TDS Sections, GSTR-2B, e-Invoice IRN, e-Way Bill)
    // =========================================================================

    pub fn list_tds_sections() -> Vec<TdsSectionSpec> {
        vec![
            TdsSectionSpec {
                section_code: "194C-IND",
                title: "Sec 194C Contractors (Individual/HUF)",
                default_rate: Decimal::new(1, 0),
            },
            TdsSectionSpec {
                section_code: "194C-CO",
                title: "Sec 194C Contractors (Company)",
                default_rate: Decimal::new(2, 0),
            },
            TdsSectionSpec {
                section_code: "194J",
                title: "Sec 194J Professional / Technical Services",
                default_rate: Decimal::new(10, 0),
            },
            TdsSectionSpec {
                section_code: "194H",
                title: "Sec 194H Commission / Brokerage",
                default_rate: Decimal::new(5, 0),
            },
            TdsSectionSpec {
                section_code: "194I",
                title: "Sec 194I Rent (Land/Building/Machinery)",
                default_rate: Decimal::new(10, 0),
            },
            TdsSectionSpec {
                section_code: "194A",
                title: "Sec 194A Interest other than securities",
                default_rate: Decimal::new(10, 0),
            },
        ]
    }

    pub async fn list_tds_deductions(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
    ) -> Result<Vec<TdsDeduction>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "tax:read").await?;
        let rows = sqlx::query_as::<_, TdsDeduction>(
            r#"
            SELECT td.id, td.tenant_id, td.organization_id, td.deduction_number, td.section_code,
                   td.supplier_id, s.name AS supplier_name, td.bill_id, td.deduction_date,
                   td.gross_amount, td.tds_rate, td.tds_amount, td.net_payable, td.challan_number,
                   td.status, td.journal_entry_id, td.created_at
            FROM tds_deductions td
            JOIN suppliers s ON s.id = td.supplier_id
            WHERE td.tenant_id = $1 AND td.organization_id = $2
            ORDER BY td.deduction_date DESC, td.created_at DESC
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }

    pub async fn deduct_tds(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: DeductTdsRequest,
    ) -> Result<TdsDeduction, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "compliance_in:manage").await?;
        if req.gross_amount <= Decimal::ZERO || req.tds_rate <= Decimal::ZERO {
            return Err(AppError::Validation(
                "gross_amount and tds_rate must be positive".into(),
            ));
        }
        let sup = AccountsPayableService::get_supplier(pool, ctx, org_id, req.supplier_id).await?;
        let tds_amount = (req.gross_amount * req.tds_rate / Decimal::from(100)).round_dp(2);
        let net_payable = req.gross_amount - tds_amount;

        let mut tx = pool.begin().await?;
        let fn_ccy: String = sqlx::query_scalar(
            "SELECT functional_currency FROM organizations WHERE id = $1 AND tenant_id = $2",
        )
        .bind(org_id)
        .bind(ctx.tenant_id)
        .fetch_one(&mut *tx)
        .await?;

        let ap_acct = resolve_org_account_codes_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            sup.payable_account_id,
            &["2010"],
            "Accounts Payable",
        )
        .await?;
        let tds_acct = resolve_org_account_codes_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            None,
            &["2250", "2200"],
            "TDS Payable",
        )
        .await?;

        let count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM tds_deductions WHERE organization_id = $1")
                .bind(org_id)
                .fetch_one(&mut *tx)
                .await?;
        let ded_num = format!("TDS-{}-{:05}", req.deduction_date.year(), count + 1);

        let je_id = JournalService::post_system_journal_tx(
            &mut tx,
            ctx,
            org_id,
            SystemJournalParams {
                transaction_date: req.deduction_date,
                posting_date: req.deduction_date,
                currency_code: fn_ccy,
                exchange_rate: Decimal::ONE,
                exchange_rate_date: Some(req.deduction_date),
                exchange_rate_source: "tds_deduction".into(),
                reference_number: Some(ded_num.clone()),
                description: format!("TDS {} deducted for {}", req.section_code, sup.name),
                source_type: "tds_deduction".into(),
                source_id: org_id,
                lines: vec![
                    JournalLineInput {
                        account_id: ap_acct,
                        description: Some(format!("TDS withheld {} ({})", ded_num, sup.name)),
                        debit_amount: tds_amount,
                        credit_amount: Decimal::ZERO,
                    },
                    JournalLineInput {
                        account_id: tds_acct,
                        description: Some(format!("TDS Payable Sec {}", req.section_code)),
                        debit_amount: Decimal::ZERO,
                        credit_amount: tds_amount,
                    },
                ],
            },
        )
        .await?;

        if let Some(bid) = req.bill_id {
            let b_row: Option<(Decimal, Decimal, String)> = sqlx::query_as(
                "SELECT total_amount, amount_paid, status FROM bills WHERE id = $1 AND organization_id = $2 FOR UPDATE",
            )
            .bind(bid)
            .bind(org_id)
            .fetch_optional(&mut *tx)
            .await?;
            if let Some((tot, paid, st)) = b_row {
                if matches!(st.as_str(), "approved" | "partially_paid") && paid + tds_amount <= tot
                {
                    let new_paid = paid + tds_amount;
                    let new_st = if new_paid >= tot {
                        "paid"
                    } else {
                        "partially_paid"
                    };
                    sqlx::query("UPDATE bills SET amount_paid = $2, status = $3 WHERE id = $1")
                        .bind(bid)
                        .bind(new_paid)
                        .bind(new_st)
                        .execute(&mut *tx)
                        .await?;
                }
            }
        }

        let id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO tds_deductions (
                tenant_id, organization_id, deduction_number, section_code, supplier_id,
                bill_id, deduction_date, gross_amount, tds_rate, tds_amount, net_payable,
                journal_entry_id, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
            RETURNING id
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&ded_num)
        .bind(req.section_code.trim().to_uppercase())
        .bind(sup.id)
        .bind(req.bill_id)
        .bind(req.deduction_date)
        .bind(req.gross_amount)
        .bind(req.tds_rate)
        .bind(tds_amount)
        .bind(net_payable)
        .bind(je_id)
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        tx.commit().await?;
        let rows = Self::list_tds_deductions(pool, ctx, org_id).await?;
        Ok(rows.into_iter().find(|r| r.id == id).unwrap())
    }

    pub async fn deposit_tds_challan(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        tds_id: Uuid,
        req: DepositTdsRequest,
    ) -> Result<TdsDeduction, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "compliance_in:manage").await?;
        let mut tx = pool.begin().await?;
        let row = sqlx::query_as::<_, TdsDeduction>(
            r#"
            SELECT td.id, td.tenant_id, td.organization_id, td.deduction_number, td.section_code,
                   td.supplier_id, s.name AS supplier_name, td.bill_id, td.deduction_date,
                   td.gross_amount, td.tds_rate, td.tds_amount, td.net_payable, td.challan_number,
                   td.status, td.journal_entry_id, td.created_at
            FROM tds_deductions td
            JOIN suppliers s ON s.id = td.supplier_id
            WHERE td.id = $1 AND td.tenant_id = $2 AND td.organization_id = $3
            FOR UPDATE OF td
            "#,
        )
        .bind(tds_id)
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| AppError::NotFound("TDS deduction not found".into()))?;
        if row.status == "deposited" {
            return Err(AppError::Conflict("TDS challan already deposited".into()));
        }

        let fn_ccy: String =
            sqlx::query_scalar("SELECT functional_currency FROM organizations WHERE id = $1")
                .bind(org_id)
                .fetch_one(&mut *tx)
                .await?;
        let tds_acct = resolve_org_account_codes_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            None,
            &["2250", "2200"],
            "TDS Payable",
        )
        .await?;
        let cash_acct = resolve_org_account_codes_tx(
            &mut tx,
            ctx.tenant_id,
            org_id,
            req.cash_account_id,
            &["1010", "1020"],
            "Cash / Bank",
        )
        .await?;

        JournalService::post_system_journal_tx(
            &mut tx,
            ctx,
            org_id,
            SystemJournalParams {
                transaction_date: req.deposit_date,
                posting_date: req.deposit_date,
                currency_code: fn_ccy,
                exchange_rate: Decimal::ONE,
                exchange_rate_date: Some(req.deposit_date),
                exchange_rate_source: "tds_challan_deposit".into(),
                reference_number: Some(req.challan_number.trim().to_string()),
                description: format!(
                    "Deposit TDS {} Challan {}",
                    row.deduction_number,
                    req.challan_number.trim()
                ),
                source_type: "tds_deduction".into(),
                source_id: row.id,
                lines: vec![
                    JournalLineInput {
                        account_id: tds_acct,
                        description: Some(format!("Remit TDS Sec {}", row.section_code)),
                        debit_amount: row.tds_amount,
                        credit_amount: Decimal::ZERO,
                    },
                    JournalLineInput {
                        account_id: cash_acct,
                        description: Some(format!("Challan {}", req.challan_number.trim())),
                        debit_amount: Decimal::ZERO,
                        credit_amount: row.tds_amount,
                    },
                ],
            },
        )
        .await?;

        sqlx::query(
            "UPDATE tds_deductions SET status = 'deposited', challan_number = $2 WHERE id = $1",
        )
        .bind(tds_id)
        .bind(req.challan_number.trim())
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        let rows = Self::list_tds_deductions(pool, ctx, org_id).await?;
        Ok(rows.into_iter().find(|r| r.id == tds_id).unwrap())
    }

    pub async fn list_gstr2b(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
    ) -> Result<Vec<Gstr2bReconciliation>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "tax:read").await?;
        let rows = sqlx::query_as::<_, Gstr2bReconciliation>(
            "SELECT id, tenant_id, organization_id, return_period, total_entries, matched_count, mismatch_count, missing_in_books_count, eligible_itc_total, created_at FROM gstr2b_reconciliations WHERE tenant_id = $1 AND organization_id = $2 ORDER BY created_at DESC",
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }

    pub async fn reconcile_gstr2b(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: ReconcileGstr2bRequest,
    ) -> Result<Gstr2bReconciliationDetail, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "compliance_in:manage").await?;
        if req.entries.is_empty() {
            return Err(AppError::Validation("GSTR-2B entries list is empty".into()));
        }

        let bills: Vec<(Uuid, String, Option<String>, Decimal, Decimal)> = sqlx::query_as(
            r#"
            SELECT b.id, b.bill_number, b.supplier_invoice_number, b.subtotal, b.tax_total
            FROM bills b
            WHERE b.tenant_id = $1 AND b.organization_id = $2
              AND b.status IN ('approved', 'partially_paid', 'paid')
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;

        let mut tx = pool.begin().await?;
        let recon_id: Uuid = sqlx::query_scalar(
            "INSERT INTO gstr2b_reconciliations (tenant_id, organization_id, return_period, created_by) VALUES ($1, $2, $3, $4) RETURNING id",
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(req.return_period.trim())
        .bind(ctx.user_id)
        .fetch_one(&mut *tx)
        .await?;

        let mut matched = 0i32;
        let mut mismatch = 0i32;
        let mut missing = 0i32;
        let mut eligible_itc = Decimal::ZERO;

        for e in &req.entries {
            let inv_norm = e.invoice_number.trim().to_uppercase();
            let found = bills.iter().find(|(_, bnum, sup_inv, _, _)| {
                sup_inv
                    .as_deref()
                    .map(|s| s.trim().to_uppercase() == inv_norm)
                    .unwrap_or(false)
                    || bnum.trim().to_uppercase() == inv_norm
            });

            let (matched_bill_id, match_status, notes) = match found {
                Some((bid, _, _, sub, tax)) => {
                    if (*sub - e.taxable_value).abs() <= Decimal::ONE
                        && (*tax - e.tax_amount).abs() <= Decimal::ONE
                    {
                        matched += 1;
                        eligible_itc += e.tax_amount;
                        (
                            Some(*bid),
                            "matched".to_string(),
                            "100% ITC matched with AP Bill".to_string(),
                        )
                    } else {
                        mismatch += 1;
                        (
                            Some(*bid),
                            "amount_mismatch".to_string(),
                            format!(
                                "Book taxable/tax ({} / {}) differs from GSTR-2B ({} / {})",
                                sub, tax, e.taxable_value, e.tax_amount
                            ),
                        )
                    }
                }
                None => {
                    missing += 1;
                    (
                        None,
                        "missing_in_books".to_string(),
                        "Supplier invoice missing in Accounts Payable".to_string(),
                    )
                }
            };

            sqlx::query(
                r#"
                INSERT INTO gstr2b_entries (
                    tenant_id, organization_id, reconciliation_id, supplier_gstin,
                    supplier_name, invoice_number, invoice_date, taxable_value, tax_amount,
                    matched_bill_id, match_status, notes
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
                "#,
            )
            .bind(ctx.tenant_id)
            .bind(org_id)
            .bind(recon_id)
            .bind(e.supplier_gstin.trim().to_uppercase())
            .bind(e.supplier_name.trim())
            .bind(e.invoice_number.trim())
            .bind(e.invoice_date)
            .bind(e.taxable_value)
            .bind(e.tax_amount)
            .bind(matched_bill_id)
            .bind(&match_status)
            .bind(&notes)
            .execute(&mut *tx)
            .await?;
        }

        let summary = sqlx::query_as::<_, Gstr2bReconciliation>(
            r#"
            UPDATE gstr2b_reconciliations
            SET total_entries = $2, matched_count = $3, mismatch_count = $4,
                missing_in_books_count = $5, eligible_itc_total = $6
            WHERE id = $1
            RETURNING id, tenant_id, organization_id, return_period, total_entries,
                      matched_count, mismatch_count, missing_in_books_count, eligible_itc_total, created_at
            "#,
        )
        .bind(recon_id)
        .bind(req.entries.len() as i32)
        .bind(matched)
        .bind(mismatch)
        .bind(missing)
        .bind(eligible_itc)
        .fetch_one(&mut *tx)
        .await?;

        let entries = sqlx::query_as::<_, Gstr2bEntryView>(
            "SELECT id, supplier_gstin, supplier_name, invoice_number, invoice_date, taxable_value, tax_amount, matched_bill_id, match_status, notes FROM gstr2b_entries WHERE reconciliation_id = $1 ORDER BY invoice_date ASC",
        )
        .bind(recon_id)
        .fetch_all(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(Gstr2bReconciliationDetail { summary, entries })
    }

    pub async fn list_einvoice_records(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
    ) -> Result<Vec<IndiaEInvoiceRecord>, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "tax:read").await?;
        let rows = sqlx::query_as::<_, IndiaEInvoiceRecord>(
            "SELECT id, tenant_id, organization_id, document_type, invoice_id, challan_id, irn, ack_number, ack_date, eway_bill_number, signed_qr_payload, payload_json, status, created_at FROM india_einvoice_records WHERE tenant_id = $1 AND organization_id = $2 ORDER BY created_at DESC",
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .fetch_all(pool)
        .await?;
        Ok(rows)
    }

    pub async fn generate_india_compliance_doc(
        pool: &PgPool,
        ctx: &AuthContext,
        org_id: Uuid,
        req: GenerateIndiaComplianceDocRequest,
    ) -> Result<IndiaEInvoiceRecord, AppError> {
        RbacService::require_permission(pool, ctx, Some(org_id), "compliance_in:manage").await?;
        let dtype = req.document_type.trim().to_lowercase();
        let org_tax: (String, Option<String>) = sqlx::query_as(
            "SELECT name, tax_id FROM organizations WHERE id = $1 AND tenant_id = $2",
        )
        .bind(org_id)
        .bind(ctx.tenant_id)
        .fetch_one(pool)
        .await?;

        let (irn, ack_no, ewb_no, qr_payload, payload) = match dtype.as_str() {
            "einvoice" => {
                let iid = req.invoice_id.ok_or_else(|| {
                    AppError::Validation("invoice_id is required for e-Invoice generation".into())
                })?;
                let inv = AccountsReceivableService::get_invoice(pool, ctx, org_id, iid).await?;
                let cust = AccountsReceivableService::get_customer(
                    pool,
                    ctx,
                    org_id,
                    inv.invoice.customer_id,
                )
                .await?;
                let raw_key = format!(
                    "{}|{}|{}|{}",
                    org_tax.1.as_deref().unwrap_or("UNREGISTERED"),
                    inv.invoice.invoice_number,
                    inv.invoice.issue_date,
                    inv.invoice.total_amount
                );
                let irn_hash = hash_portal_token(&raw_key);
                let ack = format!("ACK{}", inv.invoice.issue_date.format("%Y%m%d"));
                let qr = format!(
                    "IRP:v1|IRN={}|Inv={}|Tot={}",
                    &irn_hash[..24],
                    inv.invoice.invoice_number,
                    inv.invoice.total_amount
                );
                let schema = json!({
                    "Version": "1.1",
                    "Disclaimer": COMPLIANCE_DISCLAIMER,
                    "TranDtls": { "TaxSch": "GST", "SupTyp": "B2B" },
                    "DocDtls": { "Typ": "INV", "No": inv.invoice.invoice_number, "Dt": inv.invoice.issue_date.to_string() },
                    "SellerDtls": { "Gstin": org_tax.1, "LglNm": org_tax.0 },
                    "BuyerDtls": { "Gstin": cust.tax_id, "LglNm": cust.name },
                    "ValDtls": { "AssVal": inv.invoice.subtotal.to_string(), "TotInvVal": inv.invoice.total_amount.to_string() }
                });
                (Some(irn_hash), Some(ack), None, Some(qr), schema)
            }
            "eway_bill" => {
                let (doc_no, doc_date, party_name, amt) = if let Some(iid) = req.invoice_id {
                    let inv =
                        AccountsReceivableService::get_invoice(pool, ctx, org_id, iid).await?;
                    (
                        inv.invoice.invoice_number,
                        inv.invoice.issue_date,
                        inv.invoice.customer_name,
                        inv.invoice.total_amount,
                    )
                } else if let Some(cid) = req.challan_id {
                    let dc = ProjectsOrdersService::fetch_challan_detail(
                        pool,
                        ctx.tenant_id,
                        org_id,
                        cid,
                    )
                    .await?;
                    (
                        dc.challan.challan_number,
                        dc.challan.challan_date,
                        dc.challan.customer_name.unwrap_or_default(),
                        Decimal::ZERO,
                    )
                } else {
                    return Err(AppError::Validation(
                        "Provide invoice_id or challan_id for e-Way Bill".into(),
                    ));
                };
                let ewb = format!(
                    "EWB{}{:04}",
                    doc_date.format("%y%m%d"),
                    (doc_no.len() * 137) % 9999
                );
                let schema = json!({
                    "Disclaimer": COMPLIANCE_DISCLAIMER,
                    "DocNo": doc_no,
                    "DocDate": doc_date.to_string(),
                    "Recipient": party_name,
                    "TotalValue": amt.to_string(),
                    "TransporterId": req.transporter_id,
                    "VehicleNo": req.vehicle_number,
                    "TransDistanceKm": req.distance_km.unwrap_or(50)
                });
                (None, None, Some(ewb), None, schema)
            }
            _ => {
                return Err(AppError::Validation(
                    "document_type must be 'einvoice' or 'eway_bill'".into(),
                ))
            }
        };

        let row = sqlx::query_as::<_, IndiaEInvoiceRecord>(
            r#"
            INSERT INTO india_einvoice_records (
                tenant_id, organization_id, document_type, invoice_id, challan_id,
                irn, ack_number, ack_date, eway_bill_number, signed_qr_payload, payload_json, created_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, CASE WHEN $6 IS NOT NULL THEN NOW() ELSE NULL END, $8, $9, $10, $11)
            RETURNING id, tenant_id, organization_id, document_type, invoice_id, challan_id,
                      irn, ack_number, ack_date, eway_bill_number, signed_qr_payload, payload_json,
                      status, created_at
            "#,
        )
        .bind(ctx.tenant_id)
        .bind(org_id)
        .bind(&dtype)
        .bind(req.invoice_id)
        .bind(req.challan_id)
        .bind(&irn)
        .bind(&ack_no)
        .bind(&ewb_no)
        .bind(&qr_payload)
        .bind(&payload)
        .bind(ctx.user_id)
        .fetch_one(pool)
        .await?;

        Ok(row)
    }
}
