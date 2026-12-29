use chrono::{Datelike, NaiveDate, Utc};
use rust_decimal::Decimal;
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::auth::password::hash_password;
use crate::common::context::{AuthContext, SourceInterface};
use crate::common::error::AppError;
use crate::config::AppConfig;
use crate::modules::{
    accounts_payable::{
        model::{BillLineInput, CreateBillRequest, CreateSupplierRequest, PayBillRequest},
        service::AccountsPayableService,
    },
    accounts_receivable::{
        model::{
            CreateCustomerRequest, CreateInvoiceRequest, InvoiceLineInput,
            RecordInvoicePaymentRequest,
        },
        service::AccountsReceivableService,
    },
    audit::{model::UpsertWorkpaperRequest, service::AuditService},
    automation_compliance::{
        model::{
            CreatePortalTokenRequest, CreateScheduledReportRequest, CreateWorkflowRuleRequest,
        },
        service::AutomationComplianceService,
    },
    banking::{
        model::{
            BankTransactionInput, CreateBankAccountRequest, CreateBankRuleRequest,
            ImportBankTransactionsRequest, StartReconciliationRequest,
        },
        service::BankingService,
    },
    budgets::{
        model::{BudgetLineInput, CreateBudgetRequest},
        service::BudgetsService,
    },
    commercial::{
        model::{
            ApplyCreditNoteRequest, CreateCreditNoteRequest, CreateDebitNoteRequest,
            CreatePurchaseOrderRequest, CreateQuoteRequest, CreditNoteLineInput,
            DebitNoteLineInput, PurchaseOrderLineInput, QuoteLineInput,
        },
        service::CommercialService,
    },
    controls::{
        model::{CreateReportingTagRequest, CreateTagValueInput},
        service::ControlsService,
    },
    currencies::{
        model::{RevalueCurrencyRequest, SetExchangeRateRequest},
        service::CurrencyService,
    },
    documents::service::DocumentsService,
    fixed_assets::{
        model::{RegisterFixedAssetRequest, RunDepreciationRequest},
        service::FixedAssetsService,
    },
    integrations::{model::ConnectIntegrationRequest, service::IntegrationService},
    inventory::{
        model::{CreateInventoryItemRequest, RecordStockMovementRequest},
        service::InventoryService,
    },
    journal_entries::{
        model::{CreateJournalRequest, JournalLineInput, ReverseJournalRequest},
        service::JournalService,
    },
    operations::{
        model::{
            AdjustmentLineInput, CreateExpenseClaimRequest, CreateInventoryAdjustmentRequest,
            CreatePriceListRequest, ExpenseClaimLineInput,
        },
        service::OperationsService,
    },
    organizations::{model::CreateOrganizationRequest, service::OrganizationService},
    payroll::{
        model::{CreateEmployeeRequest, CreatePayrollRunRequest, PayPayrollRunRequest},
        service::PayrollService,
    },
    projects_orders::{
        model::{
            CollectRetainerRequest, CreateDeliveryChallanRequest, CreateProjectRequest,
            CreateRetainerRequest, CreateSalesOrderRequest, DeliveryChallanLineInput,
            LogTimeEntryRequest, SalesOrderLineInput,
        },
        service::ProjectsOrdersService,
    },
    recurring::{
        model::{
            CreateRecurringJournalRequest, CreateRecurringTemplateRequest,
            RecurringJournalLineInput, RecurringTemplateLine,
        },
        service::RecurringService,
    },
    taxation::{model::GenerateTaxReturnRequest, service::TaxationService},
    vouchers::{model::CreatePaymentVoucherRequest, service::VouchersService},
};

pub const DEMO_TENANT_SLUG: &str = "demo-sandbox";
pub const DEMO_TENANT_NAME: &str = "Demo Sandbox";
pub const DEMO_ORG_CODE: &str = "DEMO-CO";
pub const DEMO_USER_EMAIL: &str = "demo@ledgerai.io";
pub const DEMO_USER_PASSWORD: &str = "DemoPass123!";
const ORG_ADMIN_ROLE_ID: &str = "00000000-0000-0000-0000-000000000002";

pub struct DemoCompanyService;

impl DemoCompanyService {
    /// Assigns a user inside an open DB transaction to the shared Demo Sandbox tenant.
    pub async fn assign_user_to_demo_tenant_tx(
        tx: &mut Transaction<'_, Postgres>,
        user_id: Uuid,
    ) -> Result<(), AppError> {
        let role_id = Uuid::parse_str(ORG_ADMIN_ROLE_ID)
            .map_err(|e| AppError::Internal(format!("Invalid role UUID: {}", e)))?;

        sqlx::query(
            r#"
            INSERT INTO tenant_users (tenant_id, user_id, role_id, status)
            SELECT t.id, $1, $2, 'active'
            FROM tenants t
            WHERE t.slug = $3 AND t.status = 'active'
            ON CONFLICT (tenant_id, user_id) DO NOTHING
            "#,
        )
        .bind(user_id)
        .bind(role_id)
        .bind(DEMO_TENANT_SLUG)
        .execute(&mut **tx)
        .await?;

        Ok(())
    }

    /// Assigns every existing active user in the database to the shared Demo Sandbox tenant.
    pub async fn assign_all_users(pool: &PgPool) -> Result<(), AppError> {
        let role_id = Uuid::parse_str(ORG_ADMIN_ROLE_ID)
            .map_err(|e| AppError::Internal(format!("Invalid role UUID: {}", e)))?;

        sqlx::query(
            r#"
            INSERT INTO tenant_users (tenant_id, user_id, role_id, status)
            SELECT t.id, u.id, $1, 'active'
            FROM tenants t
            CROSS JOIN users u
            WHERE t.slug = $2
              AND t.status = 'active'
              AND u.is_active = TRUE
            ON CONFLICT (tenant_id, user_id) DO NOTHING
            "#,
        )
        .bind(role_id)
        .bind(DEMO_TENANT_SLUG)
        .execute(pool)
        .await?;

        Ok(())
    }

    /// Ensures the shared Demo Sandbox workspace, Demo Company (`DEMO-CO`), all-user
    /// assignments, and full-platform exploration data across every module exist idempotently.
    pub async fn ensure_seeded(pool: &PgPool, config: &AppConfig) -> Result<Uuid, AppError> {
        let role_id = Uuid::parse_str(ORG_ADMIN_ROLE_ID)
            .map_err(|e| AppError::Internal(format!("Invalid role UUID: {}", e)))?;

        let tenant_id: Uuid =
            match sqlx::query_scalar("SELECT id FROM tenants WHERE slug = $1 LIMIT 1")
                .bind(DEMO_TENANT_SLUG)
                .fetch_optional(pool)
                .await?
            {
                Some(id) => id,
                None => {
                    sqlx::query_scalar(
                        r#"
                        INSERT INTO tenants (name, slug, status, plan)
                        VALUES ($1, $2, 'active', 'standard')
                        ON CONFLICT (slug) DO UPDATE SET name = EXCLUDED.name
                        RETURNING id
                        "#,
                    )
                    .bind(DEMO_TENANT_NAME)
                    .bind(DEMO_TENANT_SLUG)
                    .fetch_one(pool)
                    .await?
                }
            };

        let demo_user_id: Uuid = match sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
            .bind(DEMO_USER_EMAIL)
            .fetch_optional(pool)
            .await?
        {
            Some(id) => id,
            None => {
                let password_hash = hash_password(DEMO_USER_PASSWORD)?;
                sqlx::query_scalar(
                    r#"
                    INSERT INTO users (email, password_hash, full_name)
                    VALUES ($1, $2, 'Demo Explorer')
                    ON CONFLICT (email) DO UPDATE SET email = EXCLUDED.email
                    RETURNING id
                    "#,
                )
                .bind(DEMO_USER_EMAIL)
                .bind(&password_hash)
                .fetch_one(pool)
                .await?
            }
        };

        Self::assign_all_users(pool).await?;

        sqlx::query(
            r#"
            INSERT INTO tenant_users (tenant_id, user_id, role_id, status)
            VALUES ($1, $2, $3, 'active')
            ON CONFLICT (tenant_id, user_id) DO NOTHING
            "#,
        )
        .bind(tenant_id)
        .bind(demo_user_id)
        .bind(role_id)
        .execute(pool)
        .await?;

        let ctx = AuthContext {
            user_id: demo_user_id,
            tenant_id,
            email: DEMO_USER_EMAIL.to_string(),
            is_super_admin: false,
            source_interface: SourceInterface::RestApi,
            mcp_token_id: None,
            mcp_client_name: None,
            token_scopes: None,
            allowed_organization_ids: None,
            ip_address: None,
            request_id: None,
        };

        let existing_org_id: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM organizations WHERE tenant_id = $1 AND code = $2 LIMIT 1",
        )
        .bind(tenant_id)
        .bind(DEMO_ORG_CODE)
        .fetch_optional(pool)
        .await?;

