use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

use crate::common::{context::AuthContext, error::AppError};
use crate::mcp::protocol::McpToolDefinition;
use crate::modules::payroll::{
    model::{
        CreateEmployeeRequest, CreatePayrollRunRequest, PayPayrollRunRequest, UpdateEmployeeRequest,
    },
    service::PayrollService,
};

fn org_prop() -> Value {
    json!({ "type": "string", "format": "uuid" })
}

pub fn payroll_tool_definitions() -> Vec<McpToolDefinition> {
    vec![
        McpToolDefinition {
            name: "payroll_employee_list",
            description: "List employees configured for an organization with salary, tax rate, and status details.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "status": { "type": "string", "enum": ["active", "inactive", "terminated"] }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "payroll_employee_create",
            description: "Create an employee record with salary, employee withholding rate, deductions, and employer payroll tax rate.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "employee_code", "full_name", "base_salary"],
                "properties": {
                    "organization_id": org_prop(),
                    "employee_code": { "type": "string" },
                    "full_name": { "type": "string" },
                    "email": { "type": "string" },
                    "department": { "type": "string" },
                    "job_title": { "type": "string" },
                    "pay_frequency": { "type": "string", "enum": ["weekly", "biweekly", "semimonthly", "monthly"] },
                    "currency_code": { "type": "string" },
                    "base_salary": { "type": "string" },
                    "tax_rate_percent": { "type": "string" },
                    "deduction_amount": { "type": "string" },
                    "employer_tax_rate_percent": { "type": "string" },
                    "expense_account_id": { "type": "string", "format": "uuid" },
                    "hired_at": { "type": "string", "format": "date" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "payroll_employee_update",
            description: "Update an employee's salary, withholding rate, job title, department, or active status.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "employee_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "employee_id": { "type": "string", "format": "uuid" },
                    "full_name": { "type": "string" },
                    "email": { "type": "string" },
                    "department": { "type": "string" },
                    "job_title": { "type": "string" },
                    "pay_frequency": { "type": "string", "enum": ["weekly", "biweekly", "semimonthly", "monthly"] },
                    "base_salary": { "type": "string" },
                    "tax_rate_percent": { "type": "string" },
                    "deduction_amount": { "type": "string" },
                    "employer_tax_rate_percent": { "type": "string" },
                    "status": { "type": "string", "enum": ["active", "inactive", "terminated"] }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "payroll_run_list",
            description: "List payroll runs and their gross, tax, net, and employer tax totals.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id"],
                "properties": { "organization_id": org_prop() },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "payroll_run_get",
            description: "Fetch a payroll run with all employee payslip calculation lines.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "run_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "run_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "payroll_run_create",
            description: "Create a draft payroll run for active employees in the organization.",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "period_start", "period_end", "pay_date"],
                "properties": {
                    "organization_id": org_prop(),
                    "period_start": { "type": "string", "format": "date" },
                    "period_end": { "type": "string", "format": "date" },
                    "pay_date": { "type": "string", "format": "date" },
                    "pay_frequency": { "type": "string" },
                    "notes": { "type": "string" },
                    "expense_account_id": { "type": "string", "format": "uuid" },
                    "payable_account_id": { "type": "string", "format": "uuid" },
                    "tax_liability_account_id": { "type": "string", "format": "uuid" },
                    "employees": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "required": ["employee_id"],
                            "properties": {
                                "employee_id": { "type": "string", "format": "uuid" },
                                "gross_pay": { "type": "string" },
                                "bonus": { "type": "string" },
                                "other_deductions": { "type": "string" }
                            }
                        }
                    }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "payroll_run_approve",
            description: "Approve a draft payroll run and post its balanced accrual journal entry (Salaries Expense DR, Salaries Payable & Tax Payable CR).",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "run_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "run_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "payroll_run_pay",
            description: "Pay an approved payroll run and post its cash disbursement journal entry (Salaries Payable DR / Cash CR).",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "run_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "run_id": { "type": "string", "format": "uuid" },
                    "cash_account_id": { "type": "string", "format": "uuid" },
                    "payment_date": { "type": "string", "format": "date" }
                },
                "additionalProperties": false
            }),
        },
        McpToolDefinition {
            name: "payroll_run_cancel",
            description: "Cancel a draft or approved payroll run (reversing the posted accrual journal if already approved).",
            input_schema: json!({
                "type": "object",
                "required": ["organization_id", "run_id"],
                "properties": {
                    "organization_id": org_prop(),
                    "run_id": { "type": "string", "format": "uuid" }
                },
                "additionalProperties": false
            }),
        },
    ]
}

#[derive(Deserialize)]
struct ListEmployeesArgs {
    organization_id: Uuid,
    status: Option<String>,
}

