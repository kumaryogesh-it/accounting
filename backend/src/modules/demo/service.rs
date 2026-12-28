use chrono::{Datelike, NaiveDate, Utc};
use rust_decimal::Decimal;
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::auth::password::hash_password;
use crate::common::context::{AuthContext, SourceInterface};
use crate::common::error::AppError;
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
    automation_compliance::{
        model::CreateWorkflowRuleRequest, service::AutomationComplianceService,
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
            CreatePurchaseOrderRequest, CreateQuoteRequest, PurchaseOrderLineInput, QuoteLineInput,
        },
        service::CommercialService,
    },
    controls::{
        model::{CreateReportingTagRequest, CreateTagValueInput},
        service::ControlsService,
    },
    currencies::{model::SetExchangeRateRequest, service::CurrencyService},
    fixed_assets::{
        model::{RegisterFixedAssetRequest, RunDepreciationRequest},
        service::FixedAssetsService,
    },
    inventory::{
        model::{CreateInventoryItemRequest, RecordStockMovementRequest},
        service::InventoryService,
    },
    journal_entries::{
        model::{CreateJournalRequest, JournalLineInput},
        service::JournalService,
    },
    organizations::{model::CreateOrganizationRequest, service::OrganizationService},
    payroll::{
        model::{CreateEmployeeRequest, CreatePayrollRunRequest, PayPayrollRunRequest},
        service::PayrollService,
    },
    projects_orders::{
        model::{CreateProjectRequest, LogTimeEntryRequest},
        service::ProjectsOrdersService,
    },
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
    /// assignments, and realistic exploration accounting data are provisioned idempotently.
    pub async fn ensure_seeded(pool: &PgPool) -> Result<Uuid, AppError> {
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

        // Ensure dedicated explorer user exists for 1-click demo exploration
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

        // Assign all active users (including demo@ledgerai.io and all workspace owners)
        Self::assign_all_users(pool).await?;

        // Ensure the demo user specifically has active org_admin membership in Demo Sandbox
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

        // Fast idempotency check: if journals already exist in DEMO-CO, skip seeding
        let journal_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM journal_entries WHERE organization_id = $1")
                .bind(org_id)
                .fetch_one(pool)
                .await?;
        if journal_count > 0 {
            return Ok(org_id);
        }

        seed_demo_company_data(pool, &ctx, org_id, year).await?;
        Ok(org_id)
    }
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

async fn seed_demo_company_data(
    pool: &PgPool,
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

    // 1. Exchange rates for multi-currency preview
    for (from, to, rate) in [
        ("EUR", "USD", Decimal::new(10850, 4)),
        ("GBP", "USD", Decimal::new(12700, 4)),
        ("INR", "USD", Decimal::new(118, 4)),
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

    // 2. Posted Double-Entry Journals (Capital, Rent, Cloud) + 1 Draft Journal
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

    // Unposted Draft journal for review & posting exploration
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

    // 3. Customers & Invoices (Paid, Sent Open, Draft)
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

    // Open Draft multi-currency invoice ready to approve/send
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

    // 4. Suppliers & Bills (Paid + Approved Open Bill)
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

    // 5. Quote & Purchase Order
    let q = CommercialService::create_quote(
        pool,
        ctx,
        org_id,
        CreateQuoteRequest {
            customer_id: c1.id,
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

    let po = CommercialService::create_purchase_order(
        pool,
        ctx,
        org_id,
        CreatePurchaseOrderRequest {
            supplier_id: s1.id,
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
    CommercialService::approve_purchase_order(pool, ctx, org_id, po.purchase_order.id).await?;

    // 6. Bank Account, Transactions, Reconciliation & Bank Rule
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

    // 7. Inventory Items & Stock Movements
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

    // 8. Employee & Paid Payroll Run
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

    // 9. Fixed Asset, Depreciation, Budget, Reporting Tags, Project & Workflow Rule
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

    let proj = ProjectsOrdersService::create_project(
        pool,
        ctx,
        org_id,
        CreateProjectRequest {
            customer_id: c1.id,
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

    Ok(())
}
