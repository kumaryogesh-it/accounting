use chrono::NaiveDate;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

use crate::common::{context::AuthContext, error::AppError, export::encode_base64};
use crate::mcp::protocol::McpToolDefinition;
use crate::modules::reporting::{
    model::{
        BalanceSheetQuery, CashFlowForecastQuery, CashFlowQuery, ExportReportQuery,
        LedgerActivityQuery, ProfitAndLossQuery,
    },
    service::ReportingService,
};

fn org_prop() -> Value {
    json!({ "type": "string", "format": "uuid" })
}

pub fn reporting_tool_definitions() -> Vec<McpToolDefinition> {
    vec![
        McpToolDefinition {
            name: "report_profit_and_loss",
            description: "Generate Profit & Loss (Income Statement) with Revenue, COGS, Gross Profit, Operating Expenses, and Net Profit/Loss.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "from_date": { "type": "string", "format": "date" },
                    "to_date": { "type": "string", "format": "date" },
                    "compare_from_date": { "type": "string", "format": "date" },
                    "compare_to_date": { "type": "string", "format": "date" },
                    "reporting_currency": { "type": "string" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "report_balance_sheet",
            description: "Generate Balance Sheet verifying Assets = Liabilities + Equity as of a given date.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "as_of_date": { "type": "string", "format": "date" },
                    "comparative_as_of_date": { "type": "string", "format": "date" },
                    "reporting_currency": { "type": "string" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "report_cash_flow",
            description: "Generate Cash Flow Statement (Indirect or Direct method) reconciling Opening Cash to Closing Cash.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "from_date": { "type": "string", "format": "date" },
                    "to_date": { "type": "string", "format": "date" },
                    "method": { "type": "string", "enum": ["indirect", "direct"], "default": "indirect" },
                    "reporting_currency": { "type": "string" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "report_general_ledger",
            description: "Generate Per-Ledger Activity summary showing transaction counts, journal lines, debits, credits, opening/closing balances, and last transaction date per account.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "from_date": { "type": "string", "format": "date" },
                    "to_date": { "type": "string", "format": "date" },
                    "account_type": { "type": "string" },
                    "search": { "type": "string" },
                    "include_zero_activity": { "type": "boolean" },
                    "reporting_currency": { "type": "string" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "report_export",
            description: "Export a financial report (profit_and_loss, balance_sheet, cash_flow, trial_balance, ledger_summary, ar_aging, ap_aging) as CSV, XLSX, PDF, or JSON.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "report", "format"],
                "properties": {
                    "organization_id": org_prop(),
                    "report": {
                        "type": "string",
                        "enum": ["profit_and_loss", "balance_sheet", "cash_flow", "trial_balance", "ledger_summary", "ar_aging", "ap_aging"]
                    },
                    "format": { "type": "string", "enum": ["csv", "xlsx", "pdf", "json"] },
                    "from_date": { "type": "string", "format": "date" },
                    "to_date": { "type": "string", "format": "date" },
                    "as_of_date": { "type": "string", "format": "date" },
                    "method": { "type": "string", "enum": ["indirect", "direct"] },
                    "reporting_currency": { "type": "string" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "report_cash_flow_forecast",
            description: "Generate 30, 90, and 180-day Cash Flow Runway Forecast combining liquid cash, open AR, open AP, and active recurring schedules.",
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
    ]
}

#[derive(Deserialize)]
struct ForecastArgs {
    organization_id: Uuid,
    as_of_date: Option<NaiveDate>,
}

fn parse<T: for<'de> Deserialize<'de>>(args: Value) -> Result<T, AppError> {
    serde_json::from_value(args)
        .map_err(|e| AppError::Validation(format!("Invalid arguments: {}", e)))
}

#[derive(Deserialize)]
struct PnlArgs {
    organization_id: Uuid,
    from_date: Option<NaiveDate>,
    to_date: Option<NaiveDate>,
    compare_from_date: Option<NaiveDate>,
    compare_to_date: Option<NaiveDate>,
    reporting_currency: Option<String>,
    tag_value_id: Option<Uuid>,
}
#[derive(Deserialize)]
struct BsArgs {
    organization_id: Uuid,
    as_of_date: Option<NaiveDate>,
    comparative_as_of_date: Option<NaiveDate>,
    reporting_currency: Option<String>,
}
#[derive(Deserialize)]
struct CfArgs {
    organization_id: Uuid,
    from_date: Option<NaiveDate>,
    to_date: Option<NaiveDate>,
    method: Option<String>,
    reporting_currency: Option<String>,
}
#[derive(Deserialize)]
struct LedgerSummaryArgs {
    organization_id: Uuid,
    from_date: Option<NaiveDate>,
    to_date: Option<NaiveDate>,
    account_type: Option<String>,
    search: Option<String>,
    include_zero_activity: Option<bool>,
    reporting_currency: Option<String>,
}
#[derive(Deserialize)]
struct ExportArgs {
    organization_id: Uuid,
    report: String,
    format: String,
    from_date: Option<NaiveDate>,
    to_date: Option<NaiveDate>,
    as_of_date: Option<NaiveDate>,
    method: Option<String>,
    reporting_currency: Option<String>,
}

pub async fn call_reporting_tool(
    pool: &PgPool,
    ctx: &AuthContext,
    name: &str,
    arguments: Value,
) -> Option<Result<Value, AppError>> {
    match name {
        "report_profit_and_loss" => Some(
            async {
                let a: PnlArgs = parse(arguments)?;
                let r = ReportingService::profit_and_loss(
                    pool,
                    ctx,
                    a.organization_id,
                    ProfitAndLossQuery {
                        from_date: a.from_date,
                        to_date: a.to_date,
                        compare_from_date: a.compare_from_date,
                        compare_to_date: a.compare_to_date,
                        reporting_currency: a.reporting_currency,
                        tag_value_id: a.tag_value_id,
                    },
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "report_balance_sheet" => Some(
            async {
                let a: BsArgs = parse(arguments)?;
                let r = ReportingService::balance_sheet(
                    pool,
                    ctx,
                    a.organization_id,
                    BalanceSheetQuery {
                        as_of_date: a.as_of_date,
                        comparative_as_of_date: a.comparative_as_of_date,
                        reporting_currency: a.reporting_currency,
                    },
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "report_cash_flow" => Some(
            async {
                let a: CfArgs = parse(arguments)?;
                let r = ReportingService::cash_flow(
                    pool,
                    ctx,
                    a.organization_id,
                    CashFlowQuery {
                        from_date: a.from_date,
                        to_date: a.to_date,
                        method: a.method,
                        reporting_currency: a.reporting_currency,
                    },
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "report_general_ledger" => Some(
            async {
                let a: LedgerSummaryArgs = parse(arguments)?;
                let r = ReportingService::ledger_activity(
                    pool,
                    ctx,
                    a.organization_id,
                    LedgerActivityQuery {
                        from_date: a.from_date,
                        to_date: a.to_date,
                        account_type: a.account_type,
                        search: a.search,
                        include_zero_activity: a.include_zero_activity,
                        reporting_currency: a.reporting_currency,
                    },
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "report_export" => Some(
            async {
                let a: ExportArgs = parse(arguments)?;
                let file = ReportingService::export_report(
                    pool,
                    ctx,
                    a.organization_id,
                    ExportReportQuery {
                        report: a.report,
                        format: a.format,
                        from_date: a.from_date,
                        to_date: a.to_date,
                        as_of_date: a.as_of_date,
                        method: a.method,
                        reporting_currency: a.reporting_currency,
                    },
                )
                .await?;
                let is_text =
                    file.content_type.starts_with("text/") || file.content_type.contains("json");
                let payload = if is_text {
                    json!({
                        "filename": file.filename,
                        "content_type": file.content_type,
                        "encoding": "utf-8",
                        "content": String::from_utf8_lossy(&file.bytes)
                    })
                } else {
                    json!({
                        "filename": file.filename,
                        "content_type": file.content_type,
                        "encoding": "base64",
                        "content": encode_base64(&file.bytes)
                    })
                };
                Ok(payload)
            }
            .await,
        ),
        "report_cash_flow_forecast" => Some(
            async {
                let a: ForecastArgs = parse(arguments)?;
                let r = ReportingService::cash_flow_forecast(
                    pool,
                    ctx,
                    a.organization_id,
                    CashFlowForecastQuery {
                        as_of_date: a.as_of_date,
                    },
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        _ => None,
    }
}
