use chrono::NaiveDate;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

use crate::common::{
    context::AuthContext, error::AppError, export::encode_base64, pagination::PaginationParams,
};
use crate::mcp::protocol::McpToolDefinition;
use crate::modules::{
    accounts_payable::{
        model::{
            BillFilter, CreateBillRequest, CreateSupplierRequest, PayBillRequest,
            UpdateBillRequest, UpdateSupplierRequest,
        },
        service::AccountsPayableService,
    },
    accounts_receivable::{
        model::{
            CancelDocumentRequest, CreateCustomerRequest, CreateInvoiceRequest, InvoiceFilter,
            PartyFilter, RecordInvoicePaymentRequest, UpdateCustomerRequest, UpdateInvoiceRequest,
        },
        service::AccountsReceivableService,
    },
    vouchers::{
        model::{CreatePaymentVoucherRequest, PaymentVoucherFilter},
        service::VouchersService,
    },
};

fn org_prop() -> Value {
    json!({ "type": "string", "format": "uuid" })
}

pub fn billing_tool_definitions() -> Vec<McpToolDefinition> {
    vec![
        McpToolDefinition {
            name: "customer_list",
            description: "List customers in an organization with search and active status filters.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "search": { "type": "string" },
                    "is_active": { "type": "boolean" },
                    "page": { "type": "integer", "minimum": 1, "default": 1 },
                    "per_page": { "type": "integer", "minimum": 1, "maximum": 100, "default": 25 }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "customer_get",
            description: "Get customer details by ID.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "customer_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "customer_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "customer_create",
            description: "Create a new customer profile for sales invoicing.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "code", "name"],
                "properties": {
                    "organization_id": org_prop(),
                    "code": { "type": "string" },
                    "name": { "type": "string" },
                    "legal_name": { "type": "string" },
                    "email": { "type": "string" },
                    "phone": { "type": "string" },
                    "tax_id": { "type": "string" },
                    "billing_address": { "type": "string" },
                    "currency_code": { "type": "string" },
                    "payment_terms_days": { "type": "integer", "minimum": 0, "maximum": 365 },
                    "receivable_account_id": { "type": "string", "format": "uuid" },
                    "notes": { "type": "string" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "customer_update",
            description: "Update an existing customer profile.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "customer_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "customer_id": { "type": "string", "format": "uuid" },
                    "name": { "type": "string" },
                    "legal_name": { "type": "string" },
                    "email": { "type": "string" },
                    "phone": { "type": "string" },
                    "tax_id": { "type": "string" },
                    "billing_address": { "type": "string" },
                    "currency_code": { "type": "string" },
                    "payment_terms_days": { "type": "integer" },
                    "receivable_account_id": { "type": "string", "format": "uuid" },
                    "notes": { "type": "string" },
                    "is_active": { "type": "boolean" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "invoice_list",
            description: "List sales invoices for an organization.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "status": { "type": "string", "enum": ["draft", "approved", "sent", "partially_paid", "paid", "cancelled"] },
                    "customer_id": { "type": "string", "format": "uuid" },
                    "page": { "type": "integer", "minimum": 1, "default": 1 },
                    "per_page": { "type": "integer", "minimum": 1, "maximum": 100, "default": 25 }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "invoice_get",
            description: "Retrieve a sales invoice with its lines and payment history.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "invoice_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "invoice_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "invoice_create",
            description: "Create a draft sales invoice with revenue accounts, quantities, unit prices, and tax rates.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "customer_id", "issue_date", "lines"],
                "properties": {
                    "organization_id": org_prop(),
                    "customer_id": { "type": "string", "format": "uuid" },
                    "issue_date": { "type": "string", "format": "date" },
                    "due_date": { "type": "string", "format": "date" },
                    "currency_code": { "type": "string" },
                    "exchange_rate": { "type": "string" },
                    "reference_number": { "type": "string" },
                    "notes": { "type": "string" },
                    "receivable_account_id": { "type": "string", "format": "uuid" },
                    "lines": { "type": "array", "minItems": 1 }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "invoice_update",
            description: "Modify a draft sales invoice.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "invoice_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "invoice_id": { "type": "string", "format": "uuid" },
                    "customer_id": { "type": "string", "format": "uuid" },
                    "issue_date": { "type": "string", "format": "date" },
                    "due_date": { "type": "string", "format": "date" },
                    "currency_code": { "type": "string" },
                    "exchange_rate": { "type": "string" },
                    "reference_number": { "type": "string" },
                    "notes": { "type": "string" },
                    "receivable_account_id": { "type": "string", "format": "uuid" },
                    "lines": { "type": "array", "minItems": 1 }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "invoice_approve",
            description: "Approve a draft invoice and atomically post a double-entry AR/Revenue/Tax journal entry.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "invoice_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "invoice_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "invoice_send",
            description: "Mark an approved sales invoice as sent to the customer.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "invoice_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "invoice_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "invoice_record_payment",
            description: "Record a customer payment (partial or full) against an invoice and post Cash Debit / AR Credit.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "invoice_id", "payment_date", "amount"],
                "properties": {
                    "organization_id": org_prop(),
                    "invoice_id": { "type": "string", "format": "uuid" },
                    "payment_date": { "type": "string", "format": "date" },
                    "amount": { "type": "string" },
                    "cash_account_id": { "type": "string", "format": "uuid" },
                    "exchange_rate": { "type": "string" },
                    "payment_method": { "type": "string" },
                    "reference": { "type": "string" },
                    "notes": { "type": "string" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "invoice_cancel",
            description: "Cancel an unpaid invoice (reversing any posted AR journal entry cleanly).",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "invoice_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "invoice_id": { "type": "string", "format": "uuid" },
                    "reason": { "type": "string" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "invoice_pdf_export",
            description: "Export a branded Tax Invoice as a Base64-encoded PDF document.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "invoice_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "invoice_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "supplier_list",
            description: "List suppliers in an organization with search and active filters.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "search": { "type": "string" },
                    "is_active": { "type": "boolean" },
                    "page": { "type": "integer", "minimum": 1, "default": 1 },
                    "per_page": { "type": "integer", "minimum": 1, "maximum": 100, "default": 25 }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "supplier_get",
            description: "Get supplier details by ID.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "supplier_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "supplier_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "supplier_create",
            description: "Create a new supplier/vendor profile for accounts payable bills.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "code", "name"],
                "properties": {
                    "organization_id": org_prop(),
                    "code": { "type": "string" },
                    "name": { "type": "string" },
                    "legal_name": { "type": "string" },
                    "email": { "type": "string" },
                    "phone": { "type": "string" },
                    "tax_id": { "type": "string" },
                    "billing_address": { "type": "string" },
                    "currency_code": { "type": "string" },
                    "payment_terms_days": { "type": "integer", "minimum": 0, "maximum": 365 },
                    "payable_account_id": { "type": "string", "format": "uuid" },
                    "default_expense_account_id": { "type": "string", "format": "uuid" },
                    "notes": { "type": "string" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "supplier_update",
            description: "Update an existing supplier profile.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "supplier_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "supplier_id": { "type": "string", "format": "uuid" },
                    "name": { "type": "string" },
                    "legal_name": { "type": "string" },
                    "email": { "type": "string" },
                    "phone": { "type": "string" },
                    "tax_id": { "type": "string" },
                    "billing_address": { "type": "string" },
                    "currency_code": { "type": "string" },
                    "payment_terms_days": { "type": "integer" },
                    "payable_account_id": { "type": "string", "format": "uuid" },
                    "default_expense_account_id": { "type": "string", "format": "uuid" },
                    "notes": { "type": "string" },
                    "is_active": { "type": "boolean" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "bill_list",
            description: "List supplier bills for an organization.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "status": { "type": "string", "enum": ["draft", "approved", "partially_paid", "paid", "cancelled"] },
                    "supplier_id": { "type": "string", "format": "uuid" },
                    "page": { "type": "integer", "minimum": 1, "default": 1 },
                    "per_page": { "type": "integer", "minimum": 1, "maximum": 100, "default": 25 }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "bill_get",
            description: "Retrieve a supplier bill with its lines and payment history.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "bill_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "bill_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "bill_create",
            description: "Create a draft supplier bill with expense accounts, quantities, unit costs, and tax rates.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "supplier_id", "issue_date", "lines"],
                "properties": {
                    "organization_id": org_prop(),
                    "supplier_id": { "type": "string", "format": "uuid" },
                    "supplier_invoice_number": { "type": "string" },
                    "issue_date": { "type": "string", "format": "date" },
                    "due_date": { "type": "string", "format": "date" },
                    "currency_code": { "type": "string" },
                    "exchange_rate": { "type": "string" },
                    "notes": { "type": "string" },
                    "payable_account_id": { "type": "string", "format": "uuid" },
                    "lines": { "type": "array", "minItems": 1 }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "bill_update",
            description: "Modify a draft supplier bill.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "bill_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "bill_id": { "type": "string", "format": "uuid" },
                    "supplier_id": { "type": "string", "format": "uuid" },
                    "supplier_invoice_number": { "type": "string" },
                    "issue_date": { "type": "string", "format": "date" },
                    "due_date": { "type": "string", "format": "date" },
                    "currency_code": { "type": "string" },
                    "exchange_rate": { "type": "string" },
                    "notes": { "type": "string" },
                    "payable_account_id": { "type": "string", "format": "uuid" },
                    "lines": { "type": "array", "minItems": 1 }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "bill_approve",
            description: "Approve a draft supplier bill and atomically post a double-entry Expense/Tax/AP journal entry.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "bill_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "bill_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "bill_pay",
            description: "Record a payment (partial or full) for an approved bill and post AP Debit / Cash Credit.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "bill_id", "payment_date", "amount"],
                "properties": {
                    "organization_id": org_prop(),
                    "bill_id": { "type": "string", "format": "uuid" },
                    "payment_date": { "type": "string", "format": "date" },
                    "amount": { "type": "string" },
                    "cash_account_id": { "type": "string", "format": "uuid" },
                    "exchange_rate": { "type": "string" },
                    "payment_method": { "type": "string" },
                    "reference": { "type": "string" },
                    "notes": { "type": "string" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "bill_cancel",
            description: "Cancel an unpaid supplier bill (reversing any posted AP journal entry cleanly).",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "bill_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "bill_id": { "type": "string", "format": "uuid" },
                    "reason": { "type": "string" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "report_accounts_receivable",
            description: "Generate Accounts Receivable aging report across 30/60/90+ day overdue buckets.",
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
            name: "customer_statement_get",
            description: "Generate a customer ledger statement of posted invoices, receipts, and running balance.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "customer_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "customer_id": { "type": "string", "format": "uuid" },
                    "start_date": { "type": "string", "format": "date" },
                    "end_date": { "type": "string", "format": "date" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "report_accounts_payable",
            description: "Generate Accounts Payable aging report across 30/60/90+ day overdue buckets.",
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
            name: "supplier_statement_get",
            description: "Generate a supplier ledger statement of posted bills, payments, and running balance.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "supplier_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "supplier_id": { "type": "string", "format": "uuid" },
                    "start_date": { "type": "string", "format": "date" },
                    "end_date": { "type": "string", "format": "date" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "payment_voucher_list",
            description: "List outgoing supplier/direct payment vouchers and incoming customer/direct receipt vouchers.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "payment_type": { "type": "string", "enum": ["supplier_payment", "customer_receipt"] },
                    "customer_id": { "type": "string", "format": "uuid" },
                    "supplier_id": { "type": "string", "format": "uuid" },
                    "page": { "type": "integer", "minimum": 1, "default": 1 },
                    "per_page": { "type": "integer", "minimum": 1, "maximum": 100, "default": 25 }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "payment_voucher_create",
            description: "Create and post an outgoing Payment voucher (against bill, supplier advance, or expense account) or incoming Receipt voucher (against invoice, customer advance, or income account).",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "payment_type", "payment_date", "amount"],
                "properties": {
                    "organization_id": org_prop(),
                    "payment_type": { "type": "string", "enum": ["supplier_payment", "customer_receipt"] },
                    "payment_date": { "type": "string", "format": "date" },
                    "amount": { "type": "string" },
                    "currency_code": { "type": "string" },
                    "exchange_rate": { "type": "string" },
                    "cash_account_id": { "type": "string", "format": "uuid" },
                    "invoice_id": { "type": "string", "format": "uuid" },
                    "bill_id": { "type": "string", "format": "uuid" },
                    "customer_id": { "type": "string", "format": "uuid" },
                    "supplier_id": { "type": "string", "format": "uuid" },
                    "offset_account_id": { "type": "string", "format": "uuid" },
                    "payment_method": { "type": "string" },
                    "reference": { "type": "string" },
                    "notes": { "type": "string" }
                },
                "additionalProperties": false
            }),
        },
    ]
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
struct PartyListArgs {
    organization_id: Uuid,
    search: Option<String>,
    is_active: Option<bool>,
    #[serde(default = "default_page")]
    page: i64,
    #[serde(default = "default_per_page")]
    per_page: i64,
}
#[derive(Deserialize)]
struct CustomerIdArg {
    organization_id: Uuid,
    customer_id: Uuid,
}
#[derive(Deserialize)]
struct AgingArgs {
    organization_id: Uuid,
    as_of_date: Option<NaiveDate>,
}
#[derive(Deserialize)]
struct CustomerStmtArgs {
    organization_id: Uuid,
    customer_id: Uuid,
    start_date: Option<NaiveDate>,
    end_date: Option<NaiveDate>,
}
#[derive(Deserialize)]
struct SupplierStmtArgs {
    organization_id: Uuid,
    supplier_id: Uuid,
    start_date: Option<NaiveDate>,
    end_date: Option<NaiveDate>,
}
#[derive(Deserialize)]
struct CustomerCreateArgs {
    organization_id: Uuid,
    #[serde(flatten)]
    payload: CreateCustomerRequest,
}
#[derive(Deserialize)]
struct CustomerUpdateArgs {
    organization_id: Uuid,
    customer_id: Uuid,
    #[serde(flatten)]
    payload: UpdateCustomerRequest,
}
#[derive(Deserialize)]
struct InvoiceListArgs {
    organization_id: Uuid,
    status: Option<String>,
    customer_id: Option<Uuid>,
    #[serde(default = "default_page")]
    page: i64,
    #[serde(default = "default_per_page")]
    per_page: i64,
}
#[derive(Deserialize)]
struct InvoiceIdArg {
    organization_id: Uuid,
    invoice_id: Uuid,
}
#[derive(Deserialize)]
struct InvoiceCreateArgs {
    organization_id: Uuid,
    #[serde(flatten)]
    payload: CreateInvoiceRequest,
}
#[derive(Deserialize)]
struct InvoiceUpdateArgs {
    organization_id: Uuid,
    invoice_id: Uuid,
    #[serde(flatten)]
    payload: UpdateInvoiceRequest,
}
#[derive(Deserialize)]
struct InvoicePayArgs {
    organization_id: Uuid,
    invoice_id: Uuid,
    #[serde(flatten)]
    payload: RecordInvoicePaymentRequest,
}
#[derive(Deserialize)]
struct InvoiceCancelArgs {
    organization_id: Uuid,
    invoice_id: Uuid,
    reason: Option<String>,
}
#[derive(Deserialize)]
struct SupplierIdArg {
    organization_id: Uuid,
    supplier_id: Uuid,
}
#[derive(Deserialize)]
struct SupplierCreateArgs {
    organization_id: Uuid,
    #[serde(flatten)]
    payload: CreateSupplierRequest,
}
#[derive(Deserialize)]
struct SupplierUpdateArgs {
    organization_id: Uuid,
    supplier_id: Uuid,
    #[serde(flatten)]
    payload: UpdateSupplierRequest,
}
#[derive(Deserialize)]
struct BillListArgs {
    organization_id: Uuid,
    status: Option<String>,
    supplier_id: Option<Uuid>,
    #[serde(default = "default_page")]
    page: i64,
    #[serde(default = "default_per_page")]
    per_page: i64,
}
#[derive(Deserialize)]
struct BillIdArg {
    organization_id: Uuid,
    bill_id: Uuid,
}
#[derive(Deserialize)]
struct BillCreateArgs {
    organization_id: Uuid,
    #[serde(flatten)]
    payload: CreateBillRequest,
}
#[derive(Deserialize)]
struct BillUpdateArgs {
    organization_id: Uuid,
    bill_id: Uuid,
    #[serde(flatten)]
    payload: UpdateBillRequest,
}
#[derive(Deserialize)]
struct BillPayArgs {
    organization_id: Uuid,
    bill_id: Uuid,
    #[serde(flatten)]
    payload: PayBillRequest,
}
#[derive(Deserialize)]
struct BillCancelArgs {
    organization_id: Uuid,
    bill_id: Uuid,
    reason: Option<String>,
}
#[derive(Deserialize)]
struct PaymentVoucherListArgs {
    organization_id: Uuid,
    payment_type: Option<String>,
    customer_id: Option<Uuid>,
    supplier_id: Option<Uuid>,
    #[serde(default = "default_page")]
    page: i64,
    #[serde(default = "default_per_page")]
    per_page: i64,
}
#[derive(Deserialize)]
struct PaymentVoucherCreateArgs {
    organization_id: Uuid,
    #[serde(flatten)]
    payload: CreatePaymentVoucherRequest,
}

pub async fn call_billing_tool(
    pool: &PgPool,
    ctx: &AuthContext,
    name: &str,
    arguments: Value,
) -> Option<Result<Value, AppError>> {
    match name {
        "customer_list" => Some(
            async {
                let a: PartyListArgs = parse(arguments)?;
                let r = AccountsReceivableService::list_customers(
                    pool,
                    ctx,
                    a.organization_id,
                    PartyFilter {
                        search: a.search,
                        is_active: a.is_active,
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
        "customer_get" => Some(
            async {
                let a: CustomerIdArg = parse(arguments)?;
                let r = AccountsReceivableService::get_customer(
                    pool,
                    ctx,
                    a.organization_id,
                    a.customer_id,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "customer_create" => Some(
            async {
                let a: CustomerCreateArgs = parse(arguments)?;
                let r = AccountsReceivableService::create_customer(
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
        "customer_update" => Some(
            async {
                let a: CustomerUpdateArgs = parse(arguments)?;
                let r = AccountsReceivableService::update_customer(
                    pool,
                    ctx,
                    a.organization_id,
                    a.customer_id,
                    a.payload,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "invoice_list" => Some(
            async {
                let a: InvoiceListArgs = parse(arguments)?;
                let r = AccountsReceivableService::list_invoices(
                    pool,
                    ctx,
                    a.organization_id,
                    InvoiceFilter {
                        status: a.status,
                        customer_id: a.customer_id,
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
        "invoice_get" => Some(
            async {
                let a: InvoiceIdArg = parse(arguments)?;
                let r = AccountsReceivableService::get_invoice(
                    pool,
                    ctx,
                    a.organization_id,
                    a.invoice_id,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "invoice_create" => Some(
            async {
                let a: InvoiceCreateArgs = parse(arguments)?;
                let r = AccountsReceivableService::create_invoice(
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
        "invoice_update" => Some(
            async {
                let a: InvoiceUpdateArgs = parse(arguments)?;
                let r = AccountsReceivableService::update_invoice(
                    pool,
                    ctx,
                    a.organization_id,
                    a.invoice_id,
                    a.payload,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "invoice_approve" => Some(
            async {
                let a: InvoiceIdArg = parse(arguments)?;
                let r = AccountsReceivableService::approve_invoice(
                    pool,
                    ctx,
                    a.organization_id,
                    a.invoice_id,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "invoice_send" => Some(
            async {
                let a: InvoiceIdArg = parse(arguments)?;
                let r = AccountsReceivableService::send_invoice(
                    pool,
                    ctx,
                    a.organization_id,
                    a.invoice_id,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "invoice_record_payment" => Some(
            async {
                let a: InvoicePayArgs = parse(arguments)?;
                let r = AccountsReceivableService::record_payment(
                    pool,
                    ctx,
                    a.organization_id,
                    a.invoice_id,
                    a.payload,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "invoice_cancel" => Some(
            async {
                let a: InvoiceCancelArgs = parse(arguments)?;
                let r = AccountsReceivableService::cancel_invoice(
                    pool,
                    ctx,
                    a.organization_id,
                    a.invoice_id,
                    CancelDocumentRequest { reason: a.reason },
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "invoice_pdf_export" => Some(
            async {
                let a: InvoiceIdArg = parse(arguments)?;
                let (filename, pdf_bytes) = AccountsReceivableService::export_invoice_pdf(
                    pool,
                    ctx,
                    a.organization_id,
                    a.invoice_id,
                )
                .await?;
                Ok(json!({
                    "filename": filename,
                    "content_type": "application/pdf",
                    "encoding": "base64",
                    "content": encode_base64(&pdf_bytes)
                }))
            }
            .await,
        ),
        "supplier_list" => Some(
            async {
                let a: PartyListArgs = parse(arguments)?;
                let r = AccountsPayableService::list_suppliers(
                    pool,
                    ctx,
                    a.organization_id,
                    PartyFilter {
                        search: a.search,
                        is_active: a.is_active,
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
        "supplier_get" => Some(
            async {
                let a: SupplierIdArg = parse(arguments)?;
                let r = AccountsPayableService::get_supplier(
                    pool,
                    ctx,
                    a.organization_id,
                    a.supplier_id,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "supplier_create" => Some(
            async {
                let a: SupplierCreateArgs = parse(arguments)?;
                let r = AccountsPayableService::create_supplier(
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
        "supplier_update" => Some(
            async {
                let a: SupplierUpdateArgs = parse(arguments)?;
                let r = AccountsPayableService::update_supplier(
                    pool,
                    ctx,
                    a.organization_id,
                    a.supplier_id,
                    a.payload,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "bill_list" => Some(
            async {
                let a: BillListArgs = parse(arguments)?;
                let r = AccountsPayableService::list_bills(
                    pool,
                    ctx,
                    a.organization_id,
                    BillFilter {
                        status: a.status,
                        supplier_id: a.supplier_id,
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
        "bill_get" => Some(
            async {
                let a: BillIdArg = parse(arguments)?;
                let r = AccountsPayableService::get_bill(pool, ctx, a.organization_id, a.bill_id)
                    .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "bill_create" => Some(
            async {
                let a: BillCreateArgs = parse(arguments)?;
                let r =
                    AccountsPayableService::create_bill(pool, ctx, a.organization_id, a.payload)
                        .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "bill_update" => Some(
            async {
                let a: BillUpdateArgs = parse(arguments)?;
                let r = AccountsPayableService::update_bill(
                    pool,
                    ctx,
                    a.organization_id,
                    a.bill_id,
                    a.payload,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "bill_approve" => Some(
            async {
                let a: BillIdArg = parse(arguments)?;
                let r =
                    AccountsPayableService::approve_bill(pool, ctx, a.organization_id, a.bill_id)
                        .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "bill_pay" => Some(
            async {
                let a: BillPayArgs = parse(arguments)?;
                let r = AccountsPayableService::pay_bill(
                    pool,
                    ctx,
                    a.organization_id,
                    a.bill_id,
                    a.payload,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "bill_cancel" => Some(
            async {
                let a: BillCancelArgs = parse(arguments)?;
                let r = AccountsPayableService::cancel_bill(
                    pool,
                    ctx,
                    a.organization_id,
                    a.bill_id,
                    CancelDocumentRequest { reason: a.reason },
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "report_accounts_receivable" => Some(
            async {
                let a: AgingArgs = parse(arguments)?;
                let r = AccountsReceivableService::get_aging(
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
        "customer_statement_get" => Some(
            async {
                let a: CustomerStmtArgs = parse(arguments)?;
                let r = AccountsReceivableService::get_customer_statement(
                    pool,
                    ctx,
                    a.organization_id,
                    a.customer_id,
                    a.start_date,
                    a.end_date,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "report_accounts_payable" => Some(
            async {
                let a: AgingArgs = parse(arguments)?;
                let r =
                    AccountsPayableService::get_aging(pool, ctx, a.organization_id, a.as_of_date)
                        .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "supplier_statement_get" => Some(
            async {
                let a: SupplierStmtArgs = parse(arguments)?;
                let r = AccountsPayableService::get_supplier_statement(
                    pool,
                    ctx,
                    a.organization_id,
                    a.supplier_id,
                    a.start_date,
                    a.end_date,
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            .await,
        ),
        "payment_voucher_list" => Some(
            async {
                let a: PaymentVoucherListArgs = parse(arguments)?;
                let r = VouchersService::list_payment_vouchers(
                    pool,
                    ctx,
                    a.organization_id,
                    PaymentVoucherFilter {
                        payment_type: a.payment_type,
                        customer_id: a.customer_id,
                        supplier_id: a.supplier_id,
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
        "payment_voucher_create" => Some(
            async {
                let a: PaymentVoucherCreateArgs = parse(arguments)?;
                let r = VouchersService::create_payment_voucher(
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
        _ => None,
    }
}
