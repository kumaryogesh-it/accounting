use chrono::NaiveDate;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

use crate::common::{context::AuthContext, error::AppError};
use crate::mcp::protocol::McpToolDefinition;
use crate::modules::{
    automation_compliance::{
        model::{
            CreatePortalTokenRequest, CreateScheduledReportRequest, CreateWorkflowRuleRequest,
            DeductTdsRequest, DepositTdsRequest, GenerateIndiaComplianceDocRequest,
            ReconcileGstr2bRequest,
        },
        service::AutomationComplianceService,
    },
    controls::{
        model::{
            AssignJournalTagsRequest, BulkRecategorizeRequest, CreateReportingTagRequest,
            CreateTagValueInput, CsvImportRequest, SetModuleLockRequest,
        },
        service::ControlsService,
    },
    operations::{
        model::{
            CreateExpenseClaimRequest, CreateInventoryAdjustmentRequest, CreatePriceListRequest,
            ReimburseExpenseRequest,
        },
        service::OperationsService,
    },
    projects_orders::{
        model::{
            ApplyRetainerRequest, BillTimeEntriesRequest, CollectRetainerRequest,
            CreateDeliveryChallanRequest, CreateProjectRequest, CreateRetainerRequest,
            CreateSalesOrderRequest, LogTimeEntryRequest,
        },
        service::ProjectsOrdersService,
    },
    recurring::{model::CreateRecurringJournalRequest, service::RecurringService},
    reporting::{model::TagPnlSummaryQuery, service::ReportingService},
};

fn org_prop() -> Value {
    json!({ "type": "string", "format": "uuid" })
}

fn parse<T: serde::de::DeserializeOwned>(val: Value) -> Result<T, AppError> {
    serde_json::from_value(val)
        .map_err(|e| AppError::Validation(format!("Invalid tool arguments: {}", e)))
}

