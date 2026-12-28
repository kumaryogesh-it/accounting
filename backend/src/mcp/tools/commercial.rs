use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

use crate::common::{context::AuthContext, error::AppError, pagination::PaginationParams};
use crate::mcp::protocol::McpToolDefinition;
use crate::modules::commercial::{
    model::{
        ApplyCreditNoteRequest, ApplyDebitNoteRequest, CreateCreditNoteRequest,
        CreateDebitNoteRequest, CreatePurchaseOrderRequest, CreateQuoteRequest, CreditNoteFilter,
        DebitNoteFilter, PurchaseOrderFilter, QuoteFilter,
    },
    service::CommercialService,
};

pub fn commercial_tool_definitions() -> Vec<McpToolDefinition> {
    vec![
        McpToolDefinition {
            name: "quote_list",
            description: "List sales quotes/estimates for an organization with optional status or customer filters.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "status": { "type": "string" },
                    "customer_id": { "type": "string", "format": "uuid" },
                    "page": { "type": "integer", "minimum": 1, "default": 1 },
                    "per_page": { "type": "integer", "minimum": 1, "maximum": 100, "default": 25 }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "quote_get",
            description: "Retrieve a sales quote header and line items by ID.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "quote_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "quote_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "quote_create",
            description: "Create a sales quote / estimate for a customer with tax code or manual tax rate lines.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "payload"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "payload": { "type": "object" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "quote_transition",
            description: "Transition a sales quote status (send, accept, or decline).",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "quote_id", "action"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "quote_id": { "type": "string", "format": "uuid" },
                    "action": { "type": "string", "enum": ["send", "accept", "decline"] }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "quote_convert_to_invoice",
            description: "Convert a sales quote into a draft AR sales invoice and mark the quote converted.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "quote_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "quote_id": { "type": "string", "format": "uuid" },
                    "issue_date": { "type": "string", "format": "date" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "purchase_order_list",
            description: "List purchase orders for an organization with optional status or supplier filters.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "status": { "type": "string" },
                    "supplier_id": { "type": "string", "format": "uuid" },
                    "page": { "type": "integer", "minimum": 1, "default": 1 },
                    "per_page": { "type": "integer", "minimum": 1, "maximum": 100, "default": 25 }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "purchase_order_get",
            description: "Retrieve a purchase order header and line items by ID.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "purchase_order_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "purchase_order_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "purchase_order_create",
            description: "Create a supplier purchase order.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "payload"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "payload": { "type": "object" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "purchase_order_approve",
            description: "Approve a draft or sent purchase order.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "purchase_order_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "purchase_order_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "purchase_order_cancel",
            description: "Cancel a draft or approved purchase order before conversion.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "purchase_order_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "purchase_order_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "purchase_order_convert_to_bill",
            description: "Convert a purchase order into a draft AP supplier bill.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "purchase_order_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "purchase_order_id": { "type": "string", "format": "uuid" },
                    "issue_date": { "type": "string", "format": "date" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "credit_note_list",
            description: "List sales credit notes and vendor credits for an organization.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "credit_type": { "type": "string", "enum": ["sales_credit", "vendor_credit"] },
                    "status": { "type": "string" },
                    "page": { "type": "integer", "minimum": 1, "default": 1 },
                    "per_page": { "type": "integer", "minimum": 1, "maximum": 100, "default": 25 }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "credit_note_get",
            description: "Retrieve a credit note header, line items, and invoice/bill applications.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "credit_note_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "credit_note_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "credit_note_create",
            description: "Create a draft sales credit note (for a customer) or vendor credit (from a supplier).",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "payload"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "payload": { "type": "object" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "credit_note_approve",
            description: "Approve a draft credit note and post its balanced double-entry journal to the general ledger.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "credit_note_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "credit_note_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "credit_note_apply",
            description: "Apply an approved sales credit note against an open invoice or a vendor credit against an open bill.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "credit_note_id", "target_id", "amount"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "credit_note_id": { "type": "string", "format": "uuid" },
                    "target_id": { "type": "string", "format": "uuid" },
                    "amount": { "type": "string" },
                    "applied_date": { "type": "string", "format": "date" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "credit_note_void",
            description: "Void a draft credit note before posting.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "credit_note_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "credit_note_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "debit_note_list",
            description: "List purchase/vendor debit notes and sales debit notes for an organization.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "debit_type": { "type": "string", "enum": ["vendor_debit", "sales_debit"] },
                    "status": { "type": "string" },
                    "page": { "type": "integer", "minimum": 1, "default": 1 },
                    "per_page": { "type": "integer", "minimum": 1, "maximum": 100, "default": 25 }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "debit_note_get",
            description: "Fetch a debit note header, line items, and bill applications.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "debit_note_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "debit_note_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "debit_note_create",
            description: "Create a draft purchase debit note (for a supplier) or supplementary sales debit note (for a customer).",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "payload"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "payload": { "type": "object" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "debit_note_approve",
            description: "Approve a draft debit note and post its balanced double-entry journal to the general ledger.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "debit_note_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "debit_note_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "debit_note_apply",
            description: "Apply an approved vendor debit note against an open supplier bill.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "debit_note_id", "target_id", "amount"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "debit_note_id": { "type": "string", "format": "uuid" },
                    "target_id": { "type": "string", "format": "uuid" },
                    "amount": { "type": "string" },
                    "applied_date": { "type": "string", "format": "date" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "debit_note_void",
            description: "Void a draft debit note before posting.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "debit_note_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "debit_note_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
    ]
}

fn parse<T: serde::de::DeserializeOwned>(val: Value) -> Result<T, AppError> {
    serde_json::from_value(val)
        .map_err(|e| AppError::Validation(format!("Invalid tool arguments: {}", e)))
}

#[derive(Deserialize)]
struct QuoteListArgs {
    organization_id: Uuid,
    status: Option<String>,
    customer_id: Option<Uuid>,
    #[serde(default = "d1")]
    page: i64,
    #[serde(default = "d25")]
    per_page: i64,
}
#[derive(Deserialize)]
struct QuoteCreateArgs {
    organization_id: Uuid,
    payload: CreateQuoteRequest,
}
#[derive(Deserialize)]
struct QuoteIdArgs {
    organization_id: Uuid,
    quote_id: Uuid,
}
#[derive(Deserialize)]
struct QuoteTransitionArgs {
    organization_id: Uuid,
    quote_id: Uuid,
    action: String,
}
#[derive(Deserialize)]
struct QuoteConvertArgs {
    organization_id: Uuid,
    quote_id: Uuid,
    issue_date: Option<NaiveDate>,
}
#[derive(Deserialize)]
struct PoListArgs {
    organization_id: Uuid,
    status: Option<String>,
    supplier_id: Option<Uuid>,
    #[serde(default = "d1")]
    page: i64,
    #[serde(default = "d25")]
    per_page: i64,
}
#[derive(Deserialize)]
struct PoCreateArgs {
    organization_id: Uuid,
    payload: CreatePurchaseOrderRequest,
}
#[derive(Deserialize)]
struct PoIdArgs {
    organization_id: Uuid,
    purchase_order_id: Uuid,
    issue_date: Option<NaiveDate>,
}
#[derive(Deserialize)]
struct CnListArgs {
    organization_id: Uuid,
    credit_type: Option<String>,
    status: Option<String>,
    #[serde(default = "d1")]
    page: i64,
    #[serde(default = "d25")]
    per_page: i64,
}
#[derive(Deserialize)]
struct CnCreateArgs {
    organization_id: Uuid,
    payload: CreateCreditNoteRequest,
}
#[derive(Deserialize)]
struct CnIdArgs {
    organization_id: Uuid,
    credit_note_id: Uuid,
}
#[derive(Deserialize)]
struct CnApplyArgs {
    organization_id: Uuid,
    credit_note_id: Uuid,
    target_id: Uuid,
    amount: Decimal,
    applied_date: Option<NaiveDate>,
}
#[derive(Deserialize)]
struct DnListArgs {
    organization_id: Uuid,
    debit_type: Option<String>,
    status: Option<String>,
    #[serde(default = "d1")]
    page: i64,
    #[serde(default = "d25")]
    per_page: i64,
}
#[derive(Deserialize)]
struct DnCreateArgs {
    organization_id: Uuid,
    payload: CreateDebitNoteRequest,
}
#[derive(Deserialize)]
struct DnIdArgs {
    organization_id: Uuid,
    debit_note_id: Uuid,
}
#[derive(Deserialize)]
struct DnApplyArgs {
    organization_id: Uuid,
    debit_note_id: Uuid,
    target_id: Uuid,
    amount: Decimal,
    applied_date: Option<NaiveDate>,
}

fn d1() -> i64 {
    1
}
fn d25() -> i64 {
    25
}

pub async fn call_commercial_tool(
    pool: &PgPool,
    ctx: &AuthContext,
    tool_name: &str,
    arguments: Value,
) -> Option<Result<Value, AppError>> {
    match tool_name {
        "quote_list" => Some(
            async {
                let args: QuoteListArgs = parse(arguments)?;
                let res = CommercialService::list_quotes(
                    pool,
                    ctx,
                    args.organization_id,
                    QuoteFilter {
                        status: args.status,
                        customer_id: args.customer_id,
                    },
                    PaginationParams {
                        page: args.page,
                        per_page: args.per_page,
                    },
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "quote_create" => Some(
            async {
                let args: QuoteCreateArgs = parse(arguments)?;
                let res =
                    CommercialService::create_quote(pool, ctx, args.organization_id, args.payload)
                        .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "quote_get" => Some(
            async {
                let args: QuoteIdArgs = parse(arguments)?;
                let res =
                    CommercialService::get_quote(pool, ctx, args.organization_id, args.quote_id)
                        .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "quote_transition" => Some(
            async {
                let args: QuoteTransitionArgs = parse(arguments)?;
                let res = CommercialService::transition_quote(
                    pool,
                    ctx,
                    args.organization_id,
                    args.quote_id,
                    &args.action,
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "quote_convert_to_invoice" => Some(
            async {
                let args: QuoteConvertArgs = parse(arguments)?;
                let res = CommercialService::convert_quote_to_invoice(
                    pool,
                    ctx,
                    args.organization_id,
                    args.quote_id,
                    args.issue_date,
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "purchase_order_list" => Some(
            async {
                let args: PoListArgs = parse(arguments)?;
                let res = CommercialService::list_purchase_orders(
                    pool,
                    ctx,
                    args.organization_id,
                    PurchaseOrderFilter {
                        status: args.status,
                        supplier_id: args.supplier_id,
                    },
                    PaginationParams {
                        page: args.page,
                        per_page: args.per_page,
                    },
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "purchase_order_create" => Some(
            async {
                let args: PoCreateArgs = parse(arguments)?;
                let res = CommercialService::create_purchase_order(
                    pool,
                    ctx,
                    args.organization_id,
                    args.payload,
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "purchase_order_approve" => Some(
            async {
                let args: PoIdArgs = parse(arguments)?;
                let res = CommercialService::approve_purchase_order(
                    pool,
                    ctx,
                    args.organization_id,
                    args.purchase_order_id,
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "purchase_order_get" => Some(
            async {
                let args: PoIdArgs = parse(arguments)?;
                let res = CommercialService::get_purchase_order(
                    pool,
                    ctx,
                    args.organization_id,
                    args.purchase_order_id,
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "purchase_order_cancel" => Some(
            async {
                let args: PoIdArgs = parse(arguments)?;
                let res = CommercialService::cancel_purchase_order(
                    pool,
                    ctx,
                    args.organization_id,
                    args.purchase_order_id,
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "purchase_order_convert_to_bill" => Some(
            async {
                let args: PoIdArgs = parse(arguments)?;
                let res = CommercialService::convert_po_to_bill(
                    pool,
                    ctx,
                    args.organization_id,
                    args.purchase_order_id,
                    args.issue_date,
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "credit_note_list" => Some(
            async {
                let args: CnListArgs = parse(arguments)?;
                let res = CommercialService::list_credit_notes(
                    pool,
                    ctx,
                    args.organization_id,
                    CreditNoteFilter {
                        credit_type: args.credit_type,
                        status: args.status,
                        customer_id: None,
                        supplier_id: None,
                    },
                    PaginationParams {
                        page: args.page,
                        per_page: args.per_page,
                    },
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "credit_note_create" => Some(
            async {
                let args: CnCreateArgs = parse(arguments)?;
                let res = CommercialService::create_credit_note(
                    pool,
                    ctx,
                    args.organization_id,
                    args.payload,
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "credit_note_get" => Some(
            async {
                let args: CnIdArgs = parse(arguments)?;
                let res = CommercialService::get_credit_note(
                    pool,
                    ctx,
                    args.organization_id,
                    args.credit_note_id,
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "credit_note_void" => Some(
            async {
                let args: CnIdArgs = parse(arguments)?;
                let res = CommercialService::void_credit_note(
                    pool,
                    ctx,
                    args.organization_id,
                    args.credit_note_id,
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "credit_note_approve" => Some(
            async {
                let args: CnIdArgs = parse(arguments)?;
                let res = CommercialService::approve_credit_note(
                    pool,
                    ctx,
                    args.organization_id,
                    args.credit_note_id,
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "credit_note_apply" => Some(
            async {
                let args: CnApplyArgs = parse(arguments)?;
                let res = CommercialService::apply_credit_note(
                    pool,
                    ctx,
                    args.organization_id,
                    args.credit_note_id,
                    ApplyCreditNoteRequest {
                        target_id: args.target_id,
                        amount: args.amount,
                        applied_date: args.applied_date,
                    },
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "debit_note_list" => Some(
            async {
                let args: DnListArgs = parse(arguments)?;
                let res = CommercialService::list_debit_notes(
                    pool,
                    ctx,
                    args.organization_id,
                    DebitNoteFilter {
                        debit_type: args.debit_type,
                        status: args.status,
                        customer_id: None,
                        supplier_id: None,
                    },
                    PaginationParams {
                        page: args.page,
                        per_page: args.per_page,
                    },
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "debit_note_get" => Some(
            async {
                let args: DnIdArgs = parse(arguments)?;
                let res = CommercialService::get_debit_note(
                    pool,
                    ctx,
                    args.organization_id,
                    args.debit_note_id,
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "debit_note_create" => Some(
            async {
                let args: DnCreateArgs = parse(arguments)?;
                let res = CommercialService::create_debit_note(
                    pool,
                    ctx,
                    args.organization_id,
                    args.payload,
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "debit_note_approve" => Some(
            async {
                let args: DnIdArgs = parse(arguments)?;
                let res = CommercialService::approve_debit_note(
                    pool,
                    ctx,
                    args.organization_id,
                    args.debit_note_id,
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "debit_note_apply" => Some(
            async {
                let args: DnApplyArgs = parse(arguments)?;
                let res = CommercialService::apply_debit_note(
                    pool,
                    ctx,
                    args.organization_id,
                    args.debit_note_id,
                    ApplyDebitNoteRequest {
                        target_id: args.target_id,
                        amount: args.amount,
                        applied_date: args.applied_date,
                    },
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "debit_note_void" => Some(
            async {
                let args: DnIdArgs = parse(arguments)?;
                let res = CommercialService::void_debit_note(
                    pool,
                    ctx,
                    args.organization_id,
                    args.debit_note_id,
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        _ => None,
    }
}
