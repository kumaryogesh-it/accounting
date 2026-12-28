use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use accounting_backend::{
    auth::service::{AuthService, CreateMcpTokenRequest, LoginRequest, RegisterRequest},
    common::context::{AuthContext, SourceInterface},
    config::AppConfig,
    database::{create_pool, run_migrations},
    mcp::tools::call_tool,
    modules::{
        accounting_periods::{model::GenerateFiscalYearRequest, service::AccountingPeriodService},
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
        chart_of_accounts::service::ChartOfAccountsService,
        commercial::{
            model::{
                ApplyCreditNoteRequest, CreateCreditNoteRequest, CreatePurchaseOrderRequest,
                CreateQuoteRequest, CreditNoteLineInput, PurchaseOrderLineInput, QuoteLineInput,
            },
            service::CommercialService,
        },
        currencies::{model::SetExchangeRateRequest, service::CurrencyService},
        demo::service::DemoCompanyService,
        fixed_assets::{
            model::{RegisterFixedAssetRequest, RunDepreciationRequest},
            service::FixedAssetsService,
        },
        inventory::{
            model::{CreateInventoryItemRequest, RecordStockMovementRequest},
            service::InventoryService,
        },
        journal_entries::{
            model::{CreateJournalRequest, JournalLineInput, ReverseJournalRequest},
            service::JournalService,
        },
        organizations::{
            model::{CreateOrganizationRequest, UpdateOrganizationSettingsRequest},
            service::OrganizationService,
        },
        payroll::{
            model::{CreateEmployeeRequest, CreatePayrollRunRequest, PayPayrollRunRequest},
            service::PayrollService,
        },
        recurring::{
            model::{CreateRecurringTemplateRequest, RecurringTemplateLine},
            service::RecurringService,
        },
        taxation::{model::GenerateTaxReturnRequest, service::TaxationService},
        tenants::{model::AddTenantMemberRequest, service::TenantService},
    },
};

const DEMO_PASSWORD: &str = "DemoPass123!";

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let config = AppConfig::from_env()?;
    let pool = create_pool(&config.database_url, config.database_max_connections).await?;
    run_migrations(&pool).await?;

    seed_all(&pool, &config).await?;
    println!("Demo accounting data seeded successfully.");
    println!("Primary login: admin@apexglobal.io / {}", DEMO_PASSWORD);
    println!(
        "Other roles:   manager@apexglobal.io, accountant@apexglobal.io, auditor@apexglobal.io, viewer@apexglobal.io / {}",
        DEMO_PASSWORD
    );
    println!(
        "Second tenant: nordic@nordicventures.io / {}",
        DEMO_PASSWORD
    );
    Ok(())
}