pub fn zoho_suite_tool_definitions() -> Vec<McpToolDefinition> {
    vec![
        McpToolDefinition {
            name: "reporting_tag_list",
            description: "List reporting tags (departments, cost centers, branches) and their tag values.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": { "organization_id": org_prop() },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "reporting_tag_create",
            description: "Create a reporting tag / cost center dimension with initial tag values.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "payload"],
                "properties": { "organization_id": org_prop(), "payload": { "type": "object" } },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "journal_tag_assign",
            description: "Assign reporting tag values onto journal lines for dimensional P&L reporting.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "journal_id", "payload"],
                "properties": {
                    "organization_id": org_prop(),
                    "journal_id": { "type": "string", "format": "uuid" },
                    "payload": { "type": "object" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "report_tag_pnl",
            description: "Generate dimensional Profit & Loss breakdown grouped by Reporting Tag / Cost Center value.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "tag_id": { "type": "string", "format": "uuid" },
                    "from_date": { "type": "string", "format": "date" },
                    "to_date": { "type": "string", "format": "date" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "module_lock_list",
            description: "List module-level transaction locks (sales, purchases, banking, accountant).",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": { "organization_id": org_prop() },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "module_lock_set",
            description: "Lock or unlock a module (sales, purchases, banking, accountant) on or before a lock date.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "payload"],
                "properties": { "organization_id": org_prop(), "payload": { "type": "object" } },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "recurring_journal_list",
            description: "List recurring manual journal schedules.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": { "organization_id": org_prop() },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "recurring_journal_create",
            description: "Create a recurring balanced journal entry schedule.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "payload"],
                "properties": { "organization_id": org_prop(), "payload": { "type": "object" } },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "csv_import_execute",
            description: "Bulk import customers, suppliers, inventory_items, accounts, or opening_balances from CSV.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "payload"],
                "properties": { "organization_id": org_prop(), "payload": { "type": "object" } },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "account_bulk_recategorize",
            description: "Post a balanced reclassification journal entry moving an amount from one account to another.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "payload"],
                "properties": { "organization_id": org_prop(), "payload": { "type": "object" } },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "price_list_create",
            description: "Create a custom customer-tier or currency price list with percentage or fixed SKU overrides.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "payload"],
                "properties": { "organization_id": org_prop(), "payload": { "type": "object" } },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "inventory_adjustment_create",
            description: "Adjust inventory stock levels (shrinkage, count, gain) and post balanced GL entries.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "payload"],
                "properties": { "organization_id": org_prop(), "payload": { "type": "object" } },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "expense_claim_create",
            description: "Create an employee or direct expense claim (optionally billable to a customer).",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "payload"],
                "properties": { "organization_id": org_prop(), "payload": { "type": "object" } },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "expense_claim_approve",
            description: "Approve a draft expense claim and post double-entry expense and payable lines.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "claim_id"],
                "properties": { "organization_id": org_prop(), "claim_id": { "type": "string", "format": "uuid" } },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "expense_claim_bill",
            description: "Convert a billable expense claim into a draft AR sales invoice.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "claim_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "claim_id": { "type": "string", "format": "uuid" },
                    "issue_date": { "type": "string", "format": "date" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "project_create",
            description: "Create a billable or fixed-fee project for time tracking and invoicing.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "payload"],
                "properties": { "organization_id": org_prop(), "payload": { "type": "object" } },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "time_entry_log",
            description: "Log staff hours on a project task.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "project_id", "payload"],
                "properties": {
                    "organization_id": org_prop(),
                    "project_id": { "type": "string", "format": "uuid" },
                    "payload": { "type": "object" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "project_bill_time",
            description: "Convert all unbilled billable time entries for a project into a draft AR invoice.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "project_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "project_id": { "type": "string", "format": "uuid" },
                    "issue_date": { "type": "string", "format": "date" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "sales_order_create",
            description: "Create a confirmed-workflow Sales Order for a customer.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "payload"],
                "properties": { "organization_id": org_prop(), "payload": { "type": "object" } },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "sales_order_convert",
            description: "Convert a Sales Order into a draft AR Sales Invoice.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "sales_order_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "sales_order_id": { "type": "string", "format": "uuid" },
                    "issue_date": { "type": "string", "format": "date" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "delivery_challan_create",
            description: "Create a Delivery Challan for dispatch / supply on approval.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "payload"],
                "properties": { "organization_id": org_prop(), "payload": { "type": "object" } },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "retainer_create",
            description: "Create a Retainer Invoice to collect customer advance deposits.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "payload"],
                "properties": { "organization_id": org_prop(), "payload": { "type": "object" } },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "retainer_collect",
            description: "Collect advance deposit on a Retainer Invoice (DR Cash / CR Unearned Deposits).",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "retainer_id", "payload"],
                "properties": {
                    "organization_id": org_prop(),
                    "retainer_id": { "type": "string", "format": "uuid" },
                    "payload": { "type": "object" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "retainer_apply",
            description: "Apply a collected Retainer Deposit against an open AR Invoice.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "retainer_id", "payload"],
                "properties": {
                    "organization_id": org_prop(),
                    "retainer_id": { "type": "string", "format": "uuid" },
                    "payload": { "type": "object" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "workflow_rule_create",
            description: "Create a workflow automation rule (threshold approval flag, overdue invoice reminder, digest).",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "payload"],
                "properties": { "organization_id": org_prop(), "payload": { "type": "object" } },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "workflow_rule_execute",
            description: "Evaluate and execute a workflow automation rule against live accounting data.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "rule_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "rule_id": { "type": "string", "format": "uuid" },
                    "as_of_date": { "type": "string", "format": "date" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "scheduled_report_create",
            description: "Schedule recurring PDF/XLSX/CSV financial report delivery.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "payload"],
                "properties": { "organization_id": org_prop(), "payload": { "type": "object" } },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "portal_token_create",
            description: "Generate a time-limited self-service Customer or Vendor Portal access link.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "payload"],
                "properties": { "organization_id": org_prop(), "payload": { "type": "object" } },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "india_tds_deduct",
            description: "Deduct India Income Tax TDS under Sec 194C/194J/194H/194I and post DR AP / CR TDS Payable.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "payload"],
                "properties": { "organization_id": org_prop(), "payload": { "type": "object" } },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "india_gstr2b_reconcile",
            description: "Reconcile imported GSTR-2B supplier B2B tax records against Accounts Payable bills.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "payload"],
                "properties": { "organization_id": org_prop(), "payload": { "type": "object" } },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "india_einvoice_generate",
            description: "Generate NIC IRP e-Invoice schema/IRN/QR or e-Way Bill Part-A/B payload from an Invoice or Delivery Challan.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "payload"],
                "properties": { "organization_id": org_prop(), "payload": { "type": "object" } },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "reporting_tag_value_add",
            description: "Add a new option value to an existing Reporting Tag / Cost Center dimension.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "tag_id", "payload"],
                "properties": {
                    "organization_id": org_prop(),
                    "tag_id": { "type": "string", "format": "uuid" },
                    "payload": { "type": "object" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "journal_tag_get",
            description: "Retrieve Reporting Tag / Cost Center assignments attached to a journal entry's lines.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "journal_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "journal_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "csv_import_preview",
            description: "Validate and preview a CSV bulk import (customers, suppliers, inventory_items, accounts, opening_balances) before writing.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "payload"],
                "properties": { "organization_id": org_prop(), "payload": { "type": "object" } },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "price_list_list",
            description: "List custom price lists and their SKU rate overrides.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": { "organization_id": org_prop() },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "price_list_item_resolve",
            description: "Resolve the effective unit selling price for an inventory item under a given Price List.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "price_list_id", "item_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "price_list_id": { "type": "string", "format": "uuid" },
                    "item_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "inventory_adjustment_list",
            description: "List inventory quantity/cost adjustment batches and linked GL journals.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": { "organization_id": org_prop() },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "expense_claim_list",
            description: "List employee and direct expense claims with reimbursement and billable statuses.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": { "organization_id": org_prop() },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "expense_claim_reimburse",
            description: "Disburse cash reimbursement for an approved expense claim and post DR Expense Payable / CR Cash.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "claim_id", "payload"],
                "properties": {
                    "organization_id": org_prop(),
                    "claim_id": { "type": "string", "format": "uuid" },
                    "payload": { "type": "object" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "project_list",
            description: "List projects configured for time tracking, budgets, and profitability.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": { "organization_id": org_prop() },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "time_entry_list",
            description: "List staff timesheet entries logged under a project.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "project_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "project_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "project_profitability_get",
            description: "Get project hours utilization, billed/unbilled revenue, and budget variance summary.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "project_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "project_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "sales_order_list",
            description: "List Sales Orders and their confirmation/invoicing status.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": { "organization_id": org_prop() },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "sales_order_confirm",
            description: "Confirm a draft Sales Order for fulfillment.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "sales_order_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "sales_order_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "delivery_challan_list",
            description: "List Delivery Challans and dispatch/conversion status.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": { "organization_id": org_prop() },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "delivery_challan_dispatch",
            description: "Dispatch a draft Delivery Challan, deduct perpetual inventory, and post Inventory/COGS movements.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "challan_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "challan_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "delivery_challan_convert",
            description: "Convert a Delivery Challan into a draft AR Sales Invoice.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "challan_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "challan_id": { "type": "string", "format": "uuid" },
                    "issue_date": { "type": "string", "format": "date" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "retainer_list",
            description: "List customer Retainer Invoices and advance deposit balances.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": { "organization_id": org_prop() },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "workflow_rule_list",
            description: "List configured automated workflow rules and execution counts.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": { "organization_id": org_prop() },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "scheduled_report_list",
            description: "List scheduled recurring financial report deliveries.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": { "organization_id": org_prop() },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "scheduled_report_run_due",
            description: "Execute all due scheduled financial reports up to a date and advance their next run date.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "as_of_date": { "type": "string", "format": "date" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "portal_token_list",
            description: "List active and revoked self-service Customer & Vendor Portal links.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": { "organization_id": org_prop() },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "portal_token_revoke",
            description: "Revoke a self-service Customer or Vendor Portal access link by token ID.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "token_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "token_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "india_tds_section_list",
            description: "List India Income Tax TDS sections (194C, 194J, 194H, 194I, etc.) and default withholding rates.",
            input_schema: json!({
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "india_tds_list",
            description: "List India TDS deduction registers and challan deposit statuses for an organization.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": { "organization_id": org_prop() },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "india_tds_challan_deposit",
            description: "Record ITNS-281 challan deposit for a deducted TDS entry and post DR TDS Payable / CR Cash.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "tds_id", "payload"],
                "properties": {
                    "organization_id": org_prop(),
                    "tds_id": { "type": "string", "format": "uuid" },
                    "payload": { "type": "object" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "india_gstr2b_list",
            description: "List GSTR-2B ITC reconciliation runs and match summaries.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": { "organization_id": org_prop() },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "india_einvoice_list",
            description: "List generated NIC IRP e-Invoice and e-Way Bill compliance records.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": { "organization_id": org_prop() },
                "additionalProperties": false
            }),
        },
    ]
}

#[derive(Deserialize)]
struct OrgArg {
    organization_id: Uuid,
}
#[derive(Deserialize)]
struct OrgPayloadArg<T> {
    organization_id: Uuid,
    payload: T,
}
#[derive(Deserialize)]
struct JournalTagArg {
    organization_id: Uuid,
    journal_id: Uuid,
    payload: AssignJournalTagsRequest,
}
#[derive(Deserialize)]
struct TagPnlArg {
    organization_id: Uuid,
    tag_id: Option<Uuid>,
    from_date: Option<NaiveDate>,
    to_date: Option<NaiveDate>,
}
#[derive(Deserialize)]
struct ClaimDateArg {
    organization_id: Uuid,
    claim_id: Uuid,
    issue_date: Option<NaiveDate>,
}
#[derive(Deserialize)]
struct ProjLogArg {
    organization_id: Uuid,
    project_id: Uuid,
    payload: LogTimeEntryRequest,
}
#[derive(Deserialize)]
struct ProjBillArg {
    organization_id: Uuid,
    project_id: Uuid,
    issue_date: Option<NaiveDate>,
}
#[derive(Deserialize)]
struct SoConvertArg {
    organization_id: Uuid,
    sales_order_id: Uuid,
    issue_date: Option<NaiveDate>,
}
#[derive(Deserialize)]
struct RetCollectArg {
    organization_id: Uuid,
    retainer_id: Uuid,
    payload: CollectRetainerRequest,
}
#[derive(Deserialize)]
struct RetApplyArg {
    organization_id: Uuid,
    retainer_id: Uuid,
    payload: ApplyRetainerRequest,
}
#[derive(Deserialize)]
struct WorkflowExecArg {
    organization_id: Uuid,
    rule_id: Uuid,
    as_of_date: Option<NaiveDate>,
}
#[derive(Deserialize)]
struct TagValueAddArg {
    organization_id: Uuid,
    tag_id: Uuid,
    payload: CreateTagValueInput,
}
#[derive(Deserialize)]
struct JournalIdOnlyArg {
    organization_id: Uuid,
    journal_id: Uuid,
}
#[derive(Deserialize)]
struct PriceResolveArg {
    organization_id: Uuid,
    price_list_id: Uuid,
    item_id: Uuid,
}
#[derive(Deserialize)]
struct ClaimReimburseArg {
    organization_id: Uuid,
    claim_id: Uuid,
    payload: ReimburseExpenseRequest,
}
#[derive(Deserialize)]
struct ProjIdOnlyArg {
    organization_id: Uuid,
    project_id: Uuid,
}
#[derive(Deserialize)]
struct SoIdOnlyArg {
    organization_id: Uuid,
    sales_order_id: Uuid,
}
#[derive(Deserialize)]
struct ChallanIdDateArg {
    organization_id: Uuid,
    challan_id: Uuid,
    issue_date: Option<NaiveDate>,
}
#[derive(Deserialize)]
struct OrgAsOfArg {
    organization_id: Uuid,
    as_of_date: Option<NaiveDate>,
}
#[derive(Deserialize)]
struct PortalTokenRevokeArg {
    organization_id: Uuid,
    token_id: Uuid,
}
#[derive(Deserialize)]
struct TdsDepositArg {
    organization_id: Uuid,
    tds_id: Uuid,
    payload: DepositTdsRequest,
}

pub async fn call_zoho_suite_tool(
    pool: &PgPool,
    ctx: &AuthContext,
    name: &str,
    arguments: Value,
) -> Option<Result<Value, AppError>> {
    match name {
        "reporting_tag_list" => Some(
            async {
                let a: OrgArg = parse(arguments)?;
                let r = ControlsService::list_tags(pool, ctx, a.organization_id).await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "reporting_tag_create" => Some(
            async {
                let a: OrgPayloadArg<CreateReportingTagRequest> = parse(arguments)?;
                let r =
                    ControlsService::create_tag(pool, ctx, a.organization_id, a.payload).await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "journal_tag_assign" => Some(
            async {
                let a: JournalTagArg = parse(arguments)?;
                let r = ControlsService::assign_journal_line_tags(
                    pool,
                    ctx,
                    a.organization_id,
                    a.journal_id,
                    a.payload,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "report_tag_pnl" => Some(
            async {
                let a: TagPnlArg = parse(arguments)?;
                let r = ReportingService::tag_pnl_summary(
                    pool,
                    ctx,
                    a.organization_id,
                    TagPnlSummaryQuery {
                        from_date: a.from_date,
                        to_date: a.to_date,
                        tag_id: a.tag_id,
                    },
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "module_lock_list" => Some(
            async {
                let a: OrgArg = parse(arguments)?;
                let r = ControlsService::list_module_locks(pool, ctx, a.organization_id).await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "module_lock_set" => Some(
            async {
                let a: OrgPayloadArg<SetModuleLockRequest> = parse(arguments)?;
                let r = ControlsService::set_module_lock(pool, ctx, a.organization_id, a.payload)
                    .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "recurring_journal_list" => Some(
            async {
                let a: OrgArg = parse(arguments)?;
                let r =
                    RecurringService::list_recurring_journals(pool, ctx, a.organization_id).await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "recurring_journal_create" => Some(
            async {
                let a: OrgPayloadArg<CreateRecurringJournalRequest> = parse(arguments)?;
                let r = RecurringService::create_recurring_journal(
                    pool,
                    ctx,
                    a.organization_id,
                    a.payload,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "csv_import_execute" => Some(
            async {
                let a: OrgPayloadArg<CsvImportRequest> = parse(arguments)?;
                let r =
                    ControlsService::execute_csv_import(pool, ctx, a.organization_id, a.payload)
                        .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "account_bulk_recategorize" => Some(
            async {
                let a: OrgPayloadArg<BulkRecategorizeRequest> = parse(arguments)?;
                let r = ControlsService::bulk_recategorize_account(
                    pool,
                    ctx,
                    a.organization_id,
                    a.payload,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "price_list_create" => Some(
            async {
                let a: OrgPayloadArg<CreatePriceListRequest> = parse(arguments)?;
                let r =
                    OperationsService::create_price_list(pool, ctx, a.organization_id, a.payload)
                        .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "inventory_adjustment_create" => Some(
            async {
                let a: OrgPayloadArg<CreateInventoryAdjustmentRequest> = parse(arguments)?;
                let r =
                    OperationsService::create_adjustment(pool, ctx, a.organization_id, a.payload)
                        .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "expense_claim_create" => Some(
            async {
                let a: OrgPayloadArg<CreateExpenseClaimRequest> = parse(arguments)?;
                let r = OperationsService::create_expense_claim(
                    pool,
                    ctx,
                    a.organization_id,
                    a.payload,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "expense_claim_approve" => Some(
            async {
                let a: ClaimDateArg = parse(arguments)?;
                let r = OperationsService::approve_expense_claim(
                    pool,
                    ctx,
                    a.organization_id,
                    a.claim_id,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "expense_claim_bill" => Some(
            async {
                let a: ClaimDateArg = parse(arguments)?;
                let r = OperationsService::convert_billable_expense_to_invoice(
                    pool,
                    ctx,
                    a.organization_id,
                    a.claim_id,
                    a.issue_date,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "project_create" => Some(
            async {
                let a: OrgPayloadArg<CreateProjectRequest> = parse(arguments)?;
                let r =
                    ProjectsOrdersService::create_project(pool, ctx, a.organization_id, a.payload)
                        .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "time_entry_log" => Some(
            async {
                let a: ProjLogArg = parse(arguments)?;
                let r = ProjectsOrdersService::log_time_entry(
                    pool,
                    ctx,
                    a.organization_id,
                    a.project_id,
                    a.payload,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "project_bill_time" => Some(
            async {
                let a: ProjBillArg = parse(arguments)?;
                let r = ProjectsOrdersService::bill_project_time_entries(
                    pool,
                    ctx,
                    a.organization_id,
                    a.project_id,
                    BillTimeEntriesRequest {
                        issue_date: a.issue_date,
                        revenue_account_id: None,
                    },
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "sales_order_create" => Some(
            async {
                let a: OrgPayloadArg<CreateSalesOrderRequest> = parse(arguments)?;
                let r = ProjectsOrdersService::create_sales_order(
                    pool,
                    ctx,
                    a.organization_id,
                    a.payload,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "sales_order_convert" => Some(
            async {
                let a: SoConvertArg = parse(arguments)?;
                let r = ProjectsOrdersService::convert_sales_order_to_invoice(
                    pool,
                    ctx,
                    a.organization_id,
                    a.sales_order_id,
                    a.issue_date,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "delivery_challan_create" => Some(
            async {
                let a: OrgPayloadArg<CreateDeliveryChallanRequest> = parse(arguments)?;
                let r =
                    ProjectsOrdersService::create_challan(pool, ctx, a.organization_id, a.payload)
                        .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "retainer_create" => Some(
            async {
                let a: OrgPayloadArg<CreateRetainerRequest> = parse(arguments)?;
                let r =
                    ProjectsOrdersService::create_retainer(pool, ctx, a.organization_id, a.payload)
                        .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "retainer_collect" => Some(
            async {
                let a: RetCollectArg = parse(arguments)?;
                let r = ProjectsOrdersService::collect_retainer(
                    pool,
                    ctx,
                    a.organization_id,
                    a.retainer_id,
                    a.payload,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "retainer_apply" => Some(
            async {
                let a: RetApplyArg = parse(arguments)?;
                let r = ProjectsOrdersService::apply_retainer_to_invoice(
                    pool,
                    ctx,
                    a.organization_id,
                    a.retainer_id,
                    a.payload,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "workflow_rule_create" => Some(
            async {
                let a: OrgPayloadArg<CreateWorkflowRuleRequest> = parse(arguments)?;
                let r = AutomationComplianceService::create_workflow_rule(
                    pool,
                    ctx,
                    a.organization_id,
                    a.payload,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "workflow_rule_execute" => Some(
            async {
                let a: WorkflowExecArg = parse(arguments)?;
                let r = AutomationComplianceService::execute_workflow_rule(
                    pool,
                    ctx,
                    a.organization_id,
                    a.rule_id,
                    a.as_of_date,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "scheduled_report_create" => Some(
            async {
                let a: OrgPayloadArg<CreateScheduledReportRequest> = parse(arguments)?;
                let r = AutomationComplianceService::create_scheduled_report(
                    pool,
                    ctx,
                    a.organization_id,
                    a.payload,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "portal_token_create" => Some(
            async {
                let a: OrgPayloadArg<CreatePortalTokenRequest> = parse(arguments)?;
                let r = AutomationComplianceService::create_portal_token(
                    pool,
                    ctx,
                    a.organization_id,
                    a.payload,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "india_tds_deduct" => Some(
            async {
                let a: OrgPayloadArg<DeductTdsRequest> = parse(arguments)?;
                let r = AutomationComplianceService::deduct_tds(
                    pool,
                    ctx,
                    a.organization_id,
                    a.payload,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "india_gstr2b_reconcile" => Some(
            async {
                let a: OrgPayloadArg<ReconcileGstr2bRequest> = parse(arguments)?;
                let r = AutomationComplianceService::reconcile_gstr2b(
                    pool,
                    ctx,
                    a.organization_id,
                    a.payload,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "india_einvoice_generate" => Some(
            async {
                let a: OrgPayloadArg<GenerateIndiaComplianceDocRequest> = parse(arguments)?;
                let r = AutomationComplianceService::generate_india_compliance_doc(
                    pool,
                    ctx,
                    a.organization_id,
                    a.payload,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "reporting_tag_value_add" => Some(
            async {
                let a: TagValueAddArg = parse(arguments)?;
                let r = ControlsService::add_tag_value(
                    pool,
                    ctx,
                    a.organization_id,
                    a.tag_id,
                    a.payload,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "journal_tag_get" => Some(
            async {
                let a: JournalIdOnlyArg = parse(arguments)?;
                let r =
                    ControlsService::get_journal_tags(pool, ctx, a.organization_id, a.journal_id)
                        .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "csv_import_preview" => Some(
            async {
                let a: OrgPayloadArg<CsvImportRequest> = parse(arguments)?;
                let r =
                    ControlsService::preview_csv_import(pool, ctx, a.organization_id, a.payload)
                        .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "price_list_list" => Some(
            async {
                let a: OrgArg = parse(arguments)?;
                let r = OperationsService::list_price_lists(pool, ctx, a.organization_id).await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "price_list_item_resolve" => Some(
            async {
                let a: PriceResolveArg = parse(arguments)?;
                let r = OperationsService::resolve_item_price(
                    pool,
                    ctx,
                    a.organization_id,
                    a.price_list_id,
                    a.item_id,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "inventory_adjustment_list" => Some(
            async {
                let a: OrgArg = parse(arguments)?;
                let r = OperationsService::list_adjustments(pool, ctx, a.organization_id).await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "expense_claim_list" => Some(
            async {
                let a: OrgArg = parse(arguments)?;
                let r =
                    OperationsService::list_expense_claims(pool, ctx, a.organization_id).await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "expense_claim_reimburse" => Some(
            async {
                let a: ClaimReimburseArg = parse(arguments)?;
                let r = OperationsService::reimburse_expense_claim(
                    pool,
                    ctx,
                    a.organization_id,
                    a.claim_id,
                    a.payload,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "project_list" => Some(
            async {
                let a: OrgArg = parse(arguments)?;
                let r = ProjectsOrdersService::list_projects(pool, ctx, a.organization_id).await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "time_entry_list" => Some(
            async {
                let a: ProjIdOnlyArg = parse(arguments)?;
                let r = ProjectsOrdersService::list_time_entries(
                    pool,
                    ctx,
                    a.organization_id,
                    a.project_id,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "project_profitability_get" => Some(
            async {
                let a: ProjIdOnlyArg = parse(arguments)?;
                let r = ProjectsOrdersService::get_project_profitability(
                    pool,
                    ctx,
                    a.organization_id,
                    a.project_id,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "sales_order_list" => Some(
            async {
                let a: OrgArg = parse(arguments)?;
                let r =
                    ProjectsOrdersService::list_sales_orders(pool, ctx, a.organization_id).await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "sales_order_confirm" => Some(
            async {
                let a: SoIdOnlyArg = parse(arguments)?;
                let r = ProjectsOrdersService::confirm_sales_order(
                    pool,
                    ctx,
                    a.organization_id,
                    a.sales_order_id,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "delivery_challan_list" => Some(
            async {
                let a: OrgArg = parse(arguments)?;
                let r = ProjectsOrdersService::list_challans(pool, ctx, a.organization_id).await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "delivery_challan_dispatch" => Some(
            async {
                let a: ChallanIdDateArg = parse(arguments)?;
                let r = ProjectsOrdersService::dispatch_challan(
                    pool,
                    ctx,
                    a.organization_id,
                    a.challan_id,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "delivery_challan_convert" => Some(
            async {
                let a: ChallanIdDateArg = parse(arguments)?;
                let r = ProjectsOrdersService::convert_challan_to_invoice(
                    pool,
                    ctx,
                    a.organization_id,
                    a.challan_id,
                    a.issue_date,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "retainer_list" => Some(
            async {
                let a: OrgArg = parse(arguments)?;
                let r = ProjectsOrdersService::list_retainers(pool, ctx, a.organization_id).await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "workflow_rule_list" => Some(
            async {
                let a: OrgArg = parse(arguments)?;
                let r =
                    AutomationComplianceService::list_workflow_rules(pool, ctx, a.organization_id)
                        .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "scheduled_report_list" => Some(
            async {
                let a: OrgArg = parse(arguments)?;
                let r = AutomationComplianceService::list_scheduled_reports(
                    pool,
                    ctx,
                    a.organization_id,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "scheduled_report_run_due" => Some(
            async {
                let a: OrgAsOfArg = parse(arguments)?;
                let r = AutomationComplianceService::run_due_scheduled_reports(
                    pool,
                    ctx,
                    a.organization_id,
                    a.as_of_date,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "portal_token_list" => Some(
            async {
                let a: OrgArg = parse(arguments)?;
                let r =
                    AutomationComplianceService::list_portal_tokens(pool, ctx, a.organization_id)
                        .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "portal_token_revoke" => Some(
            async {
                let a: PortalTokenRevokeArg = parse(arguments)?;
                AutomationComplianceService::revoke_portal_token(
                    pool,
                    ctx,
                    a.organization_id,
                    a.token_id,
                )
                .await?;
                Ok(json!({ "revoked": true, "token_id": a.token_id }))
            }
            .await,
        ),
        "india_tds_section_list" => Some(Ok(serde_json::to_value(
            AutomationComplianceService::list_tds_sections(),
        )
        .unwrap_or(Value::Null))),
        "india_tds_list" => Some(
            async {
                let a: OrgArg = parse(arguments)?;
                let r =
                    AutomationComplianceService::list_tds_deductions(pool, ctx, a.organization_id)
                        .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "india_tds_challan_deposit" => Some(
            async {
                let a: TdsDepositArg = parse(arguments)?;
                let r = AutomationComplianceService::deposit_tds_challan(
                    pool,
                    ctx,
                    a.organization_id,
                    a.tds_id,
                    a.payload,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "india_gstr2b_list" => Some(
            async {
                let a: OrgArg = parse(arguments)?;
                let r =
                    AutomationComplianceService::list_gstr2b(pool, ctx, a.organization_id).await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "india_einvoice_list" => Some(
            async {
                let a: OrgArg = parse(arguments)?;
                let r = AutomationComplianceService::list_einvoice_records(
                    pool,
                    ctx,
                    a.organization_id,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        _ => None,
    }
}
