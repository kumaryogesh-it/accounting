use chrono::NaiveDate;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

use crate::common::{context::AuthContext, error::AppError, pagination::PaginationParams};
use crate::mcp::protocol::McpToolDefinition;
use crate::modules::{
    accounting_periods::{
        model::{CreatePeriodRequest, GenerateFiscalYearRequest, PeriodFilter},
        service::AccountingPeriodService,
    },
    chart_of_accounts::{
        model::{AccountFilter, CreateAccountRequest, UpdateAccountRequest},
        service::ChartOfAccountsService,
    },
    currencies::{
        model::{
            ConvertCurrencyRequest, ExchangeRateFilter, RevalueCurrencyRequest,
            SetExchangeRateRequest,
        },
        service::CurrencyService,
    },
    general_ledger::{model::LedgerFilter, service::GeneralLedgerService},
    journal_entries::{
        model::{CreateJournalRequest, JournalFilter, ReverseJournalRequest, UpdateJournalRequest},
        service::JournalService,
    },
};

pub fn accounting_tool_definitions() -> Vec<McpToolDefinition> {
    vec![
        // Chart of Accounts
        McpToolDefinition {
            name: "account_list",
            description: "List chart of accounts for an organization with optional type/status/search filters.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "account_type": { "type": "string", "enum": ["assets", "liabilities", "equity", "revenue", "expenses", "cost_of_goods_sold", "other_income", "other_expenses"] },
                    "is_active": { "type": "boolean" },
                    "search": { "type": "string" },
                    "page": { "type": "integer", "minimum": 1, "default": 1 },
                    "per_page": { "type": "integer", "minimum": 1, "maximum": 100, "default": 50 }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "account_get",
            description: "Retrieve a single account by ID.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "account_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "account_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "account_create",
            description: "Create a new account in the organization's Chart of Accounts.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "code", "name", "account_type"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "parent_id": { "type": "string", "format": "uuid" },
                    "code": { "type": "string" },
                    "name": { "type": "string" },
                    "account_type": { "type": "string", "enum": ["assets", "liabilities", "equity", "revenue", "expenses", "cost_of_goods_sold", "other_income", "other_expenses"] },
                    "currency_code": { "type": "string" },
                    "tax_classification": { "type": "string" },
                    "reporting_classification": { "type": "string" },
                    "description": { "type": "string" },
                    "opening_balance": { "type": "string" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "account_update",
            description: "Update an account's name, parent, classification, or active status.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "account_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "account_id": { "type": "string", "format": "uuid" },
                    "parent_id": { "type": "string", "format": "uuid" },
                    "name": { "type": "string" },
                    "tax_classification": { "type": "string" },
                    "reporting_classification": { "type": "string" },
                    "description": { "type": "string" },
                    "is_active": { "type": "boolean" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "account_archive",
            description: "Archive an unused account (rejected if journal lines exist).",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "account_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "account_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "account_hierarchy_get",
            description: "Retrieve the full hierarchical Chart of Accounts tree.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "account_balance_get",
            description: "Compute an account's posted debit, credit, and net balance.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "account_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "account_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "account_template_apply",
            description: "Apply a standard IFRS or US GAAP Chart of Accounts template to an organization.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "template"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "template": { "type": "string", "enum": ["ifrs_standard", "us_gaap_standard"] }
                },
                "additionalProperties": false
            }),
        },
        // Accounting Periods
        McpToolDefinition {
            name: "period_list",
            description: "List accounting periods for an organization.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "fiscal_year": { "type": "integer" },
                    "status": { "type": "string", "enum": ["open", "locked", "closed"] }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "period_create",
            description: "Create a custom, monthly, quarterly, or annual accounting period.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "name", "period_type", "fiscal_year", "start_date", "end_date"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "name": { "type": "string" },
                    "period_type": { "type": "string", "enum": ["monthly", "quarterly", "annual", "custom"] },
                    "fiscal_year": { "type": "integer" },
                    "start_date": { "type": "string", "format": "date" },
                    "end_date": { "type": "string", "format": "date" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "period_generate_fiscal_year",
            description: "Generate 12 monthly accounting periods for a fiscal year.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "fiscal_year"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "fiscal_year": { "type": "integer" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "period_lock",
            description: "Lock an accounting period to prevent ordinary postings.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "period_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "period_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "period_close",
            description: "Close an accounting period.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "period_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "period_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "period_reopen",
            description: "Reopen a locked or closed accounting period (requires period:reopen permission).",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "period_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "period_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        // Journal Entries
        McpToolDefinition {
            name: "journal_list",
            description: "List journal entries for an organization.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "status": { "type": "string", "enum": ["draft", "pending_approval", "approved", "posted", "reversed"] },
                    "period_id": { "type": "string", "format": "uuid" },
                    "search": { "type": "string" },
                    "page": { "type": "integer", "minimum": 1, "default": 1 },
                    "per_page": { "type": "integer", "minimum": 1, "maximum": 100, "default": 25 }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "journal_get",
            description: "Get a journal entry and all its debit/credit lines.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "journal_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "journal_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "journal_create",
            description: "Create a balanced draft double-entry journal entry (at least 2 lines, Total Debits = Total Credits).",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "transaction_date", "description", "lines"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "transaction_date": { "type": "string", "format": "date" },
                    "posting_date": { "type": "string", "format": "date" },
                    "period_id": { "type": "string", "format": "uuid" },
                    "currency_code": { "type": "string" },
                    "exchange_rate": { "type": "string" },
                    "reference_number": { "type": "string" },
                    "description": { "type": "string" },
                    "lines": {
                        "type": "array",
                        "minItems": 2,
                        "items": {
                            "type": "object",
                            "required": ["account_id", "debit_amount", "credit_amount"],
                            "properties": {
                                "account_id": { "type": "string", "format": "uuid" },
                                "description": { "type": "string" },
                                "debit_amount": { "type": "string" },
                                "credit_amount": { "type": "string" }
                            }
                        }
                    }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "journal_update",
            description: "Update an unposted draft journal entry.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "journal_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "journal_id": { "type": "string", "format": "uuid" },
                    "transaction_date": { "type": "string", "format": "date" },
                    "posting_date": { "type": "string", "format": "date" },
                    "period_id": { "type": "string", "format": "uuid" },
                    "reference_number": { "type": "string" },
                    "description": { "type": "string" },
                    "lines": { "type": "array" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "journal_validate",
            description: "Validate a journal entry's double-entry balancing and open-period eligibility.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "journal_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "journal_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "journal_submit",
            description: "Submit a draft journal entry for approval.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "journal_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "journal_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "journal_approve",
            description: "Approve a draft or pending_approval journal entry.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "journal_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "journal_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "journal_post",
            description: "Post a validated (and approved, if required) journal entry to the General Ledger.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "journal_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "journal_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "journal_reverse",
            description: "Create and post a balancing reversing entry for an immutable posted journal.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "journal_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "journal_id": { "type": "string", "format": "uuid" },
                    "reversal_date": { "type": "string", "format": "date" },
                    "reason": { "type": "string" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "journal_delete_draft",
            description: "Delete an unposted draft journal entry.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "journal_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "journal_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        // General Ledger
        McpToolDefinition {
            name: "ledger_get",
            description: "Retrieve posted general ledger entries for an organization.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "account_id": { "type": "string", "format": "uuid" },
                    "from_date": { "type": "string", "format": "date" },
                    "to_date": { "type": "string", "format": "date" },
                    "search": { "type": "string" },
                    "page": { "type": "integer", "minimum": 1, "default": 1 },
                    "per_page": { "type": "integer", "minimum": 1, "maximum": 100, "default": 25 }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "ledger_search",
            description: "Search general ledger transactions by keyword, account, or date range.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "account_id": { "type": "string", "format": "uuid" },
                    "from_date": { "type": "string", "format": "date" },
                    "to_date": { "type": "string", "format": "date" },
                    "search": { "type": "string" },
                    "page": { "type": "integer", "minimum": 1, "default": 1 },
                    "per_page": { "type": "integer", "minimum": 1, "maximum": 100, "default": 25 }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "ledger_account_transactions",
            description: "Retrieve posted general ledger transactions for a specific account.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "account_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "account_id": { "type": "string", "format": "uuid" },
                    "from_date": { "type": "string", "format": "date" },
                    "to_date": { "type": "string", "format": "date" },
                    "page": { "type": "integer", "minimum": 1, "default": 1 },
                    "per_page": { "type": "integer", "minimum": 1, "maximum": 100, "default": 25 }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "ledger_trial_balance",
            description: "Generate a Trial Balance verifying Total Debits = Total Credits.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "as_of_date": { "type": "string", "format": "date" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "ledger_account_balance",
            description: "Retrieve posted debit, credit, and net balance for an account.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "account_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "account_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "ledger_summary",
            description: "Retrieve organization-level general ledger summary counters (accounts, journals, debits, credits).",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "currency_exchange_rate_list",
            description: "List historical exchange rate records configured for an organization.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "from_currency": { "type": "string", "minLength": 3, "maxLength": 3 },
                    "to_currency": { "type": "string", "minLength": 3, "maxLength": 3 }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "currency_get_exchange_rate",
            description: "Lookup the effective exchange rate between two ISO 4217 currencies as of a date.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "from_currency", "to_currency"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "from_currency": { "type": "string", "minLength": 3, "maxLength": 3 },
                    "to_currency": { "type": "string", "minLength": 3, "maxLength": 3 },
                    "as_of_date": { "type": "string", "format": "date" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "currency_update_exchange_rate",
            description: "Record a dated exchange rate between two currencies without overwriting historical posted rates.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "from_currency", "to_currency", "rate", "effective_date"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "from_currency": { "type": "string" },
                    "to_currency": { "type": "string" },
                    "rate": { "type": "string" },
                    "effective_date": { "type": "string", "format": "date" },
                    "rate_type": { "type": "string", "enum": ["spot", "daily", "monthly", "manual", "closing"] },
                    "source": { "type": "string" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "currency_convert",
            description: "Convert a monetary amount between currencies using exact decimal rounding.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "amount", "from_currency", "to_currency"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "amount": { "type": "string" },
                    "from_currency": { "type": "string" },
                    "to_currency": { "type": "string" },
                    "as_of_date": { "type": "string", "format": "date" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "currency_revaluation_list",
            description: "List foreign currency revaluation runs and generated unrealized FX journals.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "currency_revaluation",
            description: "Revalue open foreign-currency balances and post an unrealized FX gain/loss double-entry journal.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "foreign_currency", "revaluation_date"],
                "properties": {
                    "organization_id": { "type": "string", "format": "uuid" },
                    "foreign_currency": { "type": "string" },
                    "revaluation_date": { "type": "string", "format": "date" },
                    "closing_rate": { "type": "string" }
                },
                "additionalProperties": false
            }),
        },
    ]
}

fn parse<T: for<'de> Deserialize<'de>>(args: Value) -> Result<T, AppError> {
    serde_json::from_value(args)
        .map_err(|e| AppError::Validation(format!("Invalid arguments: {}", e)))
}

#[derive(Deserialize)]
struct OrgOnlyArg {
    organization_id: Uuid,
}

#[derive(Deserialize)]
struct AccountListArgs {
    organization_id: Uuid,
    account_type: Option<String>,
    is_active: Option<bool>,
    search: Option<String>,
    #[serde(default = "d_page")]
    page: i64,
    #[serde(default = "d_per_page")]
    per_page: i64,
}

#[derive(Deserialize)]
struct AccountIdArgs {
    organization_id: Uuid,
    account_id: Uuid,
}

#[derive(Deserialize)]
struct AccountCreateArgs {
    organization_id: Uuid,
    #[serde(flatten)]
    payload: CreateAccountRequest,
}

#[derive(Deserialize)]
struct AccountUpdateArgs {
    organization_id: Uuid,
    account_id: Uuid,
    #[serde(flatten)]
    payload: UpdateAccountRequest,
}

#[derive(Deserialize)]
struct TemplateArgs {
    organization_id: Uuid,
    template: String,
}

#[derive(Deserialize)]
struct PeriodListArgs {
    organization_id: Uuid,
    fiscal_year: Option<i32>,
    status: Option<String>,
}

#[derive(Deserialize)]
struct PeriodCreateArgs {
    organization_id: Uuid,
    #[serde(flatten)]
    payload: CreatePeriodRequest,
}

#[derive(Deserialize)]
struct PeriodGenArgs {
    organization_id: Uuid,
    #[serde(flatten)]
    payload: GenerateFiscalYearRequest,
}

#[derive(Deserialize)]
struct PeriodIdArgs {
    organization_id: Uuid,
    period_id: Uuid,
}

#[derive(Deserialize)]
struct JournalListArgs {
    organization_id: Uuid,
    status: Option<String>,
    period_id: Option<Uuid>,
    search: Option<String>,
    #[serde(default = "d_page")]
    page: i64,
    #[serde(default = "d_per_page")]
    per_page: i64,
}

#[derive(Deserialize)]
struct JournalIdArgs {
    organization_id: Uuid,
    journal_id: Uuid,
}

#[derive(Deserialize)]
struct JournalCreateArgs {
    organization_id: Uuid,
    #[serde(flatten)]
    payload: CreateJournalRequest,
}

#[derive(Deserialize)]
struct JournalUpdateArgs {
    organization_id: Uuid,
    journal_id: Uuid,
    #[serde(flatten)]
    payload: UpdateJournalRequest,
}

#[derive(Deserialize)]
struct JournalReverseArgs {
    organization_id: Uuid,
    journal_id: Uuid,
    #[serde(flatten)]
    payload: ReverseJournalRequest,
}

#[derive(Deserialize)]
struct LedgerArgs {
    organization_id: Uuid,
    account_id: Option<Uuid>,
    from_date: Option<NaiveDate>,
    to_date: Option<NaiveDate>,
    search: Option<String>,
    #[serde(default = "d_page")]
    page: i64,
    #[serde(default = "d_per_page")]
    per_page: i64,
}

#[derive(Deserialize)]
struct TrialBalanceArgs {
    organization_id: Uuid,
    as_of_date: Option<NaiveDate>,
}

fn d_page() -> i64 {
    1
}
fn d_per_page() -> i64 {
    25
}

pub async fn call_accounting_tool(
    pool: &PgPool,
    ctx: &AuthContext,
    name: &str,
    arguments: Value,
) -> Option<Result<Value, AppError>> {
    match name {
        "account_list" => Some(
            async {
                let a: AccountListArgs = parse(arguments)?;
                let res = ChartOfAccountsService::list(
                    pool,
                    ctx,
                    a.organization_id,
                    AccountFilter {
                        account_type: a.account_type,
                        is_active: a.is_active,
                        search: a.search,
                    },
                    PaginationParams {
                        page: a.page,
                        per_page: a.per_page,
                    },
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "account_get" => Some(
            async {
                let a: AccountIdArgs = parse(arguments)?;
                let res =
                    ChartOfAccountsService::get(pool, ctx, a.organization_id, a.account_id).await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "account_create" => Some(
            async {
                let a: AccountCreateArgs = parse(arguments)?;
                let res =
                    ChartOfAccountsService::create(pool, ctx, a.organization_id, a.payload).await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "account_update" => Some(
            async {
                let a: AccountUpdateArgs = parse(arguments)?;
                let res = ChartOfAccountsService::update(
                    pool,
                    ctx,
                    a.organization_id,
                    a.account_id,
                    a.payload,
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "account_archive" => Some(
            async {
                let a: AccountIdArgs = parse(arguments)?;
                let res =
                    ChartOfAccountsService::archive(pool, ctx, a.organization_id, a.account_id)
                        .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "account_hierarchy_get" => Some(
            async {
                let a: OrgOnlyArg = parse(arguments)?;
                let res =
                    ChartOfAccountsService::get_hierarchy(pool, ctx, a.organization_id).await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "account_balance_get" | "ledger_account_balance" => Some(
            async {
                let a: AccountIdArgs = parse(arguments)?;
                let res =
                    ChartOfAccountsService::get_balance(pool, ctx, a.organization_id, a.account_id)
                        .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "account_template_apply" => Some(
            async {
                let a: TemplateArgs = parse(arguments)?;
                let res = ChartOfAccountsService::apply_template(
                    pool,
                    ctx,
                    a.organization_id,
                    &a.template,
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "period_list" => Some(
            async {
                let a: PeriodListArgs = parse(arguments)?;
                let res = AccountingPeriodService::list(
                    pool,
                    ctx,
                    a.organization_id,
                    PeriodFilter {
                        fiscal_year: a.fiscal_year,
                        status: a.status,
                    },
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "period_create" => Some(
            async {
                let a: PeriodCreateArgs = parse(arguments)?;
                let res = AccountingPeriodService::create(pool, ctx, a.organization_id, a.payload)
                    .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "period_generate_fiscal_year" => Some(
            async {
                let a: PeriodGenArgs = parse(arguments)?;
                let res = AccountingPeriodService::generate_fiscal_year(
                    pool,
                    ctx,
                    a.organization_id,
                    a.payload,
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "period_lock" => Some(
            async {
                let a: PeriodIdArgs = parse(arguments)?;
                let res = AccountingPeriodService::lock(pool, ctx, a.organization_id, a.period_id)
                    .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "period_close" => Some(
            async {
                let a: PeriodIdArgs = parse(arguments)?;
                let res = AccountingPeriodService::close(pool, ctx, a.organization_id, a.period_id)
                    .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "period_reopen" => Some(
            async {
                let a: PeriodIdArgs = parse(arguments)?;
                let res =
                    AccountingPeriodService::reopen(pool, ctx, a.organization_id, a.period_id)
                        .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "journal_list" => Some(
            async {
                let a: JournalListArgs = parse(arguments)?;
                let res = JournalService::list(
                    pool,
                    ctx,
                    a.organization_id,
                    JournalFilter {
                        status: a.status,
                        period_id: a.period_id,
                        search: a.search,
                    },
                    PaginationParams {
                        page: a.page,
                        per_page: a.per_page,
                    },
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "journal_get" => Some(
            async {
                let a: JournalIdArgs = parse(arguments)?;
                let res = JournalService::get(pool, ctx, a.organization_id, a.journal_id).await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "journal_create" => Some(
            async {
                let a: JournalCreateArgs = parse(arguments)?;
                let res = JournalService::create(pool, ctx, a.organization_id, a.payload).await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "journal_update" => Some(
            async {
                let a: JournalUpdateArgs = parse(arguments)?;
                let res =
                    JournalService::update(pool, ctx, a.organization_id, a.journal_id, a.payload)
                        .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "journal_validate" => Some(
            async {
                let a: JournalIdArgs = parse(arguments)?;
                let res =
                    JournalService::validate(pool, ctx, a.organization_id, a.journal_id).await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "journal_submit" => Some(
            async {
                let a: JournalIdArgs = parse(arguments)?;
                let res =
                    JournalService::submit(pool, ctx, a.organization_id, a.journal_id).await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "journal_approve" => Some(
            async {
                let a: JournalIdArgs = parse(arguments)?;
                let res =
                    JournalService::approve(pool, ctx, a.organization_id, a.journal_id).await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "journal_post" => Some(
            async {
                let a: JournalIdArgs = parse(arguments)?;
                let res = JournalService::post(pool, ctx, a.organization_id, a.journal_id).await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "journal_reverse" => Some(
            async {
                let a: JournalReverseArgs = parse(arguments)?;
                let res =
                    JournalService::reverse(pool, ctx, a.organization_id, a.journal_id, a.payload)
                        .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "journal_delete_draft" => Some(
            async {
                let a: JournalIdArgs = parse(arguments)?;
                JournalService::delete_draft(pool, ctx, a.organization_id, a.journal_id).await?;
                Ok(json!({ "deleted": true }))
            }
            .await,
        ),
        "ledger_get" | "ledger_search" | "ledger_account_transactions" => Some(
            async {
                let a: LedgerArgs = parse(arguments)?;
                let res = GeneralLedgerService::list_entries(
                    pool,
                    ctx,
                    a.organization_id,
                    LedgerFilter {
                        account_id: a.account_id,
                        from_date: a.from_date,
                        to_date: a.to_date,
                        search: a.search,
                    },
                    PaginationParams {
                        page: a.page,
                        per_page: a.per_page,
                    },
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "ledger_trial_balance" => Some(
            async {
                let a: TrialBalanceArgs = parse(arguments)?;
                let res =
                    GeneralLedgerService::trial_balance(pool, ctx, a.organization_id, a.as_of_date)
                        .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "ledger_summary" => Some(
            async {
                let a: OrgOnlyArg = parse(arguments)?;
                let res = GeneralLedgerService::summary(pool, ctx, a.organization_id).await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "currency_exchange_rate_list" => Some(
            async {
                #[derive(Deserialize)]
                struct Args {
                    organization_id: Uuid,
                    from_currency: Option<String>,
                    to_currency: Option<String>,
                }
                let a: Args = parse(arguments)?;
                let res = CurrencyService::list_exchange_rates(
                    pool,
                    ctx,
                    a.organization_id,
                    ExchangeRateFilter {
                        from_currency: a.from_currency,
                        to_currency: a.to_currency,
                    },
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "currency_get_exchange_rate" => Some(
            async {
                #[derive(Deserialize)]
                struct Args {
                    organization_id: Uuid,
                    from_currency: String,
                    to_currency: String,
                    as_of_date: Option<NaiveDate>,
                }
                let a: Args = parse(arguments)?;
                let res = CurrencyService::get_exchange_rate(
                    pool,
                    ctx,
                    a.organization_id,
                    &a.from_currency,
                    &a.to_currency,
                    a.as_of_date,
                )
                .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "currency_update_exchange_rate" => Some(
            async {
                #[derive(Deserialize)]
                struct Args {
                    organization_id: Uuid,
                    #[serde(flatten)]
                    payload: SetExchangeRateRequest,
                }
                let a: Args = parse(arguments)?;
                let res =
                    CurrencyService::set_exchange_rate(pool, ctx, a.organization_id, a.payload)
                        .await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "currency_convert" => Some(
            async {
                #[derive(Deserialize)]
                struct Args {
                    organization_id: Uuid,
                    #[serde(flatten)]
                    payload: ConvertCurrencyRequest,
                }
                let a: Args = parse(arguments)?;
                let res = CurrencyService::convert(pool, ctx, a.organization_id, a.payload).await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "currency_revaluation_list" => Some(
            async {
                let a: OrgOnlyArg = parse(arguments)?;
                let res = CurrencyService::list_revaluations(pool, ctx, a.organization_id).await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        "currency_revaluation" => Some(
            async {
                #[derive(Deserialize)]
                struct Args {
                    organization_id: Uuid,
                    #[serde(flatten)]
                    payload: RevalueCurrencyRequest,
                }
                let a: Args = parse(arguments)?;
                let res = CurrencyService::revalue(pool, ctx, a.organization_id, a.payload).await?;
                Ok(serde_json::to_value(res).unwrap_or(Value::Null))
            }
            .await,
        ),
        _ => None,
    }
}