async fn seed_all(pool: &PgPool, config: &AppConfig) -> anyhow::Result<()> {
    let existing_admin: Option<(Uuid, Uuid)> = sqlx::query_as(
        r#"
        SELECT u.id, tu.tenant_id
        FROM users u
        JOIN tenant_users tu ON tu.user_id = u.id
        WHERE u.email = 'admin@apexglobal.io'
        LIMIT 1
        "#,
    )
    .fetch_optional(pool)
    .await?;

    let (admin_id, tenant_id, web_ctx, org_us_id, org_uk_id) = if let Some((uid, tid)) =
        existing_admin
    {
        let ctx = AuthContext {
            user_id: uid,
            tenant_id: tid,
            email: "admin@apexglobal.io".to_string(),
            is_super_admin: false,
            source_interface: SourceInterface::Web,
            mcp_token_id: None,
            mcp_client_name: None,
            token_scopes: None,
            allowed_organization_ids: None,
            ip_address: Some("127.0.0.1".to_string()),
            request_id: Some("seed-web-002".to_string()),
        };
        let us_id: Uuid = sqlx::query_scalar(
            "SELECT id FROM organizations WHERE tenant_id = $1 AND code = 'APEX-US'",
        )
        .bind(tid)
        .fetch_one(pool)
        .await?;
        let uk_id: Uuid = sqlx::query_scalar(
            "SELECT id FROM organizations WHERE tenant_id = $1 AND code = 'APEX-UK'",
        )
        .bind(tid)
        .fetch_one(pool)
        .await?;
        (uid, tid, ctx, us_id, uk_id)
    } else {
        let auth = AuthService::register(
            pool,
            config,
            RegisterRequest {
                email: "admin@apexglobal.io".to_string(),
                password: DEMO_PASSWORD.to_string(),
                full_name: "Elena Rostova".to_string(),
                tenant_name: "Apex Global Holdings".to_string(),
            },
            SourceInterface::Web,
        )
        .await?;

        let ctx = AuthContext {
            user_id: auth.user.id,
            tenant_id: auth.tenant.id,
            email: auth.user.email.clone(),
            is_super_admin: auth.user.is_super_admin,
            source_interface: SourceInterface::Web,
            mcp_token_id: None,
            mcp_client_name: None,
            token_scopes: None,
            allowed_organization_ids: None,
            ip_address: Some("127.0.0.1".to_string()),
            request_id: Some("seed-web-001".to_string()),
        };

        let members = [
            ("manager@apexglobal.io", "Maya Lin", "finance_manager"),
            ("accountant@apexglobal.io", "Liam Patel", "accountant"),
            ("ap@apexglobal.io", "Sofia Rossi", "ap_officer"),
            ("ar@apexglobal.io", "Noah Kim", "ar_officer"),
            ("auditor@apexglobal.io", "Marcus Vance", "auditor"),
            ("viewer@apexglobal.io", "Samir Haddad", "read_only"),
        ];

        let mut viewer_user_id: Option<Uuid> = None;
        for (email, full_name, role_slug) in members {
            let m = TenantService::add_member(
                pool,
                &ctx,
                AddTenantMemberRequest {
                    email: email.to_string(),
                    full_name: Some(full_name.to_string()),
                    password: Some(DEMO_PASSWORD.to_string()),
                    role_slug: role_slug.to_string(),
                },
            )
            .await?;
            if role_slug == "read_only" {
                viewer_user_id = Some(m.user_id);
            }
        }

        let org_us = OrganizationService::create(
            pool,
            &ctx,
            CreateOrganizationRequest {
                name: "Apex North America Inc.".to_string(),
                code: "APEX-US".to_string(),
                legal_name: "Apex North America Incorporated".to_string(),
                tax_id: Some("EIN-94-3829104".to_string()),
                country_code: "US".to_string(),
                functional_currency: "USD".to_string(),
                default_language: Some("en".to_string()),
                timezone: Some("America/New_York".to_string()),
                fiscal_year_start_month: Some(1),
                accounting_basis: Some("accrual".to_string()),
                accounting_framework: Some("us_gaap".to_string()),
                ..Default::default()
            },
        )
        .await?;

        let org_uk = OrganizationService::create(
            pool,
            &ctx,
            CreateOrganizationRequest {
                name: "Apex UK Limited".to_string(),
                code: "APEX-UK".to_string(),
                legal_name: "Apex United Kingdom Ltd".to_string(),
                tax_id: Some("GB-VAT-849201922".to_string()),
                country_code: "GB".to_string(),
                functional_currency: "GBP".to_string(),
                default_language: Some("en".to_string()),
                timezone: Some("Europe/London".to_string()),
                fiscal_year_start_month: Some(4),
                accounting_basis: Some("accrual".to_string()),
                accounting_framework: Some("ifrs".to_string()),
                ..Default::default()
            },
        )
        .await?;

        let org_in = OrganizationService::create(
            pool,
            &ctx,
            CreateOrganizationRequest {
                name: "Apex India Pvt Ltd".to_string(),
                code: "APEX-IN".to_string(),
                legal_name: "Apex India Private Limited".to_string(),
                tax_id: Some("27AABCA9281K1Z5".to_string()),
                country_code: "IN".to_string(),
                functional_currency: "INR".to_string(),
                default_language: Some("en".to_string()),
                timezone: Some("Asia/Kolkata".to_string()),
                fiscal_year_start_month: Some(4),
                accounting_basis: Some("accrual".to_string()),
                accounting_framework: Some("local".to_string()),
                ..Default::default()
            },
        )
        .await?;

        let org_legacy = OrganizationService::create(
            pool,
            &ctx,
            CreateOrganizationRequest {
                name: "Apex Legacy Sandbox".to_string(),
                code: "APEX-OLD".to_string(),
                legal_name: "Apex Legacy Sandbox Corp".to_string(),
                tax_id: None,
                country_code: "CA".to_string(),
                functional_currency: "CAD".to_string(),
                default_language: Some("en".to_string()),
                timezone: Some("America/Toronto".to_string()),
                fiscal_year_start_month: Some(1),
                accounting_basis: Some("cash".to_string()),
                accounting_framework: Some("ifrs_sme".to_string()),
                ..Default::default()
            },
        )
        .await?;

        OrganizationService::archive(pool, &ctx, org_legacy.organization.id).await?;

        if let Some(uid) = viewer_user_id {
            let accountant_role_id = Uuid::parse_str("00000000-0000-0000-0000-000000000004")?;
            sqlx::query(
                    "INSERT INTO user_organization_roles (tenant_id, organization_id, user_id, role_id) VALUES ($1, $2, $3, $4)",
                )
                .bind(auth.tenant.id)
                .bind(org_in.organization.id)
                .bind(uid)
                .bind(accountant_role_id)
                .execute(pool)
                .await?;
        }

        let cfo_token = AuthService::create_mcp_token(
            pool,
            &ctx,
            CreateMcpTokenRequest {
                name: "Claude CFO Assistant".to_string(),
                scopes: vec!["*".to_string()],
                allowed_organization_ids: None,
                is_service_account: true,
                expires_in_days: Some(90),
            },
        )
        .await?;

        let _us_token = AuthService::create_mcp_token(
            pool,
            &ctx,
            CreateMcpTokenRequest {
                name: "US Operations Agent".to_string(),
                scopes: vec![
                    "organization:list".to_string(),
                    "organization:read".to_string(),
                    "account:read".to_string(),
                    "journal:read".to_string(),
                    "ledger:read".to_string(),
                ],
                allowed_organization_ids: Some(vec![org_us.organization.id]),
                is_service_account: true,
                expires_in_days: Some(30),
            },
        )
        .await?;

        let revoked_tok = AuthService::create_mcp_token(
            pool,
            &ctx,
            CreateMcpTokenRequest {
                name: "Deprecated Sandbox Token".to_string(),
                scopes: vec!["tenant:read".to_string()],
                allowed_organization_ids: None,
                is_service_account: false,
                expires_in_days: Some(7),
            },
        )
        .await?;
        AuthService::revoke_mcp_token(pool, &ctx, revoked_tok.token.id).await?;

        let mcp_ctx = AuthContext {
            user_id: auth.user.id,
            tenant_id: auth.tenant.id,
            email: auth.user.email.clone(),
            is_super_admin: false,
            source_interface: SourceInterface::McpHttp,
            mcp_token_id: Some(cfo_token.token.id),
            mcp_client_name: Some("Claude CFO Assistant".to_string()),
            token_scopes: Some(vec!["*".to_string()]),
            allowed_organization_ids: None,
            ip_address: Some("127.0.0.1".to_string()),
            request_id: Some("seed-mcp-001".to_string()),
        };

        let created_ae = call_tool(
            pool,
            &mcp_ctx,
            "organization_create",
            json!({
                "name": "Apex Middle East FZ-LLC",
                "code": "APEX-AE",
                "legal_name": "Apex Middle East Free Zone LLC",
                "tax_id": "AE-TRN-100293847100003",
                "country_code": "AE",
                "functional_currency": "AED",
                "default_language": "ar",
                "timezone": "Asia/Dubai",
                "fiscal_year_start_month": 1,
                "accounting_basis": "accrual",
                "accounting_framework": "ifrs"
            }),
        )
        .await?;

        let ae_id = Uuid::parse_str(created_ae["id"].as_str().unwrap())?;
        OrganizationService::update_settings(
            pool,
            &mcp_ctx,
            ae_id,
            UpdateOrganizationSettingsRequest {
                default_language: Some("ar".to_string()),
                timezone: Some("Asia/Dubai".to_string()),
                date_format: Some("DD/MM/YYYY".to_string()),
                number_format: Some("1,234.56".to_string()),
                fiscal_year_start_month: None,
                accounting_basis: None,
                accounting_framework: None,
                require_journal_approval: Some(true),
                ..Default::default()
            },
        )
        .await?;

        let _ = AuthService::login(
            pool,
            config,
            LoginRequest {
                email: "manager@apexglobal.io".to_string(),
                password: DEMO_PASSWORD.to_string(),
                tenant_id: None,
            },
            SourceInterface::Web,
        )
        .await?;

        let nordic = AuthService::register(
            pool,
            config,
            RegisterRequest {
                email: "nordic@nordicventures.io".to_string(),
                password: DEMO_PASSWORD.to_string(),
                full_name: "Astrid Lindqvist".to_string(),
                tenant_name: "Nordic Ventures AB".to_string(),
            },
            SourceInterface::Web,
        )
        .await?;

        let nordic_ctx = AuthContext {
            user_id: nordic.user.id,
            tenant_id: nordic.tenant.id,
            email: nordic.user.email,
            is_super_admin: false,
            source_interface: SourceInterface::Web,
            mcp_token_id: None,
            mcp_client_name: None,
            token_scopes: None,
            allowed_organization_ids: None,
            ip_address: None,
            request_id: None,
        };

        OrganizationService::create(
            pool,
            &nordic_ctx,
            CreateOrganizationRequest {
                name: "Nordic Stockholm AB".to_string(),
                code: "NORDIC-SE".to_string(),
                legal_name: "Nordic Stockholm Aktiebolag".to_string(),
                tax_id: Some("SE556012345601".to_string()),
                country_code: "SE".to_string(),
                functional_currency: "EUR".to_string(),
                default_language: Some("en".to_string()),
                timezone: Some("Europe/Stockholm".to_string()),
                fiscal_year_start_month: Some(1),
                accounting_basis: Some("accrual".to_string()),
                accounting_framework: Some("ifrs".to_string()),
                ..Default::default()
            },
        )
        .await?;

        (
            auth.user.id,
            auth.tenant.id,
            ctx,
            org_us.organization.id,
            org_uk.organization.id,
        )
    };

    // Phase 2 Accounting Seed (idempotent: checks if APEX-US has accounts yet)
    let us_acc_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM chart_of_accounts WHERE tenant_id = $1 AND organization_id = $2",
    )
    .bind(tenant_id)
    .bind(org_us_id)
    .fetch_one(pool)
    .await?;

    if us_acc_count == 0 {
        let _ = admin_id;
        seed_us_accounting(pool, &web_ctx, tenant_id, org_us_id).await?;
        seed_uk_accounting(pool, &web_ctx, tenant_id, org_uk_id).await?;
    } else {
        println!("Demo Phase 2 accounting data already exists; skipping duplicate seed.");
    }

    // Phase 5 Multi-Currency FX Seed (idempotent)
    let fx_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM exchange_rates WHERE tenant_id = $1")
            .bind(tenant_id)
            .fetch_one(pool)
            .await?;

    if fx_count == 0 {
        seed_multi_currency(pool, &web_ctx, org_us_id).await?;
    }

    // Phase 4 AP & AR Invoices/Bills Seed (idempotent)
    let inv_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM invoices WHERE tenant_id = $1")
        .bind(tenant_id)
        .fetch_one(pool)
        .await?;

    if inv_count == 0 {
        seed_ap_ar(pool, &web_ctx, org_us_id).await?;
    }

    // Phase 4 Banking & Bank Reconciliation Seed (idempotent)
    let bank_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM bank_accounts WHERE tenant_id = $1")
            .bind(tenant_id)
            .fetch_one(pool)
            .await?;

    if bank_count == 0 {
        seed_banking(pool, &web_ctx, org_us_id).await?;
    }

    // Inventory & Payroll Demo Seed (idempotent)
    let inv_item_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM inventory_items WHERE tenant_id = $1")
            .bind(tenant_id)
            .fetch_one(pool)
            .await?;

    if inv_item_count == 0 {
        seed_inventory(pool, &web_ctx, org_us_id).await?;
    }

    let emp_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM employees WHERE tenant_id = $1")
        .bind(tenant_id)
        .fetch_one(pool)
        .await?;

    if emp_count == 0 {
        seed_payroll(pool, &web_ctx, org_us_id).await?;
    }

    // GST / VAT & Country Tax Demo Seed (idempotent)
    let tax_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM taxes WHERE tenant_id = $1")
        .bind(tenant_id)
        .fetch_one(pool)
        .await?;

    if tax_count == 0 {
        seed_taxation(pool, &web_ctx, tenant_id, org_us_id, org_uk_id).await?;
    }

    let commercial_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM quotes WHERE tenant_id = $1")
            .bind(tenant_id)
            .fetch_one(pool)
            .await?;

    if commercial_count == 0 {
        seed_commercial(pool, &web_ctx, org_us_id).await?;
    }

    let rule_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM bank_rules WHERE tenant_id = $1")
            .bind(tenant_id)
            .fetch_one(pool)
            .await?;

    if rule_count == 0 {
        seed_automation_rules(pool, &web_ctx, org_us_id).await?;
    }

    let asset_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM fixed_assets WHERE tenant_id = $1")
            .bind(tenant_id)
            .fetch_one(pool)
            .await?;

    if asset_count == 0 {
        seed_assets_and_budgets(pool, &web_ctx, org_us_id).await?;
    }

    let doc_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM documents WHERE tenant_id = $1")
        .bind(web_ctx.tenant_id)
        .fetch_one(pool)
        .await?;
    if doc_count == 0 {
        seed_documents(pool, config, &web_ctx, org_us_id).await?;
    }

    let dn_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM debit_notes WHERE tenant_id = $1")
        .bind(web_ctx.tenant_id)
        .fetch_one(pool)
        .await?;
    if dn_count == 0 {
        seed_vouchers_and_debit_notes(pool, &web_ctx, org_us_id).await?;
    }

    let tag_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM reporting_tags WHERE tenant_id = $1")
            .bind(web_ctx.tenant_id)
            .fetch_one(pool)
            .await?;
    if tag_count == 0 {
        seed_zoho_suite(pool, &web_ctx, org_us_id).await?;
    }

    DemoCompanyService::ensure_seeded(pool, config).await?;

    Ok(())
}

