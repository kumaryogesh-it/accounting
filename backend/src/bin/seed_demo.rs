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
        organizations::{
            model::{CreateOrganizationRequest, UpdateOrganizationSettingsRequest},
            service::OrganizationService,
        },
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
    println!("Other roles:   manager@apexglobal.io, accountant@apexglobal.io, auditor@apexglobal.io, viewer@apexglobal.io / {}", DEMO_PASSWORD);
    println!(
        "Second tenant: nordic@nordicventures.io / {}",
        DEMO_PASSWORD
    );
    Ok(())
}

async fn seed_all(pool: &PgPool, config: &AppConfig) -> anyhow::Result<()> {
    let existing_admin: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM users WHERE email = 'admin@apexglobal.io'")
            .fetch_optional(pool)
            .await?;

    if existing_admin.is_some() {
        println!("Demo tenant 'Apex Global Holdings' already exists; skipping duplicate seed.");
        return Ok(());
    }

    // 1. Register primary demo tenant & org_admin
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

    let web_ctx = AuthContext {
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

    // 2. Add realistic team members across all RBAC roles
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
            &web_ctx,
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

    // 3. Create organizations via Web service
    let org_us = OrganizationService::create(
        pool,
        &web_ctx,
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
        },
    )
    .await?;

    let _org_uk = OrganizationService::create(
        pool,
        &web_ctx,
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
        },
    )
    .await?;

    let org_in = OrganizationService::create(
        pool,
        &web_ctx,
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
        },
    )
    .await?;

    let org_legacy = OrganizationService::create(
        pool,
        &web_ctx,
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
        },
    )
    .await?;

    OrganizationService::archive(pool, &web_ctx, org_legacy.organization.id).await?;

    // Grant viewer an accountant override specifically on APEX-IN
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

    // 4. Create scoped MCP tokens
    let cfo_token = AuthService::create_mcp_token(
        pool,
        &web_ctx,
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
        &web_ctx,
        CreateMcpTokenRequest {
            name: "US Operations Agent".to_string(),
            scopes: vec![
                "organization:list".to_string(),
                "organization:read".to_string(),
                "organization:update".to_string(),
            ],
            allowed_organization_ids: Some(vec![org_us.organization.id]),
            is_service_account: true,
            expires_in_days: Some(30),
        },
    )
    .await?;

    let revoked_tok = AuthService::create_mcp_token(
        pool,
        &web_ctx,
        CreateMcpTokenRequest {
            name: "Deprecated Sandbox Token".to_string(),
            scopes: vec!["tenant:read".to_string()],
            allowed_organization_ids: None,
            is_service_account: false,
            expires_in_days: Some(7),
        },
    )
    .await?;
    AuthService::revoke_mcp_token(pool, &web_ctx, revoked_tok.token.id).await?;

    // 5. Execute real MCP tool operations so the Audit Trail showcases MCP-native activity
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
            extra_settings: None,
        },
    )
    .await?;

    // Also record a sample login event for manager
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

    // 6. Seed a second independent tenant to verify isolation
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
        },
    )
    .await?;

    Ok(())
}