#[derive(Deserialize)]
struct CreateEmployeeArgs {
    organization_id: Uuid,
    #[serde(flatten)]
    payload: CreateEmployeeRequest,
}

#[derive(Deserialize)]
struct UpdateEmployeeArgs {
    organization_id: Uuid,
    employee_id: Uuid,
    #[serde(flatten)]
    payload: UpdateEmployeeRequest,
}

#[derive(Deserialize)]
struct OrgOnlyArgs {
    organization_id: Uuid,
}

#[derive(Deserialize)]
struct RunIdArgs {
    organization_id: Uuid,
    run_id: Uuid,
}

#[derive(Deserialize)]
struct CreateRunArgs {
    organization_id: Uuid,
    #[serde(flatten)]
    payload: CreatePayrollRunRequest,
}

#[derive(Deserialize)]
struct PayRunArgs {
    organization_id: Uuid,
    run_id: Uuid,
    #[serde(flatten)]
    payload: PayPayrollRunRequest,
}

pub async fn call_payroll_tool(
    pool: &PgPool,
    ctx: &AuthContext,
    name: &str,
    arguments: Value,
) -> Option<Result<Value, AppError>> {
    match name {
        "payroll_employee_list" => Some(
            async {
                let args: ListEmployeesArgs = serde_json::from_value(arguments)
                    .map_err(|e| AppError::Validation(e.to_string()))?;
                let employees = PayrollService::list_employees(
                    pool,
                    ctx,
                    args.organization_id,
                    args.status.as_deref(),
                )
                .await?;
                Ok(json!({ "employees": employees }))
            }
            .await,
        ),
        "payroll_employee_create" => Some(
            async {
                let args: CreateEmployeeArgs = serde_json::from_value(arguments)
                    .map_err(|e| AppError::Validation(e.to_string()))?;
                let employee =
                    PayrollService::create_employee(pool, ctx, args.organization_id, args.payload)
                        .await?;
                Ok(json!(employee))
            }
            .await,
        ),
        "payroll_employee_update" => Some(
            async {
                let args: UpdateEmployeeArgs = serde_json::from_value(arguments)
                    .map_err(|e| AppError::Validation(e.to_string()))?;
                let employee = PayrollService::update_employee(
                    pool,
                    ctx,
                    args.organization_id,
                    args.employee_id,
                    args.payload,
                )
                .await?;
                Ok(json!(employee))
            }
            .await,
        ),
        "payroll_run_list" => Some(
            async {
                let args: OrgOnlyArgs = serde_json::from_value(arguments)
                    .map_err(|e| AppError::Validation(e.to_string()))?;
                let runs = PayrollService::list_runs(pool, ctx, args.organization_id).await?;
                Ok(json!({ "runs": runs }))
            }
            .await,
        ),
        "payroll_run_get" => Some(
            async {
                let args: RunIdArgs = serde_json::from_value(arguments)
                    .map_err(|e| AppError::Validation(e.to_string()))?;
                let detail =
                    PayrollService::get_run(pool, ctx, args.organization_id, args.run_id).await?;
                Ok(json!(detail))
            }
            .await,
        ),
        "payroll_run_create" => Some(
            async {
                let args: CreateRunArgs = serde_json::from_value(arguments)
                    .map_err(|e| AppError::Validation(e.to_string()))?;
                let detail =
                    PayrollService::create_run(pool, ctx, args.organization_id, args.payload)
                        .await?;
                Ok(json!(detail))
            }
            .await,
        ),
        "payroll_run_approve" => Some(
            async {
                let args: RunIdArgs = serde_json::from_value(arguments)
                    .map_err(|e| AppError::Validation(e.to_string()))?;
                let detail =
                    PayrollService::approve_run(pool, ctx, args.organization_id, args.run_id)
                        .await?;
                Ok(json!(detail))
            }
            .await,
        ),
        "payroll_run_pay" => Some(
            async {
                let args: PayRunArgs = serde_json::from_value(arguments)
                    .map_err(|e| AppError::Validation(e.to_string()))?;
                let detail = PayrollService::pay_run(
                    pool,
                    ctx,
                    args.organization_id,
                    args.run_id,
                    args.payload,
                )
                .await?;
                Ok(json!(detail))
            }
            .await,
        ),
        "payroll_run_cancel" => Some(
            async {
                let args: RunIdArgs = serde_json::from_value(arguments)
                    .map_err(|e| AppError::Validation(e.to_string()))?;
                let detail =
                    PayrollService::cancel_run(pool, ctx, args.organization_id, args.run_id)
                        .await?;
                Ok(json!(detail))
            }
            .await,
        ),
        _ => None,
    }
}