async fn seed_multi_currency(
    pool: &PgPool,
    ctx: &AuthContext,
    org_us_id: Uuid,
) -> anyhow::Result<()> {
    let pairs = [
        (
            "EUR",
            "USD",
            Decimal::new(10850, 4),
            "2026-12-01",
            "monthly",
        ),
        (
            "GBP",
            "USD",
            Decimal::new(12700, 4),
            "2026-12-01",
            "monthly",
        ),
        ("INR", "USD", Decimal::new(118, 4), "2026-12-01", "monthly"),
        ("AED", "USD", Decimal::new(2723, 4), "2026-12-01", "monthly"),
        ("JPY", "USD", Decimal::new(64, 4), "2026-12-01", "monthly"),
    ];

    for (from, to, rate, date_str, rtype) in pairs {
        CurrencyService::set_exchange_rate(
            pool,
            ctx,
            org_us_id,
            SetExchangeRateRequest {
                from_currency: from.to_string(),
                to_currency: to.to_string(),
                rate,
                effective_date: NaiveDate::parse_from_str(date_str, "%Y-%m-%d")?,
                rate_type: Some(rtype.to_string()),
                source: Some("ecb_demo_feed".to_string()),
            },
        )
        .await?;
    }

    // Post a multi-currency EUR invoice journal in APEX-US (functional USD)
    let ar = acct_id(pool, org_us_id, "1100").await?;
    let svc_rev = acct_id(pool, org_us_id, "4020").await?;
    let je_eur = JournalService::create(
        pool,
        ctx,
        org_us_id,
        CreateJournalRequest {
            transaction_date: NaiveDate::from_ymd_opt(2026, 12, 20).unwrap(),
            posting_date: Some(NaiveDate::from_ymd_opt(2026, 12, 20).unwrap()),
            period_id: None,
            currency_code: Some("EUR".to_string()),
            exchange_rate: None,
            reference_number: Some("INV-EU-2026-09".to_string()),
            description: "European Client Retainer (EUR -> USD @ 1.0850)".to_string(),
            lines: vec![
                JournalLineInput {
                    account_id: ar,
                    description: Some("EUR Receivable".to_string()),
                    debit_amount: Decimal::new(1000000, 2),
                    credit_amount: Decimal::ZERO,
                },
                JournalLineInput {
                    account_id: svc_rev,
                    description: Some("Consulting Revenue (EUR)".to_string()),
                    debit_amount: Decimal::ZERO,
                    credit_amount: Decimal::new(1000000, 2),
                },
            ],
        },
    )
    .await?;
    JournalService::approve(pool, ctx, org_us_id, je_eur.entry.id).await?;
    JournalService::post(pool, ctx, org_us_id, je_eur.entry.id).await?;

    Ok(())
}