        let year = Utc::now().year();

        let org_id = match existing_org_id {
            Some(id) => id,
            None => {
                let detail = OrganizationService::create(
                    pool,
                    &ctx,
                    CreateOrganizationRequest {
                        name: "Global Commerce Demo Company".to_string(),
                        code: DEMO_ORG_CODE.to_string(),
                        legal_name: "Global Commerce Demo Corp.".to_string(),
                        tax_id: Some("US-88-DEMO2026".to_string()),
                        country_code: "US".to_string(),
                        functional_currency: "USD".to_string(),
                        default_language: Some("en".to_string()),
                        timezone: Some("America/New_York".to_string()),
                        fiscal_year_start_month: Some(1),
                        accounting_basis: Some("accrual".to_string()),
                        accounting_framework: Some("us_gaap".to_string()),
                        coa_template: Some("us_gaap_standard".to_string()),
                        generate_fiscal_year: Some(year),
                    },
                )
                .await?;
                detail.organization.id
            }
        };

        seed_demo_company_modules(pool, config, &ctx, org_id, year).await?;
        Ok(org_id)
    }
}

async fn org_row_count(pool: &PgPool, table: &str, org_id: Uuid) -> Result<i64, AppError> {
    let sql = format!("SELECT COUNT(*) FROM {} WHERE organization_id = $1", table);
    let count: i64 = sqlx::query_scalar(&sql)
        .bind(org_id)
        .fetch_one(pool)
        .await?;
    Ok(count)
}

async fn acct_id(pool: &PgPool, org_id: Uuid, code: &str) -> Result<Uuid, AppError> {
    sqlx::query_scalar(
        "SELECT id FROM chart_of_accounts WHERE organization_id = $1 AND code = $2 LIMIT 1",
    )
    .bind(org_id)
    .bind(code)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::Internal(format!("Missing seeded COA account code '{}'", code)))
}

