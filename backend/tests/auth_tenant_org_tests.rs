mod common;

use axum::http::StatusCode;
use serde_json::json;
use uuid::Uuid;

use common::{register_tenant_admin, send_json, setup_test_app, unique_email};

#[tokio::test]
async fn test_system_health_readiness_and_openapi() {
    let (app, _pool) = setup_test_app().await;

    let (status, body) = send_json(&app, "GET", "/health", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ok");

    let (status, body) = send_json(&app, "GET", "/ready", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ready");

    let (status, spec) = send_json(&app, "GET", "/api-docs/openapi.json", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(spec["paths"]["/api/v1/organizations"].is_object());
    assert!(spec["paths"]["/api/v1/auth/login"].is_object());
}

#[tokio::test]
async fn test_auth_lifecycle_validation_logout_and_disabled_user() {
    let (app, pool) = setup_test_app().await;

    // Invalid registration payload -> 422
    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/auth/register",
        None,
        Some(json!({
            "email": "not-an-email",
            "password": "short",
            "full_name": "A",
            "tenant_name": "B"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    // Register valid user
    let email = unique_email("auth_user");
    let (status, reg) = send_json(
        &app,
        "POST",
        "/api/v1/auth/register",
        None,
        Some(json!({
            "email": email,
            "password": "Password123!",
            "full_name": "Auth Tester",
            "tenant_name": "Auth Workspace"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let access = reg["access_token"].as_str().unwrap().to_string();
    let refresh = reg["refresh_token"].as_str().unwrap().to_string();
    let user_id = Uuid::parse_str(reg["user"]["id"].as_str().unwrap()).unwrap();

    // Duplicate email -> 409 Conflict
    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/auth/register",
        None,
        Some(json!({
            "email": email,
            "password": "Password123!",
            "full_name": "Dup",
            "tenant_name": "Dup Workspace"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);

    // Wrong password -> 401
    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/auth/login",
        None,
        Some(json!({ "email": email, "password": "WrongPassword!" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // Unauthenticated /auth/me -> 401
    let (status, _) = send_json(&app, "GET", "/api/v1/auth/me", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // Authenticated /auth/me -> 200
    let (status, me) = send_json(&app, "GET", "/api/v1/auth/me", Some(&access), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(me["user"]["email"], email);
    assert!(!me["permissions"].as_array().unwrap().is_empty());

    // Refresh rotation
    let (status, rotated) = send_json(
        &app,
        "POST",
        "/api/v1/auth/refresh",
        None,
        Some(json!({ "refresh_token": refresh })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let refresh2 = rotated["refresh_token"].as_str().unwrap().to_string();
    assert_ne!(refresh, refresh2);

    // Replay old refresh token -> 401
    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/auth/refresh",
        None,
        Some(json!({ "refresh_token": refresh })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // Logout revokes refresh2
    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/auth/logout",
        None,
        Some(json!({ "refresh_token": refresh2 })),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/auth/refresh",
        None,
        Some(json!({ "refresh_token": refresh2 })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // Disabled user cannot log in
    sqlx::query("UPDATE users SET is_active = FALSE WHERE id = $1")
        .bind(user_id)
        .execute(&pool)
        .await
        .unwrap();

    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/auth/login",
        None,
        Some(json!({ "email": email, "password": "Password123!" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn test_tenants_organizations_settings_currencies_and_isolation() {
    let (app, _pool) = setup_test_app().await;

    let (token_a, _, _) = register_tenant_admin(&app, "org_a", "Alpha Group").await;
    let (token_b, _, _) = register_tenant_admin(&app, "org_b", "Beta Group").await;

    // Tenant get & update
    let (status, tenant) =
        send_json(&app, "GET", "/api/v1/tenants/current", Some(&token_a), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(tenant["name"], "Alpha Group");

    let (status, updated_tenant) = send_json(
        &app,
        "PATCH",
        "/api/v1/tenants/current",
        Some(&token_a),
        Some(json!({ "name": "Alpha Group Global", "settings": { "region": "EMEA" } })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated_tenant["name"], "Alpha Group Global");
    assert_eq!(updated_tenant["settings"]["region"], "EMEA");

    // Currencies list
    let (status, currencies) =
        send_json(&app, "GET", "/api/v1/currencies", Some(&token_a), None).await;
    assert_eq!(status, StatusCode::OK);
    let curr_arr = currencies.as_array().unwrap();
    assert!(curr_arr.iter().any(|c| c["code"] == "USD"));
    assert!(curr_arr.iter().any(|c| c["code"] == "EUR"));

    // Invalid currency rejected -> 422
    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/organizations",
        Some(&token_a),
        Some(json!({
            "name": "Bad Currency",
            "code": "BAD-CCY",
            "legal_name": "Bad Currency LLC",
            "country_code": "US",
            "functional_currency": "ZZZ"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    // Create two organizations in Tenant A
    let (status, org1) = send_json(
        &app,
        "POST",
        "/api/v1/organizations",
        Some(&token_a),
        Some(json!({
            "name": "Alpha US",
            "code": "ALPHA-US",
            "legal_name": "Alpha US Inc.",
            "tax_id": "US-99-1234",
            "country_code": "US",
            "functional_currency": "USD",
            "accounting_basis": "accrual",
            "accounting_framework": "us_gaap",
            "fiscal_year_start_month": 1
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let org1_id = org1["id"].as_str().unwrap().to_string();

    // Duplicate organization code in same tenant -> 409
    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/organizations",
        Some(&token_a),
        Some(json!({
            "name": "Alpha US Dup",
            "code": "ALPHA-US",
            "legal_name": "Alpha US Dup Inc.",
            "country_code": "US",
            "functional_currency": "USD"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);

    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/organizations",
        Some(&token_a),
        Some(json!({
            "name": "Alpha Europe",
            "code": "ALPHA-EU",
            "legal_name": "Alpha Europe GmbH",
            "country_code": "DE",
            "functional_currency": "EUR"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    // Search & filter organizations
    let (status, filtered) = send_json(
        &app,
        "GET",
        "/api/v1/organizations?search=Europe",
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(filtered["total"], 1);
    assert_eq!(filtered["items"][0]["code"], "ALPHA-EU");

    // Update org1 (including base/functional currency update + invalid currency validation)
    let (status, _) = send_json(
        &app,
        "PATCH",
        &format!("/api/v1/organizations/{}", org1_id),
        Some(&token_a),
        Some(json!({ "functional_currency": "ZZZ" })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    let (status, upd_org) = send_json(
        &app,
        "PATCH",
        &format!("/api/v1/organizations/{}", org1_id),
        Some(&token_a),
        Some(json!({ "name": "Alpha United States", "functional_currency": "INR" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(upd_org["name"], "Alpha United States");
    assert_eq!(upd_org["functional_currency"], "INR");

    // Get & update organization settings (confirm synced default reporting_currency)
    let (status, settings) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/settings", org1_id),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(settings["accounting_framework"], "us_gaap");
    assert_eq!(settings["reporting_currency"], "INR");

    let (status, upd_settings) = send_json(
        &app,
        "PATCH",
        &format!("/api/v1/organizations/{}/settings", org1_id),
        Some(&token_a),
        Some(json!({
            "default_language": "en",
            "timezone": "America/New_York",
            "fiscal_year_start_month": 4,
            "accounting_basis": "cash",
            "require_journal_approval": false
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(upd_settings["timezone"], "America/New_York");
    assert_eq!(upd_settings["fiscal_year_start_month"], 4);
    assert_eq!(upd_settings["accounting_basis"], "cash");
    assert_eq!(upd_settings["require_journal_approval"], false);

    // Tenant B isolation checks across GET/PATCH/settings/archive
    for (method, path) in [
        ("GET", format!("/api/v1/organizations/{}", org1_id)),
        ("PATCH", format!("/api/v1/organizations/{}", org1_id)),
        ("GET", format!("/api/v1/organizations/{}/settings", org1_id)),
        ("POST", format!("/api/v1/organizations/{}/archive", org1_id)),
    ] {
        let body = if method == "PATCH" {
            Some(json!({ "name": "Hijack" }))
        } else {
            None
        };
        let (st, _) = send_json(&app, method, &path, Some(&token_b), body).await;
        assert_eq!(
            st,
            StatusCode::NOT_FOUND,
            "{} {} leaked cross-tenant",
            method,
            path
        );
    }

    // Archive org1 and confirm updates to archived org are rejected (409)
    let (status, arch) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/archive", org1_id),
        Some(&token_a),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(arch["status"], "archived");

    let (status, _) = send_json(
        &app,
        "PATCH",
        &format!("/api/v1/organizations/{}", org1_id),
        Some(&token_a),
        Some(json!({ "name": "Cannot Modify Archived" })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn test_rbac_roles_org_overrides_and_audit_immutability() {
    let (app, pool) = setup_test_app().await;

    let (token_admin, _, reg_admin) = register_tenant_admin(&app, "rbac_admin", "RBAC Co").await;
    let tenant_id = Uuid::parse_str(reg_admin["tenant"]["id"].as_str().unwrap()).unwrap();

    // Roles & Permissions listing
    let (status, roles) =
        send_json(&app, "GET", "/api/v1/rbac/roles", Some(&token_admin), None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(roles.as_array().unwrap().len() >= 8);

    let (status, perms) = send_json(
        &app,
        "GET",
        "/api/v1/rbac/permissions",
        Some(&token_admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(perms
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["code"] == "audit:read"));

    // Create org
    let (status, org) = send_json(
        &app,
        "POST",
        "/api/v1/organizations",
        Some(&token_admin),
        Some(json!({
            "name": "RBAC Org",
            "code": "RBAC-1",
            "legal_name": "RBAC Org Ltd",
            "country_code": "GB",
            "functional_currency": "GBP"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let org_id = Uuid::parse_str(org["id"].as_str().unwrap()).unwrap();

    // Non-super-admin cannot assign super_admin
    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/tenants/current/users",
        Some(&token_admin),
        Some(json!({
            "email": unique_email("sup"),
            "full_name": "Attempt Super",
            "password": "Password123!",
            "role_slug": "super_admin"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // Add read_only member
    let ro_email = unique_email("ro");
    let (status, member_res) = send_json(
        &app,
        "POST",
        "/api/v1/tenants/current/users",
        Some(&token_admin),
        Some(json!({
            "email": ro_email,
            "full_name": "Read Only User",
            "password": "Password123!",
            "role_slug": "read_only"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let ro_user_id = Uuid::parse_str(member_res["user_id"].as_str().unwrap()).unwrap();

    // List members confirms 2 members
    let (status, members) = send_json(
        &app,
        "GET",
        "/api/v1/tenants/current/users",
        Some(&token_admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(members.as_array().unwrap().len(), 2);

    // Login as read_only user
    let (status, ro_login) = send_json(
        &app,
        "POST",
        "/api/v1/auth/login",
        None,
        Some(json!({ "email": ro_email, "password": "Password123!" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let token_ro = ro_login["access_token"].as_str().unwrap().to_string();

    // Read-only cannot update tenant, update org, view roles, or read audit logs
    let (st, _) = send_json(
        &app,
        "PATCH",
        "/api/v1/tenants/current",
        Some(&token_ro),
        Some(json!({ "name": "Nope" })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    let (st, _) = send_json(
        &app,
        "PATCH",
        &format!("/api/v1/organizations/{}", org_id),
        Some(&token_ro),
        Some(json!({ "name": "Nope" })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    let (st, _) = send_json(&app, "GET", "/api/v1/rbac/roles", Some(&token_ro), None).await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    let (st, _) = send_json(&app, "GET", "/api/v1/audit-logs", Some(&token_ro), None).await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // Grant per-organization finance_manager override to ro_user for org_id
    let fm_role_id = Uuid::parse_str("00000000-0000-0000-0000-000000000003").unwrap();
    sqlx::query(
        "INSERT INTO user_organization_roles (tenant_id, organization_id, user_id, role_id) VALUES ($1, $2, $3, $4)",
    )
    .bind(tenant_id)
    .bind(org_id)
    .bind(ro_user_id)
    .bind(fm_role_id)
    .execute(&pool)
    .await
    .unwrap();

    // Now ro_user CAN update that specific organization (due to org-level role override)
    let (st, _) = send_json(
        &app,
        "PATCH",
        &format!("/api/v1/organizations/{}", org_id),
        Some(&token_ro),
        Some(json!({ "name": "RBAC Org Updated By Override" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // Audit log query & DB immutability check
    let (status, audits) = send_json(
        &app,
        "GET",
        &format!("/api/v1/audit-logs?organization_id={}", org_id),
        Some(&token_admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(audits["total"].as_i64().unwrap() >= 2);

    assert!(
        sqlx::query("UPDATE audit_logs SET action = 'tamper' WHERE organization_id = $1")
            .bind(org_id)
            .execute(&pool)
            .await
            .is_err()
    );
    assert!(
        sqlx::query("DELETE FROM audit_logs WHERE organization_id = $1")
            .bind(org_id)
            .execute(&pool)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn test_user_can_create_multiple_companies_with_ready_coa_periods_and_work_independently() {
    let (app, _pool) = setup_test_app().await;

    // Newly registered workspace owner creates multiple companies of their own
    let (token, _, _) = register_tenant_admin(&app, "multi_co", "Founder Holdings").await;

    // Create Company 1 (US GAAP / USD) with automatic COA & 2026 fiscal periods
    let (st, co_a) = send_json(
        &app,
        "POST",
        "/api/v1/organizations",
        Some(&token),
        Some(json!({
            "name": "Founder Retail US",
            "code": "FND-US",
            "legal_name": "Founder Retail US LLC",
            "country_code": "US",
            "functional_currency": "USD",
            "accounting_basis": "accrual",
            "accounting_framework": "us_gaap",
            "fiscal_year_start_month": 1,
            "coa_template": "us_gaap_standard",
            "generate_fiscal_year": 2026
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let co_a_id = co_a["id"].as_str().unwrap().to_string();

    // Create Company 2 (IFRS / INR) with automatic COA & 2026 fiscal periods (starting April)
    let (st, co_b) = send_json(
        &app,
        "POST",
        "/api/v1/organizations",
        Some(&token),
        Some(json!({
            "name": "Founder Tech India",
            "code": "FND-IN",
            "legal_name": "Founder Tech India Pvt Ltd",
            "country_code": "IN",
            "functional_currency": "INR",
            "accounting_basis": "accrual",
            "accounting_framework": "ifrs",
            "fiscal_year_start_month": 4,
            "coa_template": "ifrs_standard",
            "generate_fiscal_year": 2026
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let co_b_id = co_b["id"].as_str().unwrap().to_string();

    // Verify both companies list together
    let (st, list_res) = send_json(&app, "GET", "/api/v1/organizations", Some(&token), None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(list_res["total"], 2);

    // Both companies immediately have accounts and 12 monthly periods ready
    let (st, accs_a) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/accounts", co_a_id),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let accs_a_arr = accs_a["items"].as_array().unwrap();
    assert!(!accs_a_arr.is_empty());

    let (st, periods_b) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/periods", co_b_id),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(periods_b.as_array().unwrap().len(), 12);

    // Post an independent double-entry journal in Company A
    let cash_a = accs_a_arr.iter().find(|a| a["code"] == "1010").unwrap()["id"]
        .as_str()
        .unwrap();
    let equity_a = accs_a_arr.iter().find(|a| a["code"] == "3010").unwrap()["id"]
        .as_str()
        .unwrap();
    let (st, jr_a) = send_json(
        &app,
        "POST",
        &format!("/api/v1/organizations/{}/journals", co_a_id),
        Some(&token),
        Some(json!({
            "transaction_date": "2026-06-15",
            "posting_date": "2026-06-15",
            "currency_code": "USD",
            "description": "Founder capital investment US",
            "lines": [
                { "account_id": cash_a, "debit_amount": "5000.00", "credit_amount": "0.00" },
                { "account_id": equity_a, "debit_amount": "0.00", "credit_amount": "5000.00" }
            ]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let jr_a_id = jr_a["id"].as_str().unwrap();

    for step in ["submit", "approve", "post"] {
        let (st, _) = send_json(
            &app,
            "POST",
            &format!(
                "/api/v1/organizations/{}/journals/{}/{}",
                co_a_id, jr_a_id, step
            ),
            Some(&token),
            None,
        )
        .await;
        assert_eq!(st, StatusCode::OK);
    }

    // Verify Company A has posted balance while Company B remains completely isolated with 0 posted entries
    let (st, sum_a) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/ledger/summary", co_a_id),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(sum_a["total_assets"], "5000.0000");
    assert_eq!(sum_a["posted_journal_count"], 1);

    let (st, sum_b) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/ledger/summary", co_b_id),
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let assets_b: rust_decimal::Decimal = sum_b["total_assets"].as_str().unwrap().parse().unwrap();
    assert_eq!(assets_b, rust_decimal::Decimal::ZERO);
    assert_eq!(sum_b["posted_journal_count"], 0);

    // Create a 3rd company via MCP organization_create with coa_template & generate_fiscal_year
    let (st, tok_res) = send_json(
        &app,
        "POST",
        "/api/v1/mcp-tokens",
        Some(&token),
        Some(json!({ "name": "MultiCo MCP", "scopes": ["*"] })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let mcp_tok = tok_res["plaintext_token"].as_str().unwrap();

    let (st, mcp_co) = send_json(
        &app,
        "POST",
        "/mcp",
        Some(mcp_tok),
        Some(json!({
            "jsonrpc": "2.0",
            "id": 99,
            "method": "tools/call",
            "params": {
                "name": "organization_create",
                "arguments": {
                    "name": "Founder UK Services",
                    "code": "FND-UK",
                    "legal_name": "Founder UK Services Ltd",
                    "country_code": "GB",
                    "functional_currency": "GBP",
                    "coa_template": "ifrs_standard",
                    "generate_fiscal_year": 2026
                }
            }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(mcp_co["error"].is_null());
}

#[tokio::test]
async fn test_unlimited_companies_and_all_features_provisioned_on_every_company() {
    let (app, _pool) = setup_test_app().await;

    let (token, _, _) = register_tenant_admin(&app, "unlim_co", "Global Ventures Holdings").await;

    let (st, tok_res) = send_json(
        &app,
        "POST",
        "/api/v1/mcp-tokens",
        Some(&token),
        Some(json!({ "name": "UnlimitedCo MCP", "scopes": ["*"] })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let mcp_tok = tok_res["plaintext_token"].as_str().unwrap().to_string();

    // Create 8 companies via both REST API and MCP without specifying coa_template/generate_fiscal_year
    let specs = [
        ("US", "USD", "us_gaap", "VENT-01"),
        ("IN", "INR", "local", "VENT-02"),
        ("GB", "GBP", "ifrs", "VENT-03"),
        ("DE", "EUR", "ifrs", "VENT-04"),
        ("US", "USD", "ifrs_sme", "VENT-05"),
        ("IN", "INR", "ifrs", "VENT-06"),
        ("GB", "GBP", "ifrs", "VENT-07"),
        ("DE", "EUR", "us_gaap", "VENT-08"),
    ];

    let mut org_ids = Vec::new();
    for (idx, (cc, curr, fw, code)) in specs.iter().enumerate() {
        if idx % 2 == 0 {
            let (st, created) = send_json(
                &app,
                "POST",
                "/api/v1/organizations",
                Some(&token),
                Some(json!({
                    "name": format!("Venture Company {}", idx + 1),
                    "code": code,
                    "legal_name": format!("Venture Company {} Legal", idx + 1),
                    "country_code": cc,
                    "functional_currency": curr,
                    "accounting_framework": fw
                })),
            )
            .await;
            assert_eq!(st, StatusCode::CREATED, "failed REST create {}", idx);
            org_ids.push(created["id"].as_str().unwrap().to_string());
        } else {
            let (st, mcp_res) = send_json(
                &app,
                "POST",
                "/mcp",
                Some(&mcp_tok),
                Some(json!({
                    "jsonrpc": "2.0",
                    "id": 100 + idx,
                    "method": "tools/call",
                    "params": {
                        "name": "organization_create",
                        "arguments": {
                            "name": format!("Venture Company {}", idx + 1),
                            "code": code,
                            "legal_name": format!("Venture Company {} Legal", idx + 1),
                            "country_code": cc,
                            "functional_currency": curr,
                            "accounting_framework": fw
                        }
                    }
                })),
            )
            .await;
            assert_eq!(st, StatusCode::OK);
            assert!(
                mcp_res["error"].is_null(),
                "MCP create error: {:?}",
                mcp_res
            );
            let txt = mcp_res["result"]["content"][0]["text"].as_str().unwrap();
            let parsed: serde_json::Value = serde_json::from_str(txt).unwrap();
            org_ids.push(parsed["id"].as_str().unwrap().to_string());
        }
    }

    // Pagination returns all 8 companies across pages without caps
    let (st, page1) = send_json(
        &app,
        "GET",
        "/api/v1/organizations?page=1&per_page=5",
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(page1["total"], 8);
    assert_eq!(page1["items"].as_array().unwrap().len(), 5);

    let (st, page2) = send_json(
        &app,
        "GET",
        "/api/v1/organizations?page=2&per_page=5",
        Some(&token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(page2["total"], 8);
    assert_eq!(page2["items"].as_array().unwrap().len(), 3);

    // Every company automatically has all modules operational & isolated
    for (idx, org_id) in org_ids.iter().enumerate() {
        let (st, accs) = send_json(
            &app,
            "GET",
            &format!("/api/v1/organizations/{}/accounts", org_id),
            Some(&token),
            None,
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert!(
            accs["total"].as_i64().unwrap() > 10,
            "org {} missing COA",
            idx
        );

        let (st, periods) = send_json(
            &app,
            "GET",
            &format!("/api/v1/organizations/{}/periods", org_id),
            Some(&token),
            None,
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(
            periods.as_array().unwrap().len(),
            12,
            "org {} missing periods",
            idx
        );

        let (st, taxes) = send_json(
            &app,
            "GET",
            &format!("/api/v1/organizations/{}/tax/codes", org_id),
            Some(&token),
            None,
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert!(
            !taxes.as_array().unwrap().is_empty(),
            "org {} missing taxes",
            idx
        );

        // Verify customers, suppliers, banking, inventory, payroll, fixed assets, budgets,
        // workflows, integrations, reporting, and audit logs all work per company
        let (st, cust) = send_json(
            &app,
            "POST",
            &format!("/api/v1/organizations/{}/customers", org_id),
            Some(&token),
            Some(json!({
                "name": format!("Customer For Co {}", idx + 1),
                "code": format!("CUST-{}", idx + 1)
            })),
        )
        .await;
        assert_eq!(st, StatusCode::CREATED, "cust failed on {}: {}", idx, cust);

        for path in [
            format!("/api/v1/organizations/{}/ledger/summary", org_id),
            format!("/api/v1/organizations/{}/reports/balance-sheet", org_id),
            format!("/api/v1/organizations/{}/reports/profit-and-loss?from_date=2026-01-01&to_date=2026-12-31", org_id),
            format!("/api/v1/organizations/{}/bank-accounts", org_id),
            format!("/api/v1/organizations/{}/inventory/items", org_id),
            format!("/api/v1/organizations/{}/payroll/employees", org_id),
            format!("/api/v1/organizations/{}/fixed-assets", org_id),
            format!("/api/v1/organizations/{}/budgets", org_id),
            format!("/api/v1/organizations/{}/reporting-tags", org_id),
            format!("/api/v1/organizations/{}/workflows", org_id),
            format!("/api/v1/organizations/{}/integrations", org_id),
            format!("/api/v1/audit-logs?organization_id={}", org_id),
        ] {
            let (st, body) = send_json(&app, "GET", &path, Some(&token), None).await;
            assert_eq!(st, StatusCode::OK, "GET {} failed: {}", path, body);
        }

        // Verify MCP tool execution works on every single created company
        let (st, mcp_acc) = send_json(
            &app,
            "POST",
            "/mcp",
            Some(&mcp_tok),
            Some(json!({
                "jsonrpc": "2.0",
                "id": 200 + idx,
                "method": "tools/call",
                "params": {
                    "name": "account_list",
                    "arguments": { "organization_id": org_id }
                }
            })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert!(mcp_acc["error"].is_null());
    }
}

#[tokio::test]
async fn test_shared_demo_company_assigned_to_all_users_and_seeded() {
    let (app, pool) = setup_test_app().await;

    let cfg = accounting_backend::config::AppConfig::from_env().unwrap();

    // 1. Seed shared Demo Company idempotently twice (safe on repeated restarts)
    let demo_org_id =
        accounting_backend::modules::demo::service::DemoCompanyService::ensure_seeded(&pool, &cfg)
            .await
            .expect("initial demo seed should succeed");
    let demo_org_id_second =
        accounting_backend::modules::demo::service::DemoCompanyService::ensure_seeded(&pool, &cfg)
            .await
            .expect("idempotent second demo seed should succeed");
    assert_eq!(demo_org_id, demo_org_id_second);

    // 2. Register a brand-new user; verify they are automatically assigned Demo Sandbox
    let new_email = unique_email("demo_assignee");
    let (st, reg) = send_json(
        &app,
        "POST",
        "/api/v1/auth/register",
        None,
        Some(json!({
            "email": new_email,
            "password": "Password123!",
            "full_name": "Fresh Signup User",
            "tenant_name": "Fresh Private Workspace"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let priv_token = reg["access_token"].as_str().unwrap().to_string();
    let priv_refresh = reg["refresh_token"].as_str().unwrap().to_string();

    let (st, me) = send_json(&app, "GET", "/api/v1/auth/me", Some(&priv_token), None).await;
    assert_eq!(st, StatusCode::OK);
    let avail = me["available_tenants"].as_array().unwrap();
    let demo_tenant = avail
        .iter()
        .find(|t| t["slug"] == "demo-sandbox")
        .expect("newly registered user should automatically receive demo-sandbox access");
    let demo_tenant_id = demo_tenant["id"].as_str().unwrap().to_string();

    // 3. Switch into Demo Sandbox via refresh token
    let (st, switched) = send_json(
        &app,
        "POST",
        "/api/v1/auth/refresh",
        None,
        Some(json!({
            "refresh_token": priv_refresh,
            "tenant_id": demo_tenant_id
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(switched["tenant"]["slug"], "demo-sandbox");
    let demo_token = switched["access_token"].as_str().unwrap().to_string();

    // 4. Verify DEMO-CO is listed and contains seeded accounting, AP/AR, banking, payroll, assets, and reports
    let (st, orgs) = send_json(
        &app,
        "GET",
        "/api/v1/organizations",
        Some(&demo_token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let demo_co = orgs["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["code"] == "DEMO-CO")
        .expect("DEMO-CO missing in demo-sandbox");
    let org_id = demo_co["id"].as_str().unwrap();

    let (st, journals) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/journals", org_id),
        Some(&demo_token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(journals["total"].as_i64().unwrap() >= 3);

    let (st, invoices) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/invoices", org_id),
        Some(&demo_token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(invoices["total"].as_i64().unwrap() >= 2);

    let (st, bills) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/bills", org_id),
        Some(&demo_token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(bills["total"].as_i64().unwrap() >= 2);

    let (st, bank_accts) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/bank-accounts", org_id),
        Some(&demo_token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(!bank_accts.as_array().unwrap().is_empty());

    let (st, tb) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/ledger/trial-balance", org_id),
        Some(&demo_token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(tb["is_balanced"], true);

    // 4b. Verify every additional functional module has populated demo records in DEMO-CO
    for (label, path) in [
        (
            "fx-revaluations",
            format!("/api/v1/organizations/{}/currencies/revaluations", org_id),
        ),
        ("quotes", format!("/api/v1/organizations/{}/quotes", org_id)),
        (
            "purchase-orders",
            format!("/api/v1/organizations/{}/purchase-orders", org_id),
        ),
        (
            "credit-notes",
            format!("/api/v1/organizations/{}/credit-notes", org_id),
        ),
        (
            "debit-notes",
            format!("/api/v1/organizations/{}/debit-notes", org_id),
        ),
        (
            "payments",
            format!("/api/v1/organizations/{}/payments", org_id),
        ),
        (
            "bank-rules",
            format!("/api/v1/organizations/{}/bank-rules", org_id),
        ),
        (
            "recurring-templates",
            format!("/api/v1/organizations/{}/recurring-templates", org_id),
        ),
        (
            "recurring-journals",
            format!("/api/v1/organizations/{}/recurring-journals", org_id),
        ),
        (
            "inventory-items",
            format!("/api/v1/organizations/{}/inventory/items", org_id),
        ),
        (
            "inventory-adjustments",
            format!("/api/v1/organizations/{}/inventory/adjustments", org_id),
        ),
        (
            "price-lists",
            format!("/api/v1/organizations/{}/price-lists", org_id),
        ),
        (
            "expense-claims",
            format!("/api/v1/organizations/{}/expense-claims", org_id),
        ),
        (
            "employees",
            format!("/api/v1/organizations/{}/payroll/employees", org_id),
        ),
        (
            "payroll-runs",
            format!("/api/v1/organizations/{}/payroll/runs", org_id),
        ),
        (
            "tax-codes",
            format!("/api/v1/organizations/{}/tax/codes", org_id),
        ),
        (
            "tax-returns",
            format!("/api/v1/organizations/{}/tax/returns", org_id),
        ),
        (
            "fixed-assets",
            format!("/api/v1/organizations/{}/fixed-assets", org_id),
        ),
        (
            "budgets",
            format!("/api/v1/organizations/{}/budgets", org_id),
        ),
        (
            "documents",
            format!("/api/v1/organizations/{}/documents", org_id),
        ),
        (
            "reporting-tags",
            format!("/api/v1/organizations/{}/reporting-tags", org_id),
        ),
        (
            "projects",
            format!("/api/v1/organizations/{}/projects", org_id),
        ),
        (
            "sales-orders",
            format!("/api/v1/organizations/{}/sales-orders", org_id),
        ),
        (
            "delivery-challans",
            format!("/api/v1/organizations/{}/delivery-challans", org_id),
        ),
        (
            "retainers",
            format!("/api/v1/organizations/{}/retainer-invoices", org_id),
        ),
        (
            "workflows",
            format!("/api/v1/organizations/{}/workflows", org_id),
        ),
        (
            "scheduled-reports",
            format!("/api/v1/organizations/{}/scheduled-reports", org_id),
        ),
        (
            "portals",
            format!("/api/v1/organizations/{}/portals", org_id),
        ),
        (
            "integrations",
            format!("/api/v1/organizations/{}/integrations", org_id),
        ),
    ] {
        let (st, data) = send_json(&app, "GET", &path, Some(&demo_token), None).await;
        assert_eq!(st, StatusCode::OK, "GET {} ({}) failed", label, path);
        let non_empty = if let Some(arr) = data.as_array() {
            !arr.is_empty()
        } else if let Some(items) = data["items"].as_array() {
            !items.is_empty()
        } else {
            false
        };
        assert!(
            non_empty,
            "Expected non-empty seeded data for {} ({})",
            label, path
        );
    }

    let (st, workbench) = send_json(
        &app,
        "GET",
        &format!("/api/v1/organizations/{}/audit/workbench", org_id),
        Some(&demo_token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(!workbench["workpapers"].as_array().unwrap().is_empty());

    // 5. Verify dedicated 1-click demo explorer login works
    let (st, explorer_login) = send_json(
        &app,
        "POST",
        "/api/v1/auth/login",
        None,
        Some(json!({
            "email": "demo@ledgerai.io",
            "password": "DemoPass123!"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(explorer_login["tenant"]["slug"], "demo-sandbox");
}
