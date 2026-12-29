use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct Employee {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub employee_code: String,
    pub full_name: String,
    pub email: Option<String>,
    pub department: String,
    pub job_title: String,
    pub pay_frequency: String,
    pub currency_code: String,
    #[schema(value_type = String)]
    pub base_salary: Decimal,
    #[schema(value_type = String)]
    pub tax_rate_percent: Decimal,
    #[schema(value_type = String)]
    pub deduction_amount: Decimal,
    #[schema(value_type = String)]
    pub employer_tax_rate_percent: Decimal,
    pub expense_account_id: Option<Uuid>,
    pub status: String,
    pub hired_at: Option<NaiveDate>,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct PayrollRun {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub run_number: String,
    pub period_start: NaiveDate,
    pub period_end: NaiveDate,
    pub pay_date: NaiveDate,
    pub currency_code: String,
    pub status: String,
    #[schema(value_type = String)]
    pub total_gross: Decimal,
    #[schema(value_type = String)]
    pub total_employee_taxes: Decimal,
    #[schema(value_type = String)]
    pub total_deductions: Decimal,
    #[schema(value_type = String)]
    pub total_net: Decimal,
    #[schema(value_type = String)]
    pub total_employer_taxes: Decimal,
    pub expense_account_id: Option<Uuid>,
    pub payable_account_id: Option<Uuid>,
    pub tax_liability_account_id: Option<Uuid>,
    pub cash_account_id: Option<Uuid>,
    pub accrual_journal_entry_id: Option<Uuid>,
    pub payment_journal_entry_id: Option<Uuid>,
    pub notes: String,
    pub created_by: Option<Uuid>,
    pub approved_by: Option<Uuid>,
    pub approved_at: Option<DateTime<Utc>>,
    pub paid_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema)]
pub struct PayrollRunLine {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub organization_id: Uuid,
    pub payroll_run_id: Uuid,
    pub employee_id: Uuid,
    pub employee_code: String,
    pub employee_name: String,
    #[schema(value_type = String)]
    pub gross_pay: Decimal,
    #[schema(value_type = String)]
    pub bonus: Decimal,
    #[schema(value_type = String)]
    pub employee_tax: Decimal,
    #[schema(value_type = String)]
    pub other_deductions: Decimal,
    #[schema(value_type = String)]
    pub net_pay: Decimal,
    #[schema(value_type = String)]
    pub employer_tax: Decimal,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct PayrollRunDetail {
    #[serde(flatten)]
    pub run: PayrollRun,
    pub lines: Vec<PayrollRunLine>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CreateEmployeeRequest {
    pub employee_code: String,
    pub full_name: String,
    pub email: Option<String>,
    pub department: Option<String>,
    pub job_title: Option<String>,
    pub pay_frequency: Option<String>, // weekly | biweekly | semimonthly | monthly
    pub currency_code: Option<String>,
    #[schema(value_type = String)]
    pub base_salary: Decimal,
    #[schema(value_type = Option<String>)]
    pub tax_rate_percent: Option<Decimal>,
    #[schema(value_type = Option<String>)]
    pub deduction_amount: Option<Decimal>,
    #[schema(value_type = Option<String>)]
    pub employer_tax_rate_percent: Option<Decimal>,
    pub expense_account_id: Option<Uuid>,
    pub hired_at: Option<NaiveDate>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct UpdateEmployeeRequest {
    pub full_name: Option<String>,
    pub email: Option<String>,
    pub department: Option<String>,
    pub job_title: Option<String>,
    pub pay_frequency: Option<String>,
    #[schema(value_type = Option<String>)]
    pub base_salary: Option<Decimal>,
    #[schema(value_type = Option<String>)]
    pub tax_rate_percent: Option<Decimal>,
    #[schema(value_type = Option<String>)]
    pub deduction_amount: Option<Decimal>,
    #[schema(value_type = Option<String>)]
    pub employer_tax_rate_percent: Option<Decimal>,
    pub status: Option<String>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct PayrollLineOverrideInput {
    pub employee_id: Uuid,
    #[schema(value_type = Option<String>)]
    pub gross_pay: Option<Decimal>,
    #[schema(value_type = Option<String>)]
    pub bonus: Option<Decimal>,
    #[schema(value_type = Option<String>)]
    pub other_deductions: Option<Decimal>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CreatePayrollRunRequest {
    pub period_start: NaiveDate,
    pub period_end: NaiveDate,
    pub pay_date: NaiveDate,
    pub pay_frequency: Option<String>,
    pub notes: Option<String>,
    pub expense_account_id: Option<Uuid>,
    pub payable_account_id: Option<Uuid>,
    pub tax_liability_account_id: Option<Uuid>,
    pub employees: Option<Vec<PayrollLineOverrideInput>>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct PayPayrollRunRequest {
    pub cash_account_id: Option<Uuid>,
    pub payment_date: Option<NaiveDate>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct PayrollSummary {
    pub active_employees_count: i64,
    #[schema(value_type = String)]
    pub total_monthly_base_salary: Decimal,
    #[schema(value_type = String)]
    pub total_net_runs: Decimal,
    pub paid_runs_count: i64,
}