async fn seed_demo_company_modules(
    pool: &PgPool,
    config: &AppConfig,
    ctx: &AuthContext,
    org_id: Uuid,
    year: i32,
) -> Result<(), AppError> {
    let cash = acct_id(pool, org_id, "1010").await?;
    let ar = acct_id(pool, org_id, "1100").await?;
    let stock = acct_id(pool, org_id, "3010").await?;
    let prod_rev = acct_id(pool, org_id, "4010").await?;
    let svc_rev = acct_id(pool, org_id, "4020").await?;
    let rent = acct_id(pool, org_id, "6020").await?;
    let cloud = acct_id(pool, org_id, "6030").await?;
    let legal = acct_id(pool, org_id, "6040").await?;
    let fee_acct = acct_id(pool, org_id, "6900").await?;

    // 1. Multi-Currency Exchange Rates
    if org_row_count(pool, "exchange_rates", org_id).await? == 0 {
        for (from, to, rate) in [
            ("EUR", "USD", Decimal::new(10850, 4)),
            ("GBP", "USD", Decimal::new(12700, 4)),
            ("INR", "USD", Decimal::new(118, 4)),
            ("AED", "USD", Decimal::new(2723, 4)),
            ("JPY", "USD", Decimal::new(64, 4)),
        ] {
            CurrencyService::set_exchange_rate(
                pool,
                ctx,
                org_id,
                SetExchangeRateRequest {
                    from_currency: from.to_string(),
                    to_currency: to.to_string(),
                    rate,
                    effective_date: NaiveDate::from_ymd_opt(year, 1, 1).unwrap(),
                    rate_type: Some("monthly".to_string()),
                    source: Some("demo_ecb_feed".to_string()),
                },
            )
            .await?;
        }
    }

    // 2. Core Journals (Capital, Rent, Cloud, Reversal Sample, Draft)
    if org_row_count(pool, "journal_entries", org_id).await? == 0 {
        let je_cap = JournalService::create(
            pool,
            ctx,
            org_id,
            CreateJournalRequest {
                transaction_date: NaiveDate::from_ymd_opt(year, 1, 5).unwrap(),
                posting_date: Some(NaiveDate::from_ymd_opt(year, 1, 5).unwrap()),
                period_id: None,
                currency_code: Some("USD".to_string()),
                exchange_rate: None,
                reference_number: Some("DEMO-CAP-01".to_string()),
                description: "Opening Paid-In Common Stock Capital".to_string(),
                lines: vec![
                    JournalLineInput {
                        account_id: cash,
                        description: Some("Capital deposit to Demo Operating Bank".to_string()),
                        debit_amount: Decimal::new(25000000, 2),
                        credit_amount: Decimal::ZERO,
                    },
                    JournalLineInput {
                        account_id: stock,
                        description: Some("Common shares issued".to_string()),
                        debit_amount: Decimal::ZERO,
                        credit_amount: Decimal::new(25000000, 2),
                    },
                ],
            },
        )
        .await?;
        JournalService::approve(pool, ctx, org_id, je_cap.entry.id).await?;
        JournalService::post(pool, ctx, org_id, je_cap.entry.id).await?;

        let je_rent = JournalService::create(
            pool,
            ctx,
            org_id,
            CreateJournalRequest {
                transaction_date: NaiveDate::from_ymd_opt(year, 12, 2).unwrap(),
                posting_date: Some(NaiveDate::from_ymd_opt(year, 12, 2).unwrap()),
                period_id: None,
                currency_code: Some("USD".to_string()),
                exchange_rate: None,
                reference_number: Some("DEMO-RENT-12".to_string()),
                description: "HQ Office Lease & Facilities Expense".to_string(),
                lines: vec![
                    JournalLineInput {
                        account_id: rent,
                        description: Some("Monthly HQ office lease".to_string()),
                        debit_amount: Decimal::new(360000, 2),
                        credit_amount: Decimal::ZERO,
                    },
                    JournalLineInput {
                        account_id: cash,
                        description: Some("Bank payment for HQ lease".to_string()),
                        debit_amount: Decimal::ZERO,
                        credit_amount: Decimal::new(360000, 2),
                    },
                ],
            },
        )
        .await?;
        JournalService::approve(pool, ctx, org_id, je_rent.entry.id).await?;
        JournalService::post(pool, ctx, org_id, je_rent.entry.id).await?;

        // Reversed entry example for audit trail transparency
        let je_err = JournalService::create(
            pool,
            ctx,
            org_id,
            CreateJournalRequest {
                transaction_date: NaiveDate::from_ymd_opt(year, 12, 11).unwrap(),
                posting_date: Some(NaiveDate::from_ymd_opt(year, 12, 11).unwrap()),
                period_id: None,
                currency_code: Some("USD".to_string()),
                exchange_rate: None,
                reference_number: Some("DEMO-ERR-DUP".to_string()),
                description: "Duplicate Cloud Fee Entry (Reversed)".to_string(),
                lines: vec![
                    JournalLineInput {
                        account_id: cloud,
                        description: Some("Accidental duplicate accrual".to_string()),
                        debit_amount: Decimal::new(45000, 2),
                        credit_amount: Decimal::ZERO,
                    },
                    JournalLineInput {
                        account_id: cash,
                        description: Some("Duplicate disbursement".to_string()),
                        debit_amount: Decimal::ZERO,
                        credit_amount: Decimal::new(45000, 2),
                    },
                ],
            },
        )
        .await?;
        JournalService::approve(pool, ctx, org_id, je_err.entry.id).await?;
        JournalService::post(pool, ctx, org_id, je_err.entry.id).await?;
        JournalService::reverse(
            pool,
            ctx,
            org_id,
            je_err.entry.id,
            ReverseJournalRequest {
                reversal_date: Some(NaiveDate::from_ymd_opt(year, 12, 12).unwrap()),
                reason: Some("Duplicate entry corrected by reversal".to_string()),
            },
        )
        .await?;

        // Unposted Draft journal ready to inspect / submit / post
        JournalService::create(
            pool,
            ctx,
            org_id,
            CreateJournalRequest {
                transaction_date: NaiveDate::from_ymd_opt(year, 12, 20).unwrap(),
                posting_date: Some(NaiveDate::from_ymd_opt(year, 12, 20).unwrap()),
                period_id: None,
                currency_code: Some("USD".to_string()),
                exchange_rate: None,
                reference_number: Some("DEMO-ACCR-01".to_string()),
                description: "Draft Year-End Consulting Revenue Accrual".to_string(),
                lines: vec![
                    JournalLineInput {
                        account_id: ar,
                        description: Some("Unbilled enterprise advisory accrued".to_string()),
                        debit_amount: Decimal::new(650000, 2),
                        credit_amount: Decimal::ZERO,
                    },
                    JournalLineInput {
                        account_id: svc_rev,
                        description: Some("Consulting services revenue accrual".to_string()),
                        debit_amount: Decimal::ZERO,
                        credit_amount: Decimal::new(650000, 2),
                    },
                ],
            },
        )
        .await?;
    }

    // 3. Customers & Invoices
    if org_row_count(pool, "customers", org_id).await? == 0 {
        let c1 = AccountsReceivableService::create_customer(
            pool,
            ctx,
            org_id,
            CreateCustomerRequest {
                code: "DEMO-C1".to_string(),
                name: "Horizon Enterprise Holdings".to_string(),
                legal_name: Some("Horizon Enterprise Holdings Inc.".to_string()),
                email: Some("billing@horizonenterprise.io".to_string()),
                phone: Some("+1-415-555-0140".to_string()),
                tax_id: Some("US-91-442190".to_string()),
                billing_address: Some("500 Market St, San Francisco, CA".to_string()),
                currency_code: Some("USD".to_string()),
                payment_terms_days: Some(30),
                receivable_account_id: None,
                notes: Some("Flagship enterprise customer".to_string()),
            },
        )
        .await?;

        let c2 = AccountsReceivableService::create_customer(
            pool,
            ctx,
            org_id,
            CreateCustomerRequest {
                code: "DEMO-C2".to_string(),
                name: "EuroTech Retail GmbH".to_string(),
                legal_name: Some("EuroTech Retail GmbH".to_string()),
                email: Some("ap@eurotech.de".to_string()),
                phone: None,
                tax_id: Some("DE-VAT-881234".to_string()),
                billing_address: Some("Friedrichstr. 100, Berlin".to_string()),
                currency_code: Some("EUR".to_string()),
                payment_terms_days: Some(15),
                receivable_account_id: None,
                notes: None,
            },
        )
        .await?;

        let inv1 = AccountsReceivableService::create_invoice(
            pool,
            ctx,
            org_id,
            CreateInvoiceRequest {
                customer_id: c1.id,
                issue_date: NaiveDate::from_ymd_opt(year, 12, 8).unwrap(),
                due_date: Some(NaiveDate::from_ymd_opt(year + 1, 1, 7).unwrap()),
                currency_code: Some("USD".to_string()),
                exchange_rate: None,
                reference_number: Some("PO-HOR-1001".to_string()),
                notes: Some("Annual Enterprise Cloud Platform & Onboarding".to_string()),
                receivable_account_id: None,
                lines: vec![
                    InvoiceLineInput {
                        description: "Enterprise Platform Subscription (Annual)".to_string(),
                        quantity: Decimal::ONE,
                        unit_price: Decimal::new(800000, 2),
                        tax_rate: Decimal::new(5, 0),
                        tax_code_id: None,
                        inventory_item_id: None,
                        revenue_account_id: prod_rev,
                    },
                    InvoiceLineInput {
                        description: "Architecture Advisory Services".to_string(),
                        quantity: Decimal::new(10, 0),
                        unit_price: Decimal::new(20000, 2),
                        tax_rate: Decimal::ZERO,
                        tax_code_id: None,
                        inventory_item_id: None,
                        revenue_account_id: svc_rev,
                    },
                ],
            },
        )
        .await?;
        AccountsReceivableService::approve_invoice(pool, ctx, org_id, inv1.invoice.id).await?;
        AccountsReceivableService::send_invoice(pool, ctx, org_id, inv1.invoice.id).await?;
        AccountsReceivableService::record_payment(
            pool,
            ctx,
            org_id,
            inv1.invoice.id,
            RecordInvoicePaymentRequest {
                payment_date: NaiveDate::from_ymd_opt(year, 12, 18).unwrap(),
                amount: Decimal::new(500000, 2),
                cash_account_id: None,
                exchange_rate: None,
                payment_method: Some("bank_transfer".to_string()),
                reference: Some("WIRE-DEMO-5000".to_string()),
                notes: Some("Initial milestone wire received".to_string()),
            },
        )
        .await?;

        AccountsReceivableService::create_invoice(
            pool,
            ctx,
            org_id,
            CreateInvoiceRequest {
                customer_id: c2.id,
                issue_date: NaiveDate::from_ymd_opt(year, 12, 22).unwrap(),
                due_date: Some(NaiveDate::from_ymd_opt(year + 1, 1, 6).unwrap()),
                currency_code: Some("EUR".to_string()),
                exchange_rate: None,
                reference_number: Some("EU-RFP-22".to_string()),
                notes: Some("Draft EUR invoice ready to approve and send".to_string()),
                receivable_account_id: None,
                lines: vec![InvoiceLineInput {
                    description: "Multi-Entity Compliance Advisory".to_string(),
                    quantity: Decimal::ONE,
                    unit_price: Decimal::new(450000, 2),
                    tax_rate: Decimal::new(19, 0),
                    tax_code_id: None,
                    inventory_item_id: None,
                    revenue_account_id: svc_rev,
                }],
            },
        )
        .await?;
    }

    // 4. Suppliers & Bills
    if org_row_count(pool, "suppliers", org_id).await? == 0 {
        let s1 = AccountsPayableService::create_supplier(
            pool,
            ctx,
            org_id,
            CreateSupplierRequest {
                code: "DEMO-S1".to_string(),
                name: "Stratosphere Cloud Infrastructure".to_string(),
                legal_name: Some("Stratosphere Cloud Inc.".to_string()),
                email: Some("billing@stratospherecloud.com".to_string()),
                phone: None,
                tax_id: Some("US-EIN-551920".to_string()),
                billing_address: Some("Seattle, WA".to_string()),
                currency_code: Some("USD".to_string()),
                payment_terms_days: Some(15),
                payable_account_id: None,
                default_expense_account_id: Some(cloud),
                notes: Some("Primary cloud hosting vendor".to_string()),
            },
        )
        .await?;

        let s2 = AccountsPayableService::create_supplier(
            pool,
            ctx,
            org_id,
            CreateSupplierRequest {
                code: "DEMO-S2".to_string(),
                name: "Meridian Corporate Counsel LLP".to_string(),
                legal_name: Some("Meridian Corporate Counsel LLP".to_string()),
                email: Some("accounts@meridiancounsel.com".to_string()),
                phone: None,
                tax_id: Some("US-EIN-772819".to_string()),
                billing_address: Some("New York, NY".to_string()),
                currency_code: Some("USD".to_string()),
                payment_terms_days: Some(30),
                payable_account_id: None,
                default_expense_account_id: Some(legal),
                notes: None,
            },
        )
        .await?;

        let bill1 = AccountsPayableService::create_bill(
            pool,
            ctx,
            org_id,
            CreateBillRequest {
                supplier_id: s1.id,
                supplier_invoice_number: Some("SC-2026-881".to_string()),
                issue_date: NaiveDate::from_ymd_opt(year, 12, 5).unwrap(),
                due_date: Some(NaiveDate::from_ymd_opt(year, 12, 20).unwrap()),
                currency_code: Some("USD".to_string()),
                exchange_rate: None,
                notes: Some("Production PostgreSQL & compute cluster".to_string()),
                payable_account_id: None,
                lines: vec![BillLineInput {
                    description: "Monthly Production Hosting & Storage".to_string(),
                    quantity: Decimal::ONE,
                    unit_price: Decimal::new(180000, 2),
                    tax_rate: Decimal::ZERO,
                    tax_code_id: None,
                    inventory_item_id: None,
                    expense_account_id: cloud,
                }],
            },
        )
        .await?;
        AccountsPayableService::approve_bill(pool, ctx, org_id, bill1.bill.id).await?;
        AccountsPayableService::pay_bill(
            pool,
            ctx,
            org_id,
            bill1.bill.id,
            PayBillRequest {
                payment_date: NaiveDate::from_ymd_opt(year, 12, 19).unwrap(),
                amount: Decimal::new(180000, 2),
                cash_account_id: None,
                exchange_rate: None,
                payment_method: Some("bank_transfer".to_string()),
                reference: Some("ACH-DEMO-1800".to_string()),
                notes: Some("Paid in full".to_string()),
            },
        )
        .await?;

        let bill2 = AccountsPayableService::create_bill(
            pool,
            ctx,
            org_id,
            CreateBillRequest {
                supplier_id: s2.id,
                supplier_invoice_number: Some("MER-402".to_string()),
                issue_date: NaiveDate::from_ymd_opt(year, 12, 15).unwrap(),
                due_date: Some(NaiveDate::from_ymd_opt(year + 1, 1, 14).unwrap()),
                currency_code: Some("USD".to_string()),
                exchange_rate: None,
                notes: Some("Open approved vendor bill ready to pay".to_string()),
                payable_account_id: None,
                lines: vec![BillLineInput {
                    description: "Annual Corporate Compliance & Audit Retainer".to_string(),
                    quantity: Decimal::ONE,
                    unit_price: Decimal::new(320000, 2),
                    tax_rate: Decimal::new(5, 0),
                    tax_code_id: None,
                    inventory_item_id: None,
                    expense_account_id: legal,
                }],
            },
        )
        .await?;
        AccountsPayableService::approve_bill(pool, ctx, org_id, bill2.bill.id).await?;
    }

    let first_customer_id: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM customers WHERE organization_id = $1 AND is_active = TRUE ORDER BY created_at ASC LIMIT 1",
    )
    .bind(org_id)
    .fetch_optional(pool)
    .await?;
    let first_supplier_id: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM suppliers WHERE organization_id = $1 AND is_active = TRUE ORDER BY created_at ASC LIMIT 1",
    )
    .bind(org_id)
    .fetch_optional(pool)
    .await?;

    // 5. Foreign Currency Revaluation (Multi-Currency Module)
    if org_row_count(pool, "currency_revaluations", org_id).await? == 0 {
        // Ensure there is an open EUR invoice before revaluing EUR -> USD
        let eur_open: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM invoices WHERE organization_id = $1 AND currency_code = 'EUR' AND status IN ('approved', 'sent', 'partially_paid')",
        )
        .bind(org_id)
        .fetch_one(pool)
        .await?;
        if eur_open == 0 {
            if let Some(cid) = first_customer_id {
                let inv_eur = AccountsReceivableService::create_invoice(
                    pool,
                    ctx,
                    org_id,
                    CreateInvoiceRequest {
                        customer_id: cid,
                        issue_date: NaiveDate::from_ymd_opt(year, 12, 10).unwrap(),
                        due_date: Some(NaiveDate::from_ymd_opt(year + 1, 1, 10).unwrap()),
                        currency_code: Some("EUR".to_string()),
                        exchange_rate: None,
                        reference_number: Some("EUR-FX-SAMPLE".to_string()),
                        notes: Some("Sample EUR receivable for FX revaluation".to_string()),
                        receivable_account_id: None,
                        lines: vec![InvoiceLineInput {
                            description: "European Advisory Milestone".to_string(),
                            quantity: Decimal::ONE,
                            unit_price: Decimal::new(200000, 2),
                            tax_rate: Decimal::ZERO,
                            tax_code_id: None,
                            inventory_item_id: None,
                            revenue_account_id: svc_rev,
                        }],
                    },
                )
                .await?;
                AccountsReceivableService::approve_invoice(pool, ctx, org_id, inv_eur.invoice.id)
                    .await?;
            }
        }
        let _ = CurrencyService::revalue(
            pool,
            ctx,
            org_id,
            RevalueCurrencyRequest {
                foreign_currency: "EUR".to_string(),
                revaluation_date: NaiveDate::from_ymd_opt(year, 12, 27).unwrap(),
                closing_rate: Some(Decimal::new(11020, 4)),
            },
        )
        .await?;
    }

    // 6. Quotes, Purchase Orders, Credit Notes & Debit Notes
    if org_row_count(pool, "quotes", org_id).await? == 0 {
        if let Some(cid) = first_customer_id {
            let q = CommercialService::create_quote(
                pool,
                ctx,
                org_id,
                CreateQuoteRequest {
                    customer_id: cid,
                    reference_number: Some("RFP-DEMO-Q1".to_string()),
                    issue_date: NaiveDate::from_ymd_opt(year, 12, 12).unwrap(),
                    expiry_date: Some(NaiveDate::from_ymd_opt(year + 1, 1, 31).unwrap()),
                    currency_code: Some("USD".to_string()),
                    exchange_rate: None,
                    notes: Some("Phase 2 analytics expansion quote".to_string()),
                    lines: vec![QuoteLineInput {
                        description: "AI Analytics Add-on Module".to_string(),
                        quantity: Decimal::ONE,
                        unit_price: Decimal::new(600000, 2),
                        tax_rate: Decimal::new(5, 0),
                        tax_code_id: None,
                        revenue_account_id: prod_rev,
                        inventory_item_id: None,
                    }],
                },
            )
            .await?;
            CommercialService::transition_quote(pool, ctx, org_id, q.quote.id, "send").await?;
        }
    }

    if org_row_count(pool, "purchase_orders", org_id).await? == 0 {
        if let Some(sid) = first_supplier_id {
            let po = CommercialService::create_purchase_order(
                pool,
                ctx,
                org_id,
                CreatePurchaseOrderRequest {
                    supplier_id: sid,
                    reference_number: Some("PO-DEMO-CLOUD-02".to_string()),
                    issue_date: NaiveDate::from_ymd_opt(year, 12, 14).unwrap(),
                    expected_date: Some(NaiveDate::from_ymd_opt(year, 12, 30).unwrap()),
                    currency_code: Some("USD".to_string()),
                    exchange_rate: None,
                    notes: Some("GPU cluster capacity expansion".to_string()),
                    lines: vec![PurchaseOrderLineInput {
                        description: "Reserved Compute Nodes (3 months)".to_string(),
                        quantity: Decimal::new(3, 0),
                        unit_price: Decimal::new(150000, 2),
                        tax_rate: Decimal::ZERO,
                        tax_code_id: None,
                        expense_account_id: cloud,
                        inventory_item_id: None,
                    }],
                },
            )
            .await?;
            CommercialService::approve_purchase_order(pool, ctx, org_id, po.purchase_order.id)
                .await?;
        }
    }

    if org_row_count(pool, "credit_notes", org_id).await? == 0 {
        if let Some(cid) = first_customer_id {
            let cn = CommercialService::create_credit_note(
                pool,
                ctx,
                org_id,
                CreateCreditNoteRequest {
                    credit_type: "sales_credit".to_string(),
                    customer_id: Some(cid),
                    supplier_id: None,
                    invoice_id: None,
                    bill_id: None,
                    reference_number: Some("CN-DEMO-REBATE".to_string()),
                    issue_date: NaiveDate::from_ymd_opt(year, 12, 18).unwrap(),
                    currency_code: Some("USD".to_string()),
                    exchange_rate: None,
                    reason: Some("Enterprise annual volume tier rebate".to_string()),
                    control_account_id: None,
                    lines: vec![CreditNoteLineInput {
                        description: "Volume tier service rebate allowance".to_string(),
                        quantity: Decimal::ONE,
                        unit_price: Decimal::new(50000, 2),
                        tax_rate: Decimal::ZERO,
                        tax_code_id: None,
                        account_id: prod_rev,
                    }],
                },
            )
            .await?;
            let cn_app =
                CommercialService::approve_credit_note(pool, ctx, org_id, cn.credit_note.id)
                    .await?;
            if let Some(open_inv_id) = sqlx::query_scalar::<_, Uuid>(
                "SELECT id FROM invoices WHERE organization_id = $1 AND customer_id = $2 AND status IN ('approved', 'sent', 'partially_paid') AND (total_amount - amount_paid) >= 500 ORDER BY issue_date ASC LIMIT 1",
            )
            .bind(org_id)
            .bind(cid)
            .fetch_optional(pool)
            .await?
            {
                CommercialService::apply_credit_note(
                    pool,
                    ctx,
                    org_id,
                    cn_app.credit_note.id,
                    ApplyCreditNoteRequest {
                        target_id: open_inv_id,
                        amount: Decimal::new(50000, 2),
                        applied_date: Some(NaiveDate::from_ymd_opt(year, 12, 19).unwrap()),
                    },
                )
                .await?;
            }
        }
    }

    if org_row_count(pool, "debit_notes", org_id).await? == 0 {
        if let Some(sid) = first_supplier_id {
            let dn = CommercialService::create_debit_note(
                pool,
                ctx,
                org_id,
                CreateDebitNoteRequest {
                    debit_type: "vendor_debit".to_string(),
                    customer_id: None,
                    supplier_id: Some(sid),
                    invoice_id: None,
                    bill_id: None,
                    reference_number: Some("DN-DEMO-RMA".to_string()),
                    issue_date: NaiveDate::from_ymd_opt(year, 12, 18).unwrap(),
                    currency_code: Some("USD".to_string()),
                    exchange_rate: None,
                    reason: Some("Cloud reserve capacity adjustment debit note".to_string()),
                    control_account_id: None,
                    lines: vec![DebitNoteLineInput {
                        description: "Unused cluster capacity credit adjustment".to_string(),
                        quantity: Decimal::ONE,
                        unit_price: Decimal::new(25000, 2),
                        tax_rate: Decimal::ZERO,
                        tax_code_id: None,
                        account_id: cloud,
                    }],
                },
            )
            .await?;
            CommercialService::approve_debit_note(pool, ctx, org_id, dn.debit_note.id).await?;
        }
    }

    // Standalone Receipt & Payment Vouchers (in addition to invoice/bill settlement payments)
    let standalone_vouchers: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM payments WHERE organization_id = $1 AND offset_account_id IS NOT NULL",
    )
    .bind(org_id)
    .fetch_one(pool)
    .await?;
    if standalone_vouchers == 0 {
        VouchersService::create_payment_voucher(
            pool,
            ctx,
            org_id,
            CreatePaymentVoucherRequest {
                payment_type: "customer_receipt".to_string(),
                payment_date: NaiveDate::from_ymd_opt(year, 12, 19).unwrap(),
                amount: Decimal::new(45000, 2),
                currency_code: Some("USD".to_string()),
                exchange_rate: None,
                cash_account_id: Some(cash),
                invoice_id: None,
                bill_id: None,
                customer_id: None,
                supplier_id: None,
                offset_account_id: Some(svc_rev),
                payment_method: Some("bank_transfer".to_string()),
                reference: Some("RCP-DEMO-01".to_string()),
                notes: Some("Workshop training receipt voucher".to_string()),
            },
        )
        .await?;

        VouchersService::create_payment_voucher(
            pool,
            ctx,
            org_id,
            CreatePaymentVoucherRequest {
                payment_type: "supplier_payment".to_string(),
                payment_date: NaiveDate::from_ymd_opt(year, 12, 19).unwrap(),
                amount: Decimal::new(12000, 2),
                currency_code: Some("USD".to_string()),
                exchange_rate: None,
                cash_account_id: Some(cash),
                invoice_id: None,
                bill_id: None,
                customer_id: None,
                supplier_id: None,
                offset_account_id: Some(cloud),
                payment_method: Some("card".to_string()),
                reference: Some("PAY-DEMO-01".to_string()),
                notes: Some("Direct SSL certificate payment voucher".to_string()),
            },
        )
        .await?;
    }

    // 7. Bank Account, Transactions, Reconciliation & Bank Rule
    if org_row_count(pool, "bank_accounts", org_id).await? == 0 {
        let checking = BankingService::create_bank_account(
            pool,
            ctx,
            org_id,
            CreateBankAccountRequest {
                account_name: "Demo Operating Checking".to_string(),
                account_code: "DEMO-CHK-USD".to_string(),
                bank_name: "Mercury Commercial Bank".to_string(),
                account_number_last4: Some("4820".to_string()),
                currency_code: Some("USD".to_string()),
                gl_account_id: Some(cash),
                opening_balance: Some(Decimal::ZERO),
            },
        )
        .await?;

        BankingService::import_transactions(
            pool,
            ctx,
            org_id,
            checking.id,
            ImportBankTransactionsRequest {
                transactions: Some(vec![
                    BankTransactionInput {
                        transaction_date: NaiveDate::from_ymd_opt(year, 12, 18).unwrap(),
                        description: "Horizon Enterprise Wire Receipt".to_string(),
                        amount: Decimal::new(500000, 2),
                        reference: Some("WIRE-DEMO-5000".to_string()),
                        external_id: Some("demo-stmt-01".to_string()),
                    },
                    BankTransactionInput {
                        transaction_date: NaiveDate::from_ymd_opt(year, 12, 19).unwrap(),
                        description: "Stratosphere Cloud Hosting ACH".to_string(),
                        amount: Decimal::new(-180000, 2),
                        reference: Some("ACH-DEMO-1800".to_string()),
                        external_id: Some("demo-stmt-02".to_string()),
                    },
                    BankTransactionInput {
                        transaction_date: NaiveDate::from_ymd_opt(year, 12, 24).unwrap(),
                        description: "Monthly Service Charge Fee".to_string(),
                        amount: Decimal::new(-2500, 2),
                        reference: Some("FEE-DEMO-25".to_string()),
                        external_id: Some("demo-stmt-03".to_string()),
                    },
                ]),
                csv_content: None,
            },
        )
        .await?;

        let recon = BankingService::start_reconciliation(
            pool,
            ctx,
            org_id,
            StartReconciliationRequest {
                bank_account_id: checking.id,
                statement_start_date: NaiveDate::from_ymd_opt(year, 12, 1).unwrap(),
                statement_end_date: NaiveDate::from_ymd_opt(year, 12, 31).unwrap(),
                statement_ending_balance: Decimal::new(317500, 2),
                opening_balance: Some(Decimal::ZERO),
                notes: Some("December reconciliation workspace".to_string()),
            },
        )
        .await?;
        BankingService::auto_match(pool, ctx, org_id, recon.reconciliation.id).await?;
    }

    if org_row_count(pool, "bank_rules", org_id).await? == 0 {
        BankingService::create_bank_rule(
            pool,
            ctx,
            org_id,
            CreateBankRuleRequest {
                name: "Bank Service & Wire Fees".to_string(),
                priority: Some(10),
                direction: Some("outflow".to_string()),
                match_field: Some("description".to_string()),
                match_operator: Some("contains".to_string()),
                match_value: "SERVICE CHARGE".to_string(),
                min_amount: None,
                max_amount: None,
                target_account_id: fee_acct,
                tax_code_id: None,
                auto_create_journal: Some(true),
            },
        )
        .await?;
    }

    // 8. Recurring Templates & Recurring Journals
    if org_row_count(pool, "recurring_templates", org_id).await? == 0 {
        if let (Some(cid), Some(sid)) = (first_customer_id, first_supplier_id) {
            RecurringService::create_template(
                pool,
                ctx,
                org_id,
                CreateRecurringTemplateRequest {
                    name: "Monthly SaaS Platform Subscription".to_string(),
                    template_type: "invoice".to_string(),
                    customer_id: Some(cid),
                    supplier_id: None,
                    frequency: "monthly".to_string(),
                    start_date: NaiveDate::from_ymd_opt(year + 1, 1, 1).unwrap(),
                    end_date: None,
                    auto_approve: Some(true),
                    currency_code: Some("USD".to_string()),
                    notes: Some("Automated monthly subscription billing".to_string()),
                    lines: vec![RecurringTemplateLine {
                        description: "Enterprise AI Ledger SaaS Subscription".to_string(),
                        quantity: Decimal::ONE,
                        unit_price: Decimal::new(250000, 2),
                        tax_rate: Decimal::ZERO,
                        tax_code_id: None,
                        account_id: prod_rev,
                        inventory_item_id: None,
                    }],
                },
            )
            .await?;

            RecurringService::create_template(
                pool,
                ctx,
                org_id,
                CreateRecurringTemplateRequest {
                    name: "Monthly Managed Cloud Cluster".to_string(),
                    template_type: "bill".to_string(),
                    customer_id: None,
                    supplier_id: Some(sid),
                    frequency: "monthly".to_string(),
                    start_date: NaiveDate::from_ymd_opt(year + 1, 1, 1).unwrap(),
                    end_date: None,
                    auto_approve: Some(false),
                    currency_code: Some("USD".to_string()),
                    notes: Some("Recurring monthly infrastructure bill".to_string()),
                    lines: vec![RecurringTemplateLine {
                        description: "Kubernetes & Postgres Cluster Hosting".to_string(),
                        quantity: Decimal::ONE,
                        unit_price: Decimal::new(180000, 2),
                        tax_rate: Decimal::ZERO,
                        tax_code_id: None,
                        account_id: cloud,
                        inventory_item_id: None,
                    }],
                },
            )
            .await?;
        }
    }

    if org_row_count(pool, "recurring_journals", org_id).await? == 0 {
        RecurringService::create_recurring_journal(
            pool,
            ctx,
            org_id,
            CreateRecurringJournalRequest {
                name: "Monthly HQ Lease Expense Journal".to_string(),
                frequency: "monthly".to_string(),
                start_date: NaiveDate::from_ymd_opt(year + 1, 1, 1).unwrap(),
                end_date: None,
                auto_post: Some(false),
                currency_code: Some("USD".to_string()),
                reference_prefix: Some("REC-RENT".to_string()),
                description: "Recurring monthly HQ office lease accrual".to_string(),
                lines: vec![
                    RecurringJournalLineInput {
                        account_id: rent,
                        description: Some("Monthly office lease".to_string()),
                        debit_amount: Decimal::new(360000, 2),
                        credit_amount: Decimal::ZERO,
                    },
                    RecurringJournalLineInput {
                        account_id: cash,
                        description: Some("Bank lease auto-debit".to_string()),
                        debit_amount: Decimal::ZERO,
                        credit_amount: Decimal::new(360000, 2),
                    },
                ],
            },
        )
        .await?;
    }

    // 9. Inventory Items, Movements, Adjustments & Price Lists
    if org_row_count(pool, "inventory_items", org_id).await? == 0 {
        let hw_sku = InventoryService::create_item(
            pool,
            ctx,
            org_id,
            CreateInventoryItemRequest {
                sku: "DEMO-HW-01".to_string(),
                name: "Enterprise Edge AI Gateway".to_string(),
                description: Some("Rackmount ledger inference appliance".to_string()),
                unit_of_measure: Some("unit".to_string()),
                valuation_method: Some("weighted_average".to_string()),
                sale_price: Some(Decimal::new(249900, 2)),
                reorder_point: Some(Decimal::new(5, 0)),
                inventory_account_id: None,
                cogs_account_id: None,
            },
        )
        .await?;

        InventoryService::record_movement(
            pool,
            ctx,
            org_id,
            hw_sku.id,
            RecordStockMovementRequest {
                movement_type: "purchase_receipt".to_string(),
                movement_date: NaiveDate::from_ymd_opt(year, 12, 5).unwrap(),
                quantity: Decimal::new(15, 0),
                unit_cost: Some(Decimal::new(115000, 2)),
                reference: Some("DEMO-RCV-01".to_string()),
                notes: Some("Initial inventory stock receipt".to_string()),
                offset_account_id: None,
            },
        )
        .await?;

        InventoryService::record_movement(
            pool,
            ctx,
            org_id,
            hw_sku.id,
            RecordStockMovementRequest {
                movement_type: "sale_issue".to_string(),
                movement_date: NaiveDate::from_ymd_opt(year, 12, 14).unwrap(),
                quantity: Decimal::new(3, 0),
                unit_cost: None,
                reference: Some("DEMO-SO-01".to_string()),
                notes: Some("Enterprise hardware dispatch".to_string()),
                offset_account_id: None,
            },
        )
        .await?;
    }

    let first_item_id: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM inventory_items WHERE organization_id = $1 ORDER BY created_at ASC LIMIT 1",
    )
    .bind(org_id)
    .fetch_optional(pool)
    .await?;

    if org_row_count(pool, "inventory_adjustments", org_id).await? == 0 {
        if let Some(item_id) = first_item_id {
            OperationsService::create_adjustment(
                pool,
                ctx,
                org_id,
                CreateInventoryAdjustmentRequest {
                    adjustment_date: NaiveDate::from_ymd_opt(year, 12, 22).unwrap(),
                    reason: "Annual cycle-count calibration check".to_string(),
                    notes: Some("Verified 1 demo unit reserved for QA lab".to_string()),
                    adjustment_account_id: None,
                    lines: vec![AdjustmentLineInput {
                        inventory_item_id: item_id,
                        quantity_delta: Decimal::new(-1, 0),
                        unit_cost: None,
                    }],
                },
            )
            .await?;
        }
    }

    if org_row_count(pool, "price_lists", org_id).await? == 0 {
        OperationsService::create_price_list(
            pool,
            ctx,
            org_id,
            CreatePriceListRequest {
                name: "Enterprise Volume 10% Tier".to_string(),
                currency_code: Some("USD".to_string()),
                pricing_mode: Some("percentage".to_string()),
                markup_percent: Some(Decimal::new(-10, 0)),
                items: vec![],
            },
        )
        .await?;
    }

    // 10. Employees & Paid Payroll Run
    if org_row_count(pool, "employees", org_id).await? == 0 {
        PayrollService::create_employee(
            pool,
            ctx,
            org_id,
            CreateEmployeeRequest {
                employee_code: "DEMO-EMP-01".to_string(),
                full_name: "Jordan Vance".to_string(),
                email: Some("jordan.vance@demo-co.io".to_string()),
                department: Some("Engineering".to_string()),
                job_title: Some("VP Platform Engineering".to_string()),
                pay_frequency: Some("monthly".to_string()),
                currency_code: Some("USD".to_string()),
                base_salary: Decimal::new(1200000, 2),
                tax_rate_percent: Some(Decimal::new(22, 0)),
                deduction_amount: Some(Decimal::new(25000, 2)),
                employer_tax_rate_percent: Some(Decimal::new(765, 2)),
                expense_account_id: None,
                hired_at: Some(NaiveDate::from_ymd_opt(year, 1, 15).unwrap()),
            },
        )
        .await?;
    }

    if org_row_count(pool, "payroll_runs", org_id).await? == 0 {
        let pay_run = PayrollService::create_run(
            pool,
            ctx,
            org_id,
            CreatePayrollRunRequest {
                period_start: NaiveDate::from_ymd_opt(year, 12, 1).unwrap(),
                period_end: NaiveDate::from_ymd_opt(year, 12, 31).unwrap(),
                pay_date: NaiveDate::from_ymd_opt(year, 12, 28).unwrap(),
                pay_frequency: Some("monthly".to_string()),
                notes: Some("December Monthly Payroll Run".to_string()),
                expense_account_id: None,
                payable_account_id: None,
                tax_liability_account_id: None,
                employees: None,
            },
        )
        .await?;
        PayrollService::approve_run(pool, ctx, org_id, pay_run.run.id).await?;
        PayrollService::pay_run(
            pool,
            ctx,
            org_id,
            pay_run.run.id,
            PayPayrollRunRequest {
                payment_date: Some(NaiveDate::from_ymd_opt(year, 12, 28).unwrap()),
                cash_account_id: None,
            },
        )
        .await?;
    }

    // 11. Tax Return (Taxation Module)
    if org_row_count(pool, "tax_returns", org_id).await? == 0 {
        TaxationService::generate_return(
            pool,
            ctx,
            org_id,
            GenerateTaxReturnRequest {
                period_start: NaiveDate::from_ymd_opt(year, 12, 1).unwrap(),
                period_end: NaiveDate::from_ymd_opt(year, 12, 31).unwrap(),
                notes: Some("December Sales & Use Tax Return (Ready to File)".to_string()),
            },
        )
        .await?;
    }

    // 12. Fixed Assets & Budgets
    if org_row_count(pool, "fixed_assets", org_id).await? == 0 {
        FixedAssetsService::register_asset(
            pool,
            ctx,
            org_id,
            RegisterFixedAssetRequest {
                asset_code: "DEMO-FA-01".to_string(),
                name: "Core Compute Cluster Gen-5".to_string(),
                category: Some("Computer Hardware".to_string()),
                purchase_date: NaiveDate::from_ymd_opt(year, 12, 1).unwrap(),
                in_service_date: Some(NaiveDate::from_ymd_opt(year, 12, 1).unwrap()),
                purchase_cost: Decimal::new(1800000, 2),
                salvage_value: Some(Decimal::ZERO),
                useful_life_months: 36,
                depreciation_method: Some("straight_line".to_string()),
                asset_account_id: None,
                depreciation_expense_account_id: None,
                accumulated_depreciation_account_id: None,
                acquisition_offset_account_id: Some(cash),
            },
        )
        .await?;

        FixedAssetsService::run_depreciation(
            pool,
            ctx,
            org_id,
            RunDepreciationRequest {
                depreciation_date: NaiveDate::from_ymd_opt(year, 12, 31).unwrap(),
            },
        )
        .await?;
    }

    if org_row_count(pool, "budgets", org_id).await? == 0 {
        BudgetsService::create_budget(
            pool,
            ctx,
            org_id,
            CreateBudgetRequest {
                name: format!("FY{} Demo Operating Budget", year),
                fiscal_year: year,
                notes: Some("Annual Revenue & Cloud Operating Target".to_string()),
                lines: vec![
                    BudgetLineInput {
                        account_id: svc_rev,
                        month_index: 12,
                        budget_amount: Decimal::new(1500000, 2),
                    },
                    BudgetLineInput {
                        account_id: cloud,
                        month_index: 12,
                        budget_amount: Decimal::new(500000, 2),
                    },
                ],
            },
        )
        .await?;
    }

    // 13. Documents & OCR Extraction
    if org_row_count(pool, "documents", org_id).await? == 0 {
        let invoice_text = format!(
            "SUPPLIER INVOICE\nStratosphere Cloud Inc.\nTax ID: US-EIN-551920\nInvoice Number: SC-OCR-9042\nInvoice Date: {y}-12-16\nDue Date: {y2}-01-15\nCurrency: USD\n\nDescription                        Qty    Unit Price    Amount\nGPU Inference Nodes                 2        500.00   1000.00\nManaged Postgres Snapshots          1        250.00    250.00\n\nSubtotal: 1250.00\nTax (8%): 100.00\nTotal Amount: 1350.00\n",
            y = year,
            y2 = year + 1
        );
        DocumentsService::store_uploaded_bytes(
            pool,
            config,
            ctx,
            org_id,
            "stratosphere_ocr_9042.txt",
            Some("text/plain"),
            Some("supplier_invoice"),
            invoice_text.into_bytes(),
            true,
        )
        .await?;
    }

    // 14. Reporting Tags, Expense Claims, Projects, Sales Orders, Challans & Retainers
    if org_row_count(pool, "reporting_tags", org_id).await? == 0 {
        ControlsService::create_tag(
            pool,
            ctx,
            org_id,
            CreateReportingTagRequest {
                name: "Department".to_string(),
                description: Some("Departmental P&L dimension".to_string()),
                is_mandatory: Some(false),
                initial_values: vec![
                    CreateTagValueInput {
                        code: "ENG".to_string(),
                        label: "Platform Engineering".to_string(),
                    },
                    CreateTagValueInput {
                        code: "GTM".to_string(),
                        label: "Sales & Marketing".to_string(),
                    },
                ],
            },
        )
        .await?;
    }

    if let Some(cid) = first_customer_id {
        if org_row_count(pool, "projects", org_id).await? == 0 {
            let proj = ProjectsOrdersService::create_project(
                pool,
                ctx,
                org_id,
                CreateProjectRequest {
                    customer_id: cid,
                    code: "DEMO-PRJ-01".to_string(),
                    name: "Global ERP Rollout".to_string(),
                    billing_method: Some("hourly".to_string()),
                    hourly_rate: Some(Decimal::new(22000, 2)),
                    budget_hours: Some(Decimal::new(120, 0)),
                    budget_amount: Some(Decimal::new(2500000, 2)),
                    currency_code: Some("USD".to_string()),
                    tag_value_id: None,
                },
            )
            .await?;

            ProjectsOrdersService::log_time_entry(
                pool,
                ctx,
                org_id,
                proj.id,
                LogTimeEntryRequest {
                    work_date: NaiveDate::from_ymd_opt(year, 12, 16).unwrap(),
                    task_name: "Chart of Accounts & API Migration".to_string(),
                    staff_name: "Jordan Vance".to_string(),
                    hours: Decimal::new(6, 0),
                    billable: Some(true),
                    hourly_rate: None,
                    notes: Some("Billable consulting hours showcase".to_string()),
                },
            )
            .await?;
        }

        if org_row_count(pool, "sales_orders", org_id).await? == 0 {
            let so = ProjectsOrdersService::create_sales_order(
                pool,
                ctx,
                org_id,
                CreateSalesOrderRequest {
                    customer_id: cid,
                    quote_id: None,
                    reference_number: Some("SO-DEMO-2026-01".to_string()),
                    order_date: NaiveDate::from_ymd_opt(year, 12, 14).unwrap(),
                    expected_shipment_date: Some(NaiveDate::from_ymd_opt(year, 12, 29).unwrap()),
                    currency_code: Some("USD".to_string()),
                    exchange_rate: None,
                    notes: Some("Confirmed enterprise hardware & license order".to_string()),
                    lines: vec![SalesOrderLineInput {
                        description: "Enterprise Edge AI Gateway".to_string(),
                        quantity: Decimal::new(2, 0),
                        unit_price: Decimal::new(249900, 2),
                        tax_rate: Decimal::ZERO,
                        revenue_account_id: prod_rev,
                        inventory_item_id: first_item_id,
                    }],
                },
            )
            .await?;
            ProjectsOrdersService::confirm_sales_order(pool, ctx, org_id, so.sales_order.id)
                .await?;

            if org_row_count(pool, "delivery_challans", org_id).await? == 0 {
                ProjectsOrdersService::create_challan(
                    pool,
                    ctx,
                    org_id,
                    CreateDeliveryChallanRequest {
                        challan_type: Some("supply_on_approval".to_string()),
                        customer_id: Some(cid),
                        sales_order_id: Some(so.sales_order.id),
                        challan_date: NaiveDate::from_ymd_opt(year, 12, 16).unwrap(),
                        transporter_name: Some("FedEx Priority Freight".to_string()),
                        vehicle_number: Some("CA-DEMO-804".to_string()),
                        eway_bill_number: None,
                        notes: Some("Outbound hardware evaluation shipment".to_string()),
                        lines: vec![DeliveryChallanLineInput {
                            description: "Enterprise Edge AI Gateway".to_string(),
                            quantity: Decimal::new(1, 0),
                            unit_rate: Decimal::new(249900, 2),
                            inventory_item_id: first_item_id,
                            revenue_account_id: prod_rev,
                        }],
                    },
                )
                .await?;
            }
        }

        if org_row_count(pool, "retainer_invoices", org_id).await? == 0 {
            let ret = ProjectsOrdersService::create_retainer(
                pool,
                ctx,
                org_id,
                CreateRetainerRequest {
                    customer_id: cid,
                    project_id: None,
                    issue_date: NaiveDate::from_ymd_opt(year, 12, 10).unwrap(),
                    currency_code: Some("USD".to_string()),
                    exchange_rate: None,
                    amount: Decimal::new(250000, 2),
                    deposit_account_id: None,
                    notes: Some("Q1 implementation kickoff retainer".to_string()),
                },
            )
            .await?;
            ProjectsOrdersService::collect_retainer(
                pool,
                ctx,
                org_id,
                ret.id,
                CollectRetainerRequest {
                    payment_date: NaiveDate::from_ymd_opt(year, 12, 11).unwrap(),
                    amount: Decimal::new(250000, 2),
                    cash_account_id: None,
                },
            )
            .await?;
        }

        if org_row_count(pool, "expense_claims", org_id).await? == 0 {
            let claim = OperationsService::create_expense_claim(
                pool,
                ctx,
                org_id,
                CreateExpenseClaimRequest {
                    employee_name: "Jordan Vance".to_string(),
                    expense_date: NaiveDate::from_ymd_opt(year, 12, 21).unwrap(),
                    currency_code: Some("USD".to_string()),
                    exchange_rate: None,
                    is_billable: true,
                    customer_id: Some(cid),
                    markup_percent: Some(Decimal::ZERO),
                    paid_through_account_id: None,
                    notes: Some("Customer onsite architecture workshop travel".to_string()),
                    lines: vec![ExpenseClaimLineInput {
                        description: "Flight & lodging travel reimbursement".to_string(),
                        category: Some("Travel".to_string()),
                        amount: Decimal::new(64000, 2),
                        tax_amount: Decimal::ZERO,
                        expense_account_id: cloud,
                        tag_value_id: None,
                    }],
                },
            )
            .await?;
            OperationsService::approve_expense_claim(pool, ctx, org_id, claim.claim.id).await?;
        }

        if org_row_count(pool, "portal_tokens", org_id).await? == 0 {
            AutomationComplianceService::create_portal_token(
                pool,
                ctx,
                org_id,
                CreatePortalTokenRequest {
                    portal_type: "customer".to_string(),
                    customer_id: Some(cid),
                    supplier_id: None,
                    label: Some("Horizon Self-Service Portal".to_string()),
                    expires_in_days: Some(90),
                },
            )
            .await?;
        }
    }

    // 15. Workflow Rules, Scheduled Reports, Audit Workpapers & External Integrations
    if org_row_count(pool, "workflow_rules", org_id).await? == 0 {
        AutomationComplianceService::create_workflow_rule(
            pool,
            ctx,
            org_id,
            CreateWorkflowRuleRequest {
                name: "High-Value Bill Approval Gate".to_string(),
                trigger_event: "bill_over_threshold".to_string(),
                threshold_amount: Some(Decimal::new(500000, 2)),
                overdue_days: None,
                action_type: "flag_approval".to_string(),
                webhook_url: None,
            },
        )
        .await?;
    }

    if org_row_count(pool, "scheduled_reports", org_id).await? == 0 {
        AutomationComplianceService::create_scheduled_report(
            pool,
            ctx,
            org_id,
            CreateScheduledReportRequest {
                name: "Monthly Board P&L Digest".to_string(),
                report_type: "profit_and_loss".to_string(),
                format: Some("pdf".to_string()),
                frequency: "monthly".to_string(),
                recipient_email: "finance@demo-co.io".to_string(),
                next_run_date: NaiveDate::from_ymd_opt(year + 1, 1, 2).unwrap(),
            },
        )
        .await?;
    }

    if org_row_count(pool, "audit_workpapers", org_id).await? == 0 {
        AuditService::upsert_workpaper(
            pool,
            ctx,
            org_id,
            UpsertWorkpaperRequest {
                finding_key: "DEMO-WP-BANK-RECON".to_string(),
                category: "banking".to_string(),
                severity: "medium".to_string(),
                status: "cleared".to_string(),
                title: "December Bank Reconciliation Review & Ties-Out".to_string(),
                resource_type: Some("bank_reconciliation".to_string()),
                resource_id: None,
                auditor_notes: "Verified operating checking balance matches GL account 1010."
                    .to_string(),
            },
        )
        .await?;
    }

    if org_row_count(pool, "integrations", org_id).await? == 0 {
        IntegrationService::connect(
            pool,
            ctx,
            org_id,
            ConnectIntegrationRequest {
                provider: "xero".to_string(),
                display_name: Some("Xero Demo Sandbox Connector".to_string()),
                environment: Some("sandbox".to_string()),
                api_base_url: Some("https://api.xero.com/api.xro/2.0".to_string()),
                external_realm_id: Some("xero-demo-tenant-01".to_string()),
                client_id: Some("demo-xero-client".to_string()),
                client_secret: None,
                access_token: Some("demo-sandbox-preview-token".to_string()),
                refresh_token: None,
                expires_in_seconds: Some(86400),
                scopes: Some(vec!["accounting.transactions.read".to_string()]),
                extra_headers: None,
                config: Some(serde_json::json!({ "demo_preview": true })),
                ai_read_enabled: true,
                ai_write_enabled: false,
            },
        )
        .await?;
    }

    let has_sap: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM integrations WHERE organization_id = $1 AND provider = 'sap_business_one')",
    )
    .bind(org_id)
    .fetch_one(pool)
    .await?;

    if !has_sap {
        IntegrationService::connect(
            pool,
            ctx,
            org_id,
            ConnectIntegrationRequest {
                provider: "sap_business_one".to_string(),
                display_name: Some("SAP Business One Demo Sandbox".to_string()),
                environment: Some("sandbox".to_string()),
                api_base_url: Some("https://sap-b1.local:50000/b1s/v2".to_string()),
                external_realm_id: Some("SBODEMOUS".to_string()),
                client_id: Some("demo-sap-b1-user".to_string()),
                client_secret: None,
                access_token: Some("demo-sap-b1-sandbox-token".to_string()),
                refresh_token: None,
                expires_in_seconds: Some(86400),
                scopes: Some(vec!["b1s.full".to_string()]),
                extra_headers: None,
                config: Some(serde_json::json!({ "demo_preview": true })),
                ai_read_enabled: true,
                ai_write_enabled: false,
            },
        )
        .await?;
    }

    Ok(())
}