async fn acct_id(pool: &PgPool, org_id: Uuid, code: &str) -> anyhow::Result<Uuid> {
    let id: Uuid = sqlx::query_scalar(
        "SELECT id FROM chart_of_accounts WHERE organization_id = $1 AND code = $2",
    )
    .bind(org_id)
    .bind(code)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

async fn seed_us_accounting(
    pool: &PgPool,
    ctx: &AuthContext,
    _tenant_id: Uuid,
    org_id: Uuid,
) -> anyhow::Result<()> {
    ChartOfAccountsService::apply_template(pool, ctx, org_id, "us_gaap_standard").await?;
    let periods = AccountingPeriodService::generate_fiscal_year(
        pool,
        ctx,
        org_id,
        GenerateFiscalYearRequest { fiscal_year: 2026 },
    )
    .await?;

    let cash = acct_id(pool, org_id, "1010").await?;
    let ar = acct_id(pool, org_id, "1100").await?;
    let accrued = acct_id(pool, org_id, "2100").await?;
    let stock = acct_id(pool, org_id, "3010").await?;
    let svc_rev = acct_id(pool, org_id, "4020").await?;
    let payroll = acct_id(pool, org_id, "6010").await?;
    let rent = acct_id(pool, org_id, "6020").await?;
    let cloud = acct_id(pool, org_id, "6030").await?;
    let prof_fees = acct_id(pool, org_id, "6040").await?;

    // 1. Opening capital in Jan 2026 -> posted, then Jan locked
    let je1 = JournalService::create(
        pool,
        ctx,
        org_id,
        CreateJournalRequest {
            transaction_date: NaiveDate::from_ymd_opt(2026, 1, 5).unwrap(),
            posting_date: Some(NaiveDate::from_ymd_opt(2026, 1, 5).unwrap()),
            period_id: None,
            currency_code: Some("USD".to_string()),
            exchange_rate: None,
            reference_number: Some("CAP-2026-01".to_string()),
            description: "Initial Paid-In Share Capital".to_string(),
            lines: vec![
                JournalLineInput {
                    account_id: cash,
                    description: Some("Capital deposit to operating bank".to_string()),
                    debit_amount: Decimal::new(25000000, 2),
                    credit_amount: Decimal::ZERO,
                },
                JournalLineInput {
                    account_id: stock,
                    description: Some("Common stock issued".to_string()),
                    debit_amount: Decimal::ZERO,
                    credit_amount: Decimal::new(25000000, 2),
                },
            ],
        },
    )
    .await?;
    JournalService::approve(pool, ctx, org_id, je1.entry.id).await?;
    JournalService::post(pool, ctx, org_id, je1.entry.id).await?;
    if let Some(jan) = periods.first() {
        AccountingPeriodService::lock(pool, ctx, org_id, jan.id).await?;
    }

    // 2. Dec 2026 Consulting Revenue
    let je2 = JournalService::create(
        pool,
        ctx,
        org_id,
        CreateJournalRequest {
            transaction_date: NaiveDate::from_ymd_opt(2026, 12, 10).unwrap(),
            posting_date: Some(NaiveDate::from_ymd_opt(2026, 12, 10).unwrap()),
            period_id: None,
            currency_code: Some("USD".to_string()),
            exchange_rate: None,
            reference_number: Some("INV-2026-104".to_string()),
            description: "Enterprise Advisory Retainer - Q4".to_string(),
            lines: vec![
                JournalLineInput {
                    account_id: ar,
                    description: Some("Receivable from enterprise client".to_string()),
                    debit_amount: Decimal::new(4500000, 2),
                    credit_amount: Decimal::ZERO,
                },
                JournalLineInput {
                    account_id: svc_rev,
                    description: Some("Consulting services recognized".to_string()),
                    debit_amount: Decimal::ZERO,
                    credit_amount: Decimal::new(4500000, 2),
                },
            ],
        },
    )
    .await?;
    JournalService::approve(pool, ctx, org_id, je2.entry.id).await?;
    JournalService::post(pool, ctx, org_id, je2.entry.id).await?;

    // 3. Dec 2026 Operating Expenses (compound 3-line entry)
    let je3 = JournalService::create(
        pool,
        ctx,
        org_id,
        CreateJournalRequest {
            transaction_date: NaiveDate::from_ymd_opt(2026, 12, 15).unwrap(),
            posting_date: Some(NaiveDate::from_ymd_opt(2026, 12, 15).unwrap()),
            period_id: None,
            currency_code: Some("USD".to_string()),
            exchange_rate: None,
            reference_number: Some("PAY-2026-12".to_string()),
            description: "December Payroll & Cloud Infrastructure".to_string(),
            lines: vec![
                JournalLineInput {
                    account_id: payroll,
                    description: Some("Engineering & finance salaries".to_string()),
                    debit_amount: Decimal::new(1850000, 2),
                    credit_amount: Decimal::ZERO,
                },
                JournalLineInput {
                    account_id: cloud,
                    description: Some("Production cloud hosting".to_string()),
                    debit_amount: Decimal::new(320000, 2),
                    credit_amount: Decimal::ZERO,
                },
                JournalLineInput {
                    account_id: cash,
                    description: Some("Cash disbursement".to_string()),
                    debit_amount: Decimal::ZERO,
                    credit_amount: Decimal::new(2170000, 2),
                },
            ],
        },
    )
    .await?;
    JournalService::approve(pool, ctx, org_id, je3.entry.id).await?;
    JournalService::post(pool, ctx, org_id, je3.entry.id).await?;

    // 4. Misbooked Rent entry -> posted & reversed
    let je4 = JournalService::create(
        pool,
        ctx,
        org_id,
        CreateJournalRequest {
            transaction_date: NaiveDate::from_ymd_opt(2026, 12, 18).unwrap(),
            posting_date: Some(NaiveDate::from_ymd_opt(2026, 12, 18).unwrap()),
            period_id: None,
            currency_code: Some("USD".to_string()),
            exchange_rate: None,
            reference_number: Some("ERR-RENT-01".to_string()),
            description: "Duplicate rent charge (to be reversed)".to_string(),
            lines: vec![
                JournalLineInput {
                    account_id: rent,
                    description: Some("Duplicate rent entry".to_string()),
                    debit_amount: Decimal::new(120000, 2),
                    credit_amount: Decimal::ZERO,
                },
                JournalLineInput {
                    account_id: cash,
                    description: Some("Cash out".to_string()),
                    debit_amount: Decimal::ZERO,
                    credit_amount: Decimal::new(120000, 2),
                },
            ],
        },
    )
    .await?;
    JournalService::approve(pool, ctx, org_id, je4.entry.id).await?;
    JournalService::post(pool, ctx, org_id, je4.entry.id).await?;
    JournalService::reverse(
        pool,
        ctx,
        org_id,
        je4.entry.id,
        ReverseJournalRequest {
            reversal_date: Some(NaiveDate::from_ymd_opt(2026, 12, 19).unwrap()),
            reason: Some("Duplicate charge reversed".to_string()),
        },
    )
    .await?;

    // 5. Draft accrual ready for user approval/posting in UI
    JournalService::create(
        pool,
        ctx,
        org_id,
        CreateJournalRequest {
            transaction_date: NaiveDate::from_ymd_opt(2026, 12, 26).unwrap(),
            posting_date: Some(NaiveDate::from_ymd_opt(2026, 12, 26).unwrap()),
            period_id: None,
            currency_code: Some("USD".to_string()),
            exchange_rate: None,
            reference_number: Some("ACCR-2026-12".to_string()),
            description: "Year-end external audit fee accrual (Draft)".to_string(),
            lines: vec![
                JournalLineInput {
                    account_id: prof_fees,
                    description: Some("Annual statutory audit accrual".to_string()),
                    debit_amount: Decimal::new(450000, 2),
                    credit_amount: Decimal::ZERO,
                },
                JournalLineInput {
                    account_id: accrued,
                    description: Some("Accrued audit liability".to_string()),
                    debit_amount: Decimal::ZERO,
                    credit_amount: Decimal::new(450000, 2),
                },
            ],
        },
    )
    .await?;

    Ok(())
}

async fn seed_uk_accounting(
    pool: &PgPool,
    ctx: &AuthContext,
    _tenant_id: Uuid,
    org_id: Uuid,
) -> anyhow::Result<()> {
    ChartOfAccountsService::apply_template(pool, ctx, org_id, "ifrs_standard").await?;
    AccountingPeriodService::generate_fiscal_year(
        pool,
        ctx,
        org_id,
        GenerateFiscalYearRequest { fiscal_year: 2026 },
    )
    .await?;

    let cash = acct_id(pool, org_id, "1010").await?;
    let cap = acct_id(pool, org_id, "3010").await?;
    let prod_rev = acct_id(pool, org_id, "4010").await?;

    let je1 = JournalService::create(
        pool,
        ctx,
        org_id,
        CreateJournalRequest {
            transaction_date: NaiveDate::from_ymd_opt(2026, 4, 2).unwrap(),
            posting_date: Some(NaiveDate::from_ymd_opt(2026, 4, 2).unwrap()),
            period_id: None,
            currency_code: Some("GBP".to_string()),
            exchange_rate: None,
            reference_number: Some("UK-CAP-01".to_string()),
            description: "UK Share Capital Funding".to_string(),
            lines: vec![
                JournalLineInput {
                    account_id: cash,
                    description: Some("GBP bank deposit".to_string()),
                    debit_amount: Decimal::new(12000000, 2),
                    credit_amount: Decimal::ZERO,
                },
                JournalLineInput {
                    account_id: cap,
                    description: Some("Ordinary shares allotted".to_string()),
                    debit_amount: Decimal::ZERO,
                    credit_amount: Decimal::new(12000000, 2),
                },
            ],
        },
    )
    .await?;
    JournalService::approve(pool, ctx, org_id, je1.entry.id).await?;
    JournalService::post(pool, ctx, org_id, je1.entry.id).await?;

    let je2 = JournalService::create(
        pool,
        ctx,
        org_id,
        CreateJournalRequest {
            transaction_date: NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
            posting_date: Some(NaiveDate::from_ymd_opt(2026, 12, 12).unwrap()),
            period_id: None,
            currency_code: Some("GBP".to_string()),
            exchange_rate: None,
            reference_number: Some("UK-SALE-09".to_string()),
            description: "UK SaaS License Sales".to_string(),
            lines: vec![
                JournalLineInput {
                    account_id: cash,
                    description: Some("Customer settlement".to_string()),
                    debit_amount: Decimal::new(2850000, 2),
                    credit_amount: Decimal::ZERO,
                },
                JournalLineInput {
                    account_id: prod_rev,
                    description: Some("IFRS 15 license revenue".to_string()),
                    debit_amount: Decimal::ZERO,
                    credit_amount: Decimal::new(2850000, 2),
                },
            ],
        },
    )
    .await?;
    JournalService::approve(pool, ctx, org_id, je2.entry.id).await?;
    JournalService::post(pool, ctx, org_id, je2.entry.id).await?;

    Ok(())
}

async fn seed_ap_ar(pool: &PgPool, ctx: &AuthContext, org_us_id: Uuid) -> anyhow::Result<()> {
    let prod_rev = acct_id(pool, org_us_id, "4010").await?;
    let consult_rev = acct_id(pool, org_us_id, "4020").await?;
    let cloud_exp = acct_id(pool, org_us_id, "6030").await?;
    let legal_exp = acct_id(pool, org_us_id, "6040").await?;

    let c1 = AccountsReceivableService::create_customer(
        pool,
        ctx,
        org_us_id,
        CreateCustomerRequest {
            code: "CUST-ENT".to_string(),
            name: "Horizon Enterprise Holdings".to_string(),
            legal_name: Some("Horizon Enterprise Holdings Inc.".to_string()),
            email: Some("ap@horizonenterprise.io".to_string()),
            phone: Some("+1-415-555-0182".to_string()),
            tax_id: Some("US-91-442190".to_string()),
            billing_address: Some("500 Market St, San Francisco, CA".to_string()),
            currency_code: Some("USD".to_string()),
            payment_terms_days: Some(30),
            receivable_account_id: None,
            notes: Some("Annual platform customer".to_string()),
        },
    )
    .await?;

    let c2 = AccountsReceivableService::create_customer(
        pool,
        ctx,
        org_us_id,
        CreateCustomerRequest {
            code: "CUST-EUR".to_string(),
            name: "EuroTech Retail GmbH".to_string(),
            legal_name: Some("EuroTech Retail GmbH".to_string()),
            email: Some("finance@eurotech.de".to_string()),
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
        org_us_id,
        CreateInvoiceRequest {
            customer_id: c1.id,
            issue_date: NaiveDate::from_ymd_opt(2026, 12, 10).unwrap(),
            due_date: Some(NaiveDate::from_ymd_opt(2027, 1, 9).unwrap()),
            currency_code: Some("USD".to_string()),
            exchange_rate: None,
            reference_number: Some("PO-HOR-2026-44".to_string()),
            notes: Some("Q4 Enterprise License & Onboarding".to_string()),
            receivable_account_id: None,
            lines: vec![
                InvoiceLineInput {
                    description: "Annual Enterprise Platform Subscription".to_string(),
                    quantity: Decimal::ONE,
                    unit_price: Decimal::new(800000, 2),
                    tax_rate: Decimal::new(5, 0),
                    tax_code_id: None,
                    inventory_item_id: None,
                    revenue_account_id: prod_rev,
                },
                InvoiceLineInput {
                    description: "Dedicated Architecture Advisory".to_string(),
                    quantity: Decimal::new(10, 0),
                    unit_price: Decimal::new(20000, 2),
                    tax_rate: Decimal::ZERO,
                    tax_code_id: None,
                    inventory_item_id: None,
                    revenue_account_id: consult_rev,
                },
            ],
        },
    )
    .await?;
    AccountsReceivableService::approve_invoice(pool, ctx, org_us_id, inv1.invoice.id).await?;
    AccountsReceivableService::send_invoice(pool, ctx, org_us_id, inv1.invoice.id).await?;
    AccountsReceivableService::record_payment(
        pool,
        ctx,
        org_us_id,
        inv1.invoice.id,
        RecordInvoicePaymentRequest {
            payment_date: NaiveDate::from_ymd_opt(2026, 12, 18).unwrap(),
            amount: Decimal::new(500000, 2),
            cash_account_id: None,
            exchange_rate: None,
            payment_method: Some("bank_transfer".to_string()),
            reference: Some("WIRE-HOR-5000".to_string()),
            notes: Some("Partial milestone payment".to_string()),
        },
    )
    .await?;

    // Draft multi-currency EUR invoice ready for user approval/sending in UI
    AccountsReceivableService::create_invoice(
        pool,
        ctx,
        org_us_id,
        CreateInvoiceRequest {
            customer_id: c2.id,
            issue_date: NaiveDate::from_ymd_opt(2026, 12, 22).unwrap(),
            due_date: Some(NaiveDate::from_ymd_opt(2027, 1, 6).unwrap()),
            currency_code: Some("EUR".to_string()),
            exchange_rate: None,
            reference_number: Some("EU-PO-77".to_string()),
            notes: Some("Draft EU advisory invoice awaiting approval".to_string()),
            receivable_account_id: None,
            lines: vec![InvoiceLineInput {
                description: "EU Compliance & Multi-Entity Setup".to_string(),
                quantity: Decimal::new(1, 0),
                unit_price: Decimal::new(450000, 2),
                tax_rate: Decimal::new(19, 0),
                tax_code_id: None,
                inventory_item_id: None,
                revenue_account_id: consult_rev,
            }],
        },
    )
    .await?;

    let s1 = AccountsPayableService::create_supplier(
        pool,
        ctx,
        org_us_id,
        CreateSupplierRequest {
            code: "SUP-AWS".to_string(),
            name: "Stratosphere Cloud Infrastructure".to_string(),
            legal_name: Some("Stratosphere Cloud Inc.".to_string()),
            email: Some("billing@stratospherecloud.com".to_string()),
            phone: None,
            tax_id: Some("US-EIN-551920".to_string()),
            billing_address: Some("Seattle, WA".to_string()),
            currency_code: Some("USD".to_string()),
            payment_terms_days: Some(15),
            payable_account_id: None,
            default_expense_account_id: Some(cloud_exp),
            notes: Some("Primary cloud hosting provider".to_string()),
        },
    )
    .await?;

    let s2 = AccountsPayableService::create_supplier(
        pool,
        ctx,
        org_us_id,
        CreateSupplierRequest {
            code: "SUP-LAW".to_string(),
            name: "Meridian Corporate Counsel LLP".to_string(),
            legal_name: Some("Meridian Corporate Counsel LLP".to_string()),
            email: Some("accounts@meridiancounsel.com".to_string()),
            phone: None,
            tax_id: Some("US-EIN-772819".to_string()),
            billing_address: Some("New York, NY".to_string()),
            currency_code: Some("USD".to_string()),
            payment_terms_days: Some(30),
            payable_account_id: None,
            default_expense_account_id: Some(legal_exp),
            notes: None,
        },
    )
    .await?;

    let bill1 = AccountsPayableService::create_bill(
        pool,
        ctx,
        org_us_id,
        CreateBillRequest {
            supplier_id: s1.id,
            supplier_invoice_number: Some("SC-2026-1201".to_string()),
            issue_date: NaiveDate::from_ymd_opt(2026, 12, 5).unwrap(),
            due_date: Some(NaiveDate::from_ymd_opt(2026, 12, 20).unwrap()),
            currency_code: Some("USD".to_string()),
            exchange_rate: None,
            notes: Some("Production PostgreSQL & compute cluster".to_string()),
            payable_account_id: None,
            lines: vec![BillLineInput {
                description: "December Production Hosting & Storage".to_string(),
                quantity: Decimal::ONE,
                unit_price: Decimal::new(180000, 2),
                tax_rate: Decimal::ZERO,
                tax_code_id: None,
                inventory_item_id: None,
                expense_account_id: cloud_exp,
            }],
        },
    )
    .await?;
    AccountsPayableService::approve_bill(pool, ctx, org_us_id, bill1.bill.id).await?;
    AccountsPayableService::pay_bill(
        pool,
        ctx,
        org_us_id,
        bill1.bill.id,
        PayBillRequest {
            payment_date: NaiveDate::from_ymd_opt(2026, 12, 19).unwrap(),
            amount: Decimal::new(180000, 2),
            cash_account_id: None,
            exchange_rate: None,
            payment_method: Some("bank_transfer".to_string()),
            reference: Some("ACH-CLOUD-1201".to_string()),
            notes: Some("Paid in full".to_string()),
        },
    )
    .await?;

    // Approved unpaid bill ready for user payment in UI
    let bill2 = AccountsPayableService::create_bill(
        pool,
        ctx,
        org_us_id,
        CreateBillRequest {
            supplier_id: s2.id,
            supplier_invoice_number: Some("MER-904".to_string()),
            issue_date: NaiveDate::from_ymd_opt(2026, 12, 16).unwrap(),
            due_date: Some(NaiveDate::from_ymd_opt(2027, 1, 15).unwrap()),
            currency_code: Some("USD".to_string()),
            exchange_rate: None,
            notes: Some("Q4 international entity incorporation & audit review".to_string()),
            payable_account_id: None,
            lines: vec![BillLineInput {
                description: "International Legal Retainer & Tax Filing".to_string(),
                quantity: Decimal::ONE,
                unit_price: Decimal::new(320000, 2),
                tax_rate: Decimal::new(5, 0),
                tax_code_id: None,
                inventory_item_id: None,
                expense_account_id: legal_exp,
            }],
        },
    )
    .await?;
    AccountsPayableService::approve_bill(pool, ctx, org_us_id, bill2.bill.id).await?;

    Ok(())
}

async fn seed_banking(pool: &PgPool, ctx: &AuthContext, org_us_id: Uuid) -> anyhow::Result<()> {
    let cash_gl = acct_id(pool, org_us_id, "1010").await?;

    let checking = BankingService::create_bank_account(
        pool,
        ctx,
        org_us_id,
        CreateBankAccountRequest {
            account_name: "US Operating Checking".to_string(),
            account_code: "APEX-CHK-USD".to_string(),
            bank_name: "Mercury Business Bank".to_string(),
            account_number_last4: Some("4821".to_string()),
            currency_code: Some("USD".to_string()),
            gl_account_id: Some(cash_gl),
            opening_balance: Some(Decimal::ZERO),
        },
    )
    .await?;

    BankingService::import_transactions(
        pool,
        ctx,
        org_us_id,
        checking.id,
        ImportBankTransactionsRequest {
            transactions: Some(vec![
                BankTransactionInput {
                    transaction_date: NaiveDate::from_ymd_opt(2026, 12, 18).unwrap(),
                    description: "Horizon Enterprise Wire Receipt".to_string(),
                    amount: Decimal::new(500000, 2),
                    reference: Some("WIRE-HOR-5000".to_string()),
                    external_id: Some("stmt-apex-01".to_string()),
                },
                BankTransactionInput {
                    transaction_date: NaiveDate::from_ymd_opt(2026, 12, 19).unwrap(),
                    description: "Stratosphere Cloud Hosting ACH".to_string(),
                    amount: Decimal::new(-180000, 2),
                    reference: Some("ACH-CLOUD-1201".to_string()),
                    external_id: Some("stmt-apex-02".to_string()),
                },
                BankTransactionInput {
                    transaction_date: NaiveDate::from_ymd_opt(2026, 12, 24).unwrap(),
                    description: "Monthly Wire Maintenance Fee".to_string(),
                    amount: Decimal::new(-2500, 2),
                    reference: Some("FEE-DEC-26".to_string()),
                    external_id: Some("stmt-apex-03".to_string()),
                },
            ]),
            csv_content: None,
        },
    )
    .await?;

    let recon = BankingService::start_reconciliation(
        pool,
        ctx,
        org_us_id,
        StartReconciliationRequest {
            bank_account_id: checking.id,
            statement_start_date: NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
            statement_end_date: NaiveDate::from_ymd_opt(2026, 12, 31).unwrap(),
            statement_ending_balance: Decimal::new(317500, 2),
            opening_balance: Some(Decimal::ZERO),
            notes: Some("December 2026 bank reconciliation workspace".to_string()),
        },
    )
    .await?;

    BankingService::auto_match(pool, ctx, org_us_id, recon.reconciliation.id).await?;

    Ok(())
}

async fn seed_inventory(pool: &PgPool, ctx: &AuthContext, org_us_id: Uuid) -> anyhow::Result<()> {
    let hw_sku = InventoryService::create_item(
        pool,
        ctx,
        org_us_id,
        CreateInventoryItemRequest {
            sku: "SKU-HW-APX01".to_string(),
            name: "Apex Edge AI Appliance".to_string(),
            description: Some("Rackmount AI accounting inference node".to_string()),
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
        org_us_id,
        hw_sku.id,
        RecordStockMovementRequest {
            movement_type: "purchase_receipt".to_string(),
            movement_date: NaiveDate::from_ymd_opt(2026, 12, 5).unwrap(),
            quantity: Decimal::new(12, 0),
            unit_cost: Some(Decimal::new(115000, 2)),
            reference: Some("PO-INV-1001".to_string()),
            notes: Some("Initial hardware batch receipt".to_string()),
            offset_account_id: None,
        },
    )
    .await?;

    InventoryService::record_movement(
        pool,
        ctx,
        org_us_id,
        hw_sku.id,
        RecordStockMovementRequest {
            movement_type: "sale_issue".to_string(),
            movement_date: NaiveDate::from_ymd_opt(2026, 12, 14).unwrap(),
            quantity: Decimal::new(3, 0),
            unit_cost: None,
            reference: Some("SO-4402".to_string()),
            notes: Some("Enterprise customer hardware fulfillment".to_string()),
            offset_account_id: None,
        },
    )
    .await?;

    let token_sku = InventoryService::create_item(
        pool,
        ctx,
        org_us_id,
        CreateInventoryItemRequest {
            sku: "SKU-SEC-YUBI".to_string(),
            name: "Enterprise Hardware Security Key".to_string(),
            description: Some("FIDO2 MFA token provisioned for client treasurers".to_string()),
            unit_of_measure: Some("unit".to_string()),
            valuation_method: Some("weighted_average".to_string()),
            sale_price: Some(Decimal::new(7500, 2)),
            reorder_point: Some(Decimal::new(25, 0)),
            inventory_account_id: None,
            cogs_account_id: None,
        },
    )
    .await?;

    InventoryService::record_movement(
        pool,
        ctx,
        org_us_id,
        token_sku.id,
        RecordStockMovementRequest {
            movement_type: "purchase_receipt".to_string(),
            movement_date: NaiveDate::from_ymd_opt(2026, 12, 8).unwrap(),
            quantity: Decimal::new(20, 0),
            unit_cost: Some(Decimal::new(3800, 2)),
            reference: Some("PO-SEC-204".to_string()),
            notes: Some("Low-stock alert demonstration item".to_string()),
            offset_account_id: None,
        },
    )
    .await?;

    Ok(())
}

async fn seed_payroll(pool: &PgPool, ctx: &AuthContext, org_us_id: Uuid) -> anyhow::Result<()> {
    let _e1 = PayrollService::create_employee(
        pool,
        ctx,
        org_us_id,
        CreateEmployeeRequest {
            employee_code: "EMP-1001".to_string(),
            full_name: "Elena Rostova".to_string(),
            email: Some("elena.rostova@apexglobal.io".to_string()),
            department: Some("Executive".to_string()),
            job_title: Some("Chief Financial Officer".to_string()),
            pay_frequency: Some("monthly".to_string()),
            currency_code: Some("USD".to_string()),
            base_salary: Decimal::new(1450000, 2),
            tax_rate_percent: Some(Decimal::new(24, 0)),
            deduction_amount: Some(Decimal::new(35000, 2)),
            employer_tax_rate_percent: Some(Decimal::new(765, 2)),
            expense_account_id: None,
            hired_at: Some(NaiveDate::from_ymd_opt(2024, 2, 1).unwrap()),
        },
    )
    .await?;

    let _e2 = PayrollService::create_employee(
        pool,
        ctx,
        org_us_id,
        CreateEmployeeRequest {
            employee_code: "EMP-1002".to_string(),
            full_name: "Maya Lin".to_string(),
            email: Some("maya.lin@apexglobal.io".to_string()),
            department: Some("Finance".to_string()),
            job_title: Some("VP Finance & Controller".to_string()),
            pay_frequency: Some("monthly".to_string()),
            currency_code: Some("USD".to_string()),
            base_salary: Decimal::new(1120000, 2),
            tax_rate_percent: Some(Decimal::new(21, 0)),
            deduction_amount: Some(Decimal::new(25000, 2)),
            employer_tax_rate_percent: Some(Decimal::new(765, 2)),
            expense_account_id: None,
            hired_at: Some(NaiveDate::from_ymd_opt(2024, 5, 15).unwrap()),
        },
    )
    .await?;

    let run = PayrollService::create_run(
        pool,
        ctx,
        org_us_id,
        CreatePayrollRunRequest {
            period_start: NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
            period_end: NaiveDate::from_ymd_opt(2026, 12, 31).unwrap(),
            pay_date: NaiveDate::from_ymd_opt(2026, 12, 31).unwrap(),
            pay_frequency: Some("monthly".to_string()),
            notes: Some("December 2026 Executive & Finance Monthly Payroll".to_string()),
            expense_account_id: None,
            payable_account_id: None,
            tax_liability_account_id: None,
            employees: None,
        },
    )
    .await?;

    let approved = PayrollService::approve_run(pool, ctx, org_us_id, run.run.id).await?;
    PayrollService::pay_run(
        pool,
        ctx,
        org_us_id,
        approved.run.id,
        PayPayrollRunRequest {
            cash_account_id: None,
            payment_date: Some(NaiveDate::from_ymd_opt(2026, 12, 31).unwrap()),
        },
    )
    .await?;

    Ok(())
}

async fn seed_taxation(
    pool: &PgPool,
    ctx: &AuthContext,
    tenant_id: Uuid,
    org_us_id: Uuid,
    org_uk_id: Uuid,
) -> anyhow::Result<()> {
    TaxationService::bootstrap_country_taxes(pool, ctx, org_us_id, Some("US")).await?;
    TaxationService::bootstrap_country_taxes(pool, ctx, org_uk_id, Some("GB")).await?;

    if let Some(org_in_id) = sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM organizations WHERE tenant_id = $1 AND code = 'APEX-IN'",
    )
    .bind(tenant_id)
    .fetch_optional(pool)
    .await?
    {
        TaxationService::bootstrap_country_taxes(pool, ctx, org_in_id, Some("IN")).await?;
    }

    TaxationService::generate_return(
        pool,
        ctx,
        org_us_id,
        GenerateTaxReturnRequest {
            period_start: NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
            period_end: NaiveDate::from_ymd_opt(2026, 12, 31).unwrap(),
            notes: Some("December 2026 Sales & Use Tax Return (Ready to File)".to_string()),
        },
    )
    .await?;

    Ok(())
}

async fn seed_commercial(pool: &PgPool, ctx: &AuthContext, org_us_id: Uuid) -> anyhow::Result<()> {
    let customer_id: Uuid = sqlx::query_scalar(
        "SELECT id FROM customers WHERE organization_id = $1 ORDER BY created_at ASC LIMIT 1",
    )
    .bind(org_us_id)
    .fetch_one(pool)
    .await?;

    let supplier_id: Uuid = sqlx::query_scalar(
        "SELECT id FROM suppliers WHERE organization_id = $1 ORDER BY created_at ASC LIMIT 1",
    )
    .bind(org_us_id)
    .fetch_one(pool)
    .await?;

    let rev_acct: Uuid = sqlx::query_scalar(
        "SELECT id FROM chart_of_accounts WHERE organization_id = $1 AND code = '4020' LIMIT 1",
    )
    .bind(org_us_id)
    .fetch_one(pool)
    .await?;

    let exp_acct: Uuid = sqlx::query_scalar(
        "SELECT id FROM chart_of_accounts WHERE organization_id = $1 AND code = '6030' LIMIT 1",
    )
    .bind(org_us_id)
    .fetch_one(pool)
    .await?;

    let q1 = CommercialService::create_quote(
        pool,
        ctx,
        org_us_id,
        CreateQuoteRequest {
            customer_id,
            reference_number: Some("RFP-2026-Q4-01".to_string()),
            issue_date: NaiveDate::from_ymd_opt(2026, 12, 10).unwrap(),
            expiry_date: Some(NaiveDate::from_ymd_opt(2027, 1, 15).unwrap()),
            currency_code: Some("USD".to_string()),
            exchange_rate: None,
            notes: Some("Annual Enterprise AI Accounting Expansion Quote".to_string()),
            lines: vec![QuoteLineInput {
                description: "Enterprise Multi-Entity Advisory Package".to_string(),
                quantity: Decimal::from(10),
                unit_price: Decimal::new(45000, 2),
                tax_rate: Decimal::ZERO,
                tax_code_id: None,
                revenue_account_id: rev_acct,
                inventory_item_id: None,
            }],
        },
    )
    .await?;
    CommercialService::transition_quote(pool, ctx, org_us_id, q1.quote.id, "accept").await?;

    let po1 = CommercialService::create_purchase_order(
        pool,
        ctx,
        org_us_id,
        CreatePurchaseOrderRequest {
            supplier_id,
            reference_number: Some("REQ-CLOUD-2026-88".to_string()),
            issue_date: NaiveDate::from_ymd_opt(2026, 12, 12).unwrap(),
            expected_date: Some(NaiveDate::from_ymd_opt(2026, 12, 28).unwrap()),
            currency_code: Some("USD".to_string()),
            exchange_rate: None,
            notes: Some("Q1 2027 Dedicated Cloud Infrastructure Capacity PO".to_string()),
            lines: vec![PurchaseOrderLineInput {
                description: "Dedicated PostgreSQL & GPU Compute Cluster".to_string(),
                quantity: Decimal::from(1),
                unit_price: Decimal::new(320000, 2),
                tax_rate: Decimal::ZERO,
                tax_code_id: None,
                expense_account_id: exp_acct,
                inventory_item_id: None,
            }],
        },
    )
    .await?;
    CommercialService::approve_purchase_order(pool, ctx, org_us_id, po1.purchase_order.id).await?;

    let cn1 = CommercialService::create_credit_note(
        pool,
        ctx,
        org_us_id,
        CreateCreditNoteRequest {
            credit_type: "sales_credit".to_string(),
            customer_id: Some(customer_id),
            supplier_id: None,
            invoice_id: None,
            bill_id: None,
            reference_number: Some("ADJ-SLA-2026".to_string()),
            issue_date: NaiveDate::from_ymd_opt(2026, 12, 18).unwrap(),
            currency_code: Some("USD".to_string()),
            exchange_rate: None,
            reason: Some("Customer volume tier rebate credit".to_string()),
            control_account_id: None,
            lines: vec![CreditNoteLineInput {
                description: "Volume tier rebate allowance".to_string(),
                quantity: Decimal::ONE,
                unit_price: Decimal::new(50000, 2),
                tax_rate: Decimal::ZERO,
                tax_code_id: None,
                account_id: rev_acct,
            }],
        },
    )
    .await?;
    let cn1_app =
        CommercialService::approve_credit_note(pool, ctx, org_us_id, cn1.credit_note.id).await?;

    if let Some(open_inv_id) = sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM invoices WHERE organization_id = $1 AND customer_id = $2 AND status IN ('approved', 'sent', 'partially_paid') AND (total_amount - amount_paid) >= 500 ORDER BY issue_date ASC LIMIT 1",
    )
    .bind(org_us_id)
    .bind(customer_id)
    .fetch_optional(pool)
    .await?
    {
        CommercialService::apply_credit_note(
            pool,
            ctx,
            org_us_id,
            cn1_app.credit_note.id,
            ApplyCreditNoteRequest {
                target_id: open_inv_id,
                amount: Decimal::new(50000, 2),
                applied_date: Some(NaiveDate::from_ymd_opt(2026, 12, 19).unwrap()),
            },
        )
        .await?;
    }

    Ok(())
}

async fn seed_automation_rules(
    pool: &PgPool,
    ctx: &AuthContext,
    org_us_id: Uuid,
) -> anyhow::Result<()> {
    let fee_acct = acct_id(pool, org_us_id, "6900").await?;
    let cloud_acct = acct_id(pool, org_us_id, "6030").await?;
    let rev_acct = acct_id(pool, org_us_id, "4020").await?;

    BankingService::create_bank_rule(
        pool,
        ctx,
        org_us_id,
        CreateBankRuleRequest {
            name: "Bank Service & Wire Charges".to_string(),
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

    BankingService::create_bank_rule(
        pool,
        ctx,
        org_us_id,
        CreateBankRuleRequest {
            name: "Stratosphere Cloud Hosting Debit".to_string(),
            priority: Some(20),
            direction: Some("outflow".to_string()),
            match_field: Some("description".to_string()),
            match_operator: Some("contains".to_string()),
            match_value: "STRATOSPHERE".to_string(),
            min_amount: None,
            max_amount: None,
            target_account_id: cloud_acct,
            tax_code_id: None,
            auto_create_journal: Some(true),
        },
    )
    .await?;

    let customer_id: Uuid = sqlx::query_scalar(
        "SELECT id FROM customers WHERE organization_id = $1 ORDER BY created_at ASC LIMIT 1",
    )
    .bind(org_us_id)
    .fetch_one(pool)
    .await?;

    let supplier_id: Uuid = sqlx::query_scalar(
        "SELECT id FROM suppliers WHERE organization_id = $1 ORDER BY created_at ASC LIMIT 1",
    )
    .bind(org_us_id)
    .fetch_one(pool)
    .await?;

    RecurringService::create_template(
        pool,
        ctx,
        org_us_id,
        CreateRecurringTemplateRequest {
            name: "Monthly Enterprise Platform License".to_string(),
            template_type: "invoice".to_string(),
            customer_id: Some(customer_id),
            supplier_id: None,
            frequency: "monthly".to_string(),
            start_date: NaiveDate::from_ymd_opt(2027, 1, 1).unwrap(),
            end_date: None,
            auto_approve: Some(true),
            currency_code: Some("USD".to_string()),
            notes: Some("Automated monthly subscription invoice".to_string()),
            lines: vec![RecurringTemplateLine {
                description: "Enterprise AI Ledger SaaS License".to_string(),
                quantity: Decimal::ONE,
                unit_price: Decimal::new(250000, 2),
                tax_rate: Decimal::ZERO,
                tax_code_id: None,
                account_id: rev_acct,
                inventory_item_id: None,
            }],
        },
    )
    .await?;

    RecurringService::create_template(
        pool,
        ctx,
        org_us_id,
        CreateRecurringTemplateRequest {
            name: "Monthly Managed Cloud Hosting".to_string(),
            template_type: "bill".to_string(),
            customer_id: None,
            supplier_id: Some(supplier_id),
            frequency: "monthly".to_string(),
            start_date: NaiveDate::from_ymd_opt(2027, 1, 1).unwrap(),
            end_date: None,
            auto_approve: Some(false),
            currency_code: Some("USD".to_string()),
            notes: Some("Recurring vendor cloud hosting bill".to_string()),
            lines: vec![RecurringTemplateLine {
                description: "Monthly Kubernetes & PostgreSQL Cluster".to_string(),
                quantity: Decimal::ONE,
                unit_price: Decimal::new(180000, 2),
                tax_rate: Decimal::ZERO,
                tax_code_id: None,
                account_id: cloud_acct,
                inventory_item_id: None,
            }],
        },
    )
    .await?;

    Ok(())
}

async fn seed_assets_and_budgets(
    pool: &PgPool,
    ctx: &AuthContext,
    org_us_id: Uuid,
) -> anyhow::Result<()> {
    let cash_acct = acct_id(pool, org_us_id, "1010").await?;
    let rev_acct = acct_id(pool, org_us_id, "4020").await?;
    let exp_acct = acct_id(pool, org_us_id, "6030").await?;

    FixedAssetsService::register_asset(
        pool,
        ctx,
        org_us_id,
        RegisterFixedAssetRequest {
            asset_code: "FA-HQ-2026-01".to_string(),
            name: "Enterprise Compute & Office Workstation Fleet".to_string(),
            category: Some("Computer Hardware".to_string()),
            purchase_date: NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
            in_service_date: Some(NaiveDate::from_ymd_opt(2026, 12, 1).unwrap()),
            purchase_cost: Decimal::new(1800000, 2),
            salvage_value: Some(Decimal::ZERO),
            useful_life_months: 36,
            depreciation_method: Some("straight_line".to_string()),
            asset_account_id: None,
            depreciation_expense_account_id: None,
            accumulated_depreciation_account_id: None,
            acquisition_offset_account_id: Some(cash_acct),
        },
    )
    .await?;

    FixedAssetsService::run_depreciation(
        pool,
        ctx,
        org_us_id,
        RunDepreciationRequest {
            depreciation_date: NaiveDate::from_ymd_opt(2026, 12, 31).unwrap(),
        },
    )
    .await?;

    BudgetsService::create_budget(
        pool,
        ctx,
        org_us_id,
        CreateBudgetRequest {
            name: "FY2026 Board Operating Plan".to_string(),
            fiscal_year: 2026,
            notes: Some("Annual Q4/Full-Year Revenue & Cloud Operating Budget".to_string()),
            lines: vec![
                BudgetLineInput {
                    account_id: rev_acct,
                    month_index: 12,
                    budget_amount: Decimal::new(1500000, 2),
                },
                BudgetLineInput {
                    account_id: exp_acct,
                    month_index: 12,
                    budget_amount: Decimal::new(500000, 2),
                },
            ],
        },
    )
    .await?;

    Ok(())
}

async fn seed_documents(
    pool: &PgPool,
    config: &AppConfig,
    ctx: &AuthContext,
    org_id: Uuid,
) -> anyhow::Result<()> {
    let invoice_text = "\
SUPPLIER INVOICE
CloudScale Infrastructure Inc.
Tax ID: US-94-3829104
Invoice Number: INV-OCR-9042
Invoice Date: 2026-12-15
Due Date: 2027-01-14
Currency: USD

Description                        Qty    Unit Price    Amount
Cloud Compute Cluster                2        500.00   1000.00
Managed PostgreSQL Backups           1        250.00    250.00

Subtotal: 1250.00
Tax (8%): 100.00
Total Amount: 1350.00
";

    accounting_backend::modules::documents::service::DocumentsService::store_uploaded_bytes(
        pool,
        config,
        ctx,
        org_id,
        "cloudscale_inv_ocr_9042.txt",
        Some("text/plain"),
        Some("supplier_invoice"),
        invoice_text.as_bytes().to_vec(),
        true,
    )
    .await?;

    Ok(())
}

async fn seed_vouchers_and_debit_notes(
    pool: &PgPool,
    ctx: &AuthContext,
    org_id: Uuid,
) -> anyhow::Result<()> {
    use accounting_backend::modules::commercial::model::{
        CreateDebitNoteRequest, DebitNoteLineInput,
    };
    use accounting_backend::modules::vouchers::{
        model::CreatePaymentVoucherRequest, service::VouchersService,
    };

    let sup_id: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM suppliers WHERE organization_id = $1 AND is_active = TRUE ORDER BY created_at ASC LIMIT 1",
    )
    .bind(org_id)
    .fetch_optional(pool)
    .await?;

    let cash_id: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM chart_of_accounts WHERE organization_id = $1 AND code = '1010' LIMIT 1",
    )
    .bind(org_id)
    .fetch_optional(pool)
    .await?;

    let rev_id: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM chart_of_accounts WHERE organization_id = $1 AND code = '4010' LIMIT 1",
    )
    .bind(org_id)
    .fetch_optional(pool)
    .await?;

    let exp_id: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM chart_of_accounts WHERE organization_id = $1 AND code = '6030' LIMIT 1",
    )
    .bind(org_id)
    .fetch_optional(pool)
    .await?;

    if let (Some(sid), Some(exp)) = (sup_id, exp_id) {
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
                reference_number: Some("DN-REF-2026".to_string()),
                issue_date: NaiveDate::from_ymd_opt(2026, 12, 18).unwrap(),
                currency_code: Some("USD".to_string()),
                exchange_rate: None,
                reason: Some("Hardware unit return credit adjustment".to_string()),
                control_account_id: None,
                lines: vec![DebitNoteLineInput {
                    description: "Returned cloud rack switch unit".to_string(),
                    quantity: Decimal::ONE,
                    unit_price: Decimal::new(25000, 2),
                    tax_rate: Decimal::ZERO,
                    tax_code_id: None,
                    account_id: exp,
                }],
            },
        )
        .await?;
        CommercialService::approve_debit_note(pool, ctx, org_id, dn.debit_note.id).await?;
    }

    if let (Some(cash), Some(rev), Some(exp)) = (cash_id, rev_id, exp_id) {
        VouchersService::create_payment_voucher(
            pool,
            ctx,
            org_id,
            CreatePaymentVoucherRequest {
                payment_type: "customer_receipt".to_string(),
                payment_date: NaiveDate::from_ymd_opt(2026, 12, 19).unwrap(),
                amount: Decimal::new(45000, 2),
                currency_code: Some("USD".to_string()),
                exchange_rate: None,
                cash_account_id: Some(cash),
                invoice_id: None,
                bill_id: None,
                customer_id: None,
                supplier_id: None,
                offset_account_id: Some(rev),
                payment_method: Some("bank_transfer".to_string()),
                reference: Some("RCP-DEMO-01".to_string()),
                notes: Some("Direct workshop training receipt voucher".to_string()),
            },
        )
        .await?;

        VouchersService::create_payment_voucher(
            pool,
            ctx,
            org_id,
            CreatePaymentVoucherRequest {
                payment_type: "supplier_payment".to_string(),
                payment_date: NaiveDate::from_ymd_opt(2026, 12, 19).unwrap(),
                amount: Decimal::new(12000, 2),
                currency_code: Some("USD".to_string()),
                exchange_rate: None,
                cash_account_id: Some(cash),
                invoice_id: None,
                bill_id: None,
                customer_id: None,
                supplier_id: None,
                offset_account_id: Some(exp),
                payment_method: Some("card".to_string()),
                reference: Some("PAY-DEMO-01".to_string()),
                notes: Some("Direct courier dispatch payment voucher".to_string()),
            },
        )
        .await?;
    }

    Ok(())
}

