use chrono::NaiveDate;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

use crate::common::{context::AuthContext, error::AppError, pagination::PaginationParams};
use crate::mcp::protocol::McpToolDefinition;
use crate::modules::banking::{
    model::{
        BankTransactionFilter, CreateBankAccountRequest, CreateBankRuleRequest,
        ImportBankTransactionsRequest, MatchReconciliationRequest, ReconciliationFilter,
        RecordBankAdjustmentRequest, StartReconciliationRequest,
    },
    service::BankingService,
};

fn org_prop() -> Value {
    json!({ "type": "string", "format": "uuid" })
}

pub fn banking_tool_definitions() -> Vec<McpToolDefinition> {
    vec![
        McpToolDefinition {
            name: "bank_account_list",
            description: "List bank accounts and their linked GL asset accounts for an organization.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": { "organization_id": org_prop() },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "bank_account_create",
            description: "Create a new bank account linked to a GL asset/cash account and currency.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "account_name", "account_code", "bank_name"],
                "properties": {
                    "organization_id": org_prop(),
                    "account_name": { "type": "string" },
                    "account_code": { "type": "string" },
                    "bank_name": { "type": "string" },
                    "account_number_last4": { "type": "string" },
                    "currency_code": { "type": "string" },
                    "gl_account_id": { "type": "string", "format": "uuid" },
                    "opening_balance": { "type": "string" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "bank_transaction_list",
            description: "List imported bank statement transactions for a bank account.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "bank_account_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "bank_account_id": { "type": "string", "format": "uuid" },
                    "status": { "type": "string", "enum": ["unmatched", "matched", "reconciled"] },
                    "start_date": { "type": "string", "format": "date" },
                    "end_date": { "type": "string", "format": "date" },
                    "page": { "type": "integer", "minimum": 1, "default": 1 },
                    "per_page": { "type": "integer", "minimum": 1, "maximum": 100, "default": 25 }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "bank_transaction_import",
            description: "Import bank statement transactions from JSON rows or CSV content with automatic duplicate detection.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "bank_account_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "bank_account_id": { "type": "string", "format": "uuid" },
                    "transactions": { "type": "array" },
                    "csv_content": { "type": "string" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "bank_reconciliation_list",
            description: "List bank reconciliation sessions and history for an organization.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "bank_account_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "bank_reconciliation_get",
            description: "Retrieve a bank reconciliation session with matched items, unmatched bank lines, and unreconciled GL lines.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "reconciliation_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "reconciliation_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "bank_reconciliation_start",
            description: "Start a new bank reconciliation session for a statement period and ending balance.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "bank_account_id", "statement_start_date", "statement_end_date", "statement_ending_balance"],
                "properties": {
                    "organization_id": org_prop(),
                    "bank_account_id": { "type": "string", "format": "uuid" },
                    "statement_start_date": { "type": "string", "format": "date" },
                    "statement_end_date": { "type": "string", "format": "date" },
                    "statement_ending_balance": { "type": "string" },
                    "opening_balance": { "type": "string" },
                    "notes": { "type": "string" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "bank_reconciliation_auto_match",
            description: "Automatically match unreconciled bank transactions to posted GL journal lines by amount and date proximity.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "reconciliation_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "reconciliation_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "bank_reconciliation_match",
            description: "Manually or partially match a bank statement transaction to a posted GL journal line.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "reconciliation_id", "bank_transaction_id", "journal_line_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "reconciliation_id": { "type": "string", "format": "uuid" },
                    "bank_transaction_id": { "type": "string", "format": "uuid" },
                    "journal_line_id": { "type": "string", "format": "uuid" },
                    "amount": { "type": "string" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "bank_reconciliation_unmatch",
            description: "Remove a match line from an in-progress bank reconciliation.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "reconciliation_id", "match_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "reconciliation_id": { "type": "string", "format": "uuid" },
                    "match_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "bank_reconciliation_adjust",
            description: "Post a double-entry bank adjustment journal (e.g. bank fee or interest) and optionally match it to a bank transaction.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "reconciliation_id", "adjustment_date", "amount", "offset_account_id", "description"],
                "properties": {
                    "organization_id": org_prop(),
                    "reconciliation_id": { "type": "string", "format": "uuid" },
                    "bank_transaction_id": { "type": "string", "format": "uuid" },
                    "adjustment_date": { "type": "string", "format": "date" },
                    "amount": { "type": "string" },
                    "offset_account_id": { "type": "string", "format": "uuid" },
                    "description": { "type": "string" },
                    "reference": { "type": "string" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "bank_reconciliation_complete",
            description: "Finalize a bank reconciliation session once cleared balance equals statement ending balance (difference = 0).",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "reconciliation_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "reconciliation_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "bank_rule_list",
            description: "List automated bank categorization rules for an organization.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": org_prop()
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "bank_rule_create",
            description: "Create an automated bank categorization rule targeting a GL account.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "name", "match_value", "target_account_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "name": { "type": "string" },
                    "priority": { "type": "integer" },
                    "direction": { "type": "string", "enum": ["any", "inflow", "outflow"] },
                    "match_field": { "type": "string", "enum": ["description", "reference", "any"] },
                    "match_operator": { "type": "string", "enum": ["contains", "equals", "starts_with"] },
                    "match_value": { "type": "string" },
                    "min_amount": { "type": "string" },
                    "max_amount": { "type": "string" },
                    "target_account_id": { "type": "string", "format": "uuid" },
                    "tax_code_id": { "type": "string", "format": "uuid" },
                    "auto_create_journal": { "type": "boolean" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "bank_rule_apply",
            description: "Apply active bank categorization rules to unmatched statement transactions in a bank account.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "bank_account_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "bank_account_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "bank_rule_delete",
            description: "Delete an automated bank categorization rule by ID.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "rule_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "rule_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
    ]
}

#[derive(Deserialize)]
struct CreateRuleArgs {
    organization_id: Uuid,
    #[serde(flatten)]
    payload: CreateBankRuleRequest,
}
#[derive(Deserialize)]
struct ApplyRuleArgs {
    organization_id: Uuid,
    bank_account_id: Uuid,
}
#[derive(Deserialize)]
struct DeleteRuleArgs {
    organization_id: Uuid,
    rule_id: Uuid,
}

fn default_page() -> i64 {
    1
}
fn default_per_page() -> i64 {
    25
}
fn parse<T: for<'de> Deserialize<'de>>(args: Value) -> Result<T, AppError> {
    serde_json::from_value(args)
        .map_err(|e| AppError::Validation(format!("Invalid arguments: {}", e)))
}

#[derive(Deserialize)]
struct OrgArg {
    organization_id: Uuid,
}
#[derive(Deserialize)]
struct CreateBankAccountArgs {
    organization_id: Uuid,
    #[serde(flatten)]
    payload: CreateBankAccountRequest,
}
#[derive(Deserialize)]
struct BankTxListArgs {
    organization_id: Uuid,
    bank_account_id: Uuid,
    status: Option<String>,
    start_date: Option<NaiveDate>,
    end_date: Option<NaiveDate>,
    #[serde(default = "default_page")]
    page: i64,
    #[serde(default = "default_per_page")]
    per_page: i64,
}
#[derive(Deserialize)]
struct BankTxImportArgs {
    organization_id: Uuid,
    bank_account_id: Uuid,
    #[serde(flatten)]
    payload: ImportBankTransactionsRequest,
}
#[derive(Deserialize)]
struct ReconListArgs {
    organization_id: Uuid,
    bank_account_id: Option<Uuid>,
}
#[derive(Deserialize)]
struct ReconIdArg {
    organization_id: Uuid,
    reconciliation_id: Uuid,
}
#[derive(Deserialize)]
struct ReconStartArgs {
    organization_id: Uuid,
    #[serde(flatten)]
    payload: StartReconciliationRequest,
}
#[derive(Deserialize)]
struct ReconMatchArgs {
    organization_id: Uuid,
    reconciliation_id: Uuid,
    #[serde(flatten)]
    payload: MatchReconciliationRequest,
}
#[derive(Deserialize)]
struct ReconUnmatchArgs {
    organization_id: Uuid,
    reconciliation_id: Uuid,
    match_id: Uuid,
}
#[derive(Deserialize)]
struct ReconAdjustArgs {
    organization_id: Uuid,
    reconciliation_id: Uuid,
    #[serde(flatten)]
    payload: RecordBankAdjustmentRequest,
}

pub async fn call_banking_tool(
    pool: &PgPool,
    ctx: &AuthContext,
    name: &str,
    arguments: Value,
) -> Option<Result<Value, AppError>> {
    match name {
        "bank_account_list" => Some(
            async {
                let a: OrgArg = parse(arguments)?;
                let r = BankingService::list_bank_accounts(pool, ctx, a.organization_id).await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "bank_account_create" => Some(
            async {
                let a: CreateBankAccountArgs = parse(arguments)?;
                let r =
                    BankingService::create_bank_account(pool, ctx, a.organization_id, a.payload)
                        .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "bank_transaction_list" => Some(
            async {
                let a: BankTxListArgs = parse(arguments)?;
                let r = BankingService::list_transactions(
                    pool,
                    ctx,
                    a.organization_id,
                    a.bank_account_id,
                    BankTransactionFilter {
                        status: a.status,
                        start_date: a.start_date,
                        end_date: a.end_date,
                    },
                    PaginationParams {
                        page: a.page,
                        per_page: a.per_page,
                    },
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "bank_transaction_import" => Some(
            async {
                let a: BankTxImportArgs = parse(arguments)?;
                let r = BankingService::import_transactions(
                    pool,
                    ctx,
                    a.organization_id,
                    a.bank_account_id,
                    a.payload,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "bank_reconciliation_list" => Some(
            async {
                let a: ReconListArgs = parse(arguments)?;
                let r = BankingService::list_reconciliations(
                    pool,
                    ctx,
                    a.organization_id,
                    ReconciliationFilter {
                        bank_account_id: a.bank_account_id,
                    },
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "bank_reconciliation_get" => Some(
            async {
                let a: ReconIdArg = parse(arguments)?;
                let r = BankingService::get_reconciliation(
                    pool,
                    ctx,
                    a.organization_id,
                    a.reconciliation_id,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "bank_reconciliation_start" => Some(
            async {
                let a: ReconStartArgs = parse(arguments)?;
                let r =
                    BankingService::start_reconciliation(pool, ctx, a.organization_id, a.payload)
                        .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "bank_reconciliation_auto_match" => Some(
            async {
                let a: ReconIdArg = parse(arguments)?;
                let r =
                    BankingService::auto_match(pool, ctx, a.organization_id, a.reconciliation_id)
                        .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "bank_reconciliation_match" => Some(
            async {
                let a: ReconMatchArgs = parse(arguments)?;
                let r = BankingService::match_item(
                    pool,
                    ctx,
                    a.organization_id,
                    a.reconciliation_id,
                    a.payload,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "bank_reconciliation_unmatch" => Some(
            async {
                let a: ReconUnmatchArgs = parse(arguments)?;
                let r = BankingService::unmatch_item(
                    pool,
                    ctx,
                    a.organization_id,
                    a.reconciliation_id,
                    a.match_id,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "bank_reconciliation_adjust" => Some(
            async {
                let a: ReconAdjustArgs = parse(arguments)?;
                let r = BankingService::record_adjustment(
                    pool,
                    ctx,
                    a.organization_id,
                    a.reconciliation_id,
                    a.payload,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "bank_reconciliation_complete" => Some(
            async {
                let a: ReconIdArg = parse(arguments)?;
                let r = BankingService::complete_reconciliation(
                    pool,
                    ctx,
                    a.organization_id,
                    a.reconciliation_id,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "bank_rule_list" => Some(
            async {
                let a: OrgArg = parse(arguments)?;
                let r = BankingService::list_bank_rules(pool, ctx, a.organization_id).await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "bank_rule_create" => Some(
            async {
                let a: CreateRuleArgs = parse(arguments)?;
                let r = BankingService::create_bank_rule(pool, ctx, a.organization_id, a.payload)
                    .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "bank_rule_apply" => Some(
            async {
                let a: ApplyRuleArgs = parse(arguments)?;
                let r = BankingService::apply_bank_rules(
                    pool,
                    ctx,
                    a.organization_id,
                    a.bank_account_id,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "bank_rule_delete" => Some(
            async {
                let a: DeleteRuleArgs = parse(arguments)?;
                BankingService::delete_bank_rule(pool, ctx, a.organization_id, a.rule_id).await?;
                Ok(json!({ "deleted": true, "rule_id": a.rule_id }))
            }
            .await,
        ),
        _ => None,
    }
}