async fn seed_zoho_suite(pool: &PgPool, ctx: &AuthContext, org_id: Uuid) -> anyhow::Result<()> {
    use accounting_backend::modules::{
        automation_compliance::{
            model::{CreatePortalTokenRequest, CreateWorkflowRuleRequest},
            service::AutomationComplianceService,
        },
        controls::{
            model::{CreateReportingTagRequest, CreateTagValueInput},
            service::ControlsService,
        },
        operations::{
            model::{CreateExpenseClaimRequest, CreatePriceListRequest, ExpenseClaimLineInput},
            service::OperationsService,
        },
        projects_orders::{
            model::{CreateProjectRequest, CreateRetainerRequest, LogTimeEntryRequest},
            service::ProjectsOrdersService,
        },
    };

    ControlsService::create_tag(
        pool,
        ctx,
        org_id,
        CreateReportingTagRequest {
            name: "Cost Center".into(),
            description: Some("Departmental P&L dimension".into()),
            is_mandatory: Some(false),
            initial_values: vec![
                CreateTagValueInput {
                    code: "ENG".into(),
                    label: "Cloud Engineering".into(),
                },
                CreateTagValueInput {
                    code: "GTM".into(),
                    label: "Sales & Marketing".into(),
                },
            ],
        },
    )
    .await?;

    OperationsService::create_price_list(
        pool,
        ctx,
        org_id,
        CreatePriceListRequest {
            name: "Enterprise Annual 10% Discount".into(),
            currency_code: Some("USD".into()),
            pricing_mode: Some("percentage".into()),
            markup_percent: Some(Decimal::new(-10, 0)),
            items: vec![],
        },
    )
    .await?;

    let cust_id: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM customers WHERE organization_id = $1 AND is_active = TRUE ORDER BY created_at ASC LIMIT 1",
    )
    .bind(org_id)
    .fetch_optional(pool)
    .await?;
    let exp_id: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM chart_of_accounts WHERE organization_id = $1 AND code = '6030' LIMIT 1",
    )
    .bind(org_id)
    .fetch_optional(pool)
    .await?;

    if let (Some(cid), Some(exp)) = (cust_id, exp_id) {
        let proj = ProjectsOrdersService::create_project(
            pool,
            ctx,
            org_id,
            CreateProjectRequest {
                code: "PRJ-CLOUD-26".into(),
                name: "Enterprise Cloud Migration".into(),
                customer_id: cid,
                billing_method: Some("hourly".into()),
                hourly_rate: Some(Decimal::new(22500, 2)),
                budget_hours: Some(Decimal::new(120, 0)),
                budget_amount: Some(Decimal::new(2700000, 2)),
                currency_code: Some("USD".into()),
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
                task_name: "Architecture & PostgreSQL Cutover".into(),
                staff_name: "Elena Rostova".into(),
                work_date: NaiveDate::from_ymd_opt(2026, 12, 20).unwrap(),
                hours: Decimal::new(65, 1),
                hourly_rate: None,
                billable: Some(true),
                notes: Some("Unbilled milestone sprint".into()),
            },
        )
        .await?;

        ProjectsOrdersService::create_retainer(
            pool,
            ctx,
            org_id,
            CreateRetainerRequest {
                customer_id: cid,
                project_id: Some(proj.id),
                issue_date: NaiveDate::from_ymd_opt(2026, 12, 10).unwrap(),
                currency_code: Some("USD".into()),
                exchange_rate: None,
                amount: Decimal::new(250000, 2),
                deposit_account_id: None,
                notes: Some("Phase 1 kickoff retainer deposit".into()),
            },
        )
        .await?;

        let claim = OperationsService::create_expense_claim(
            pool,
            ctx,
            org_id,
            CreateExpenseClaimRequest {
                employee_name: "Marcus Vance".into(),
                expense_date: NaiveDate::from_ymd_opt(2026, 12, 21).unwrap(),
                currency_code: Some("USD".into()),
                exchange_rate: None,
                is_billable: true,
                customer_id: Some(cid),
                markup_percent: Some(Decimal::ZERO),
                paid_through_account_id: None,
                notes: Some("Client onsite workshop travel".into()),
                lines: vec![ExpenseClaimLineInput {
                    description: "Flight & hotel travel reimbursement".into(),
                    category: Some("Travel".into()),
                    amount: Decimal::new(64000, 2),
                    tax_amount: Decimal::ZERO,
                    expense_account_id: exp,
                    tag_value_id: None,
                }],
            },
        )
        .await?;
        OperationsService::approve_expense_claim(pool, ctx, org_id, claim.claim.id).await?;

        AutomationComplianceService::create_portal_token(
            pool,
            ctx,
            org_id,
            CreatePortalTokenRequest {
                portal_type: "customer".into(),
                customer_id: Some(cid),
                supplier_id: None,
                label: Some("Customer Portal Preview".into()),
                expires_in_days: Some(90),
            },
        )
        .await?;
    }

    AutomationComplianceService::create_workflow_rule(
        pool,
        ctx,
        org_id,
        CreateWorkflowRuleRequest {
            name: "Flag High-Value Draft Bills (> $2,000)".into(),
            trigger_event: "bill_over_threshold".into(),
            threshold_amount: Some(Decimal::new(200000, 2)),
            overdue_days: None,
            action_type: "flag_approval".into(),
            webhook_url: None,
        },
    )
    .await?;

    Ok(())
}
