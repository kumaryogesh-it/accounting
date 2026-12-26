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

    // Update org1
    let (status, upd_org) = send_json(
        &app,
        "PATCH",
        &format!("/api/v1/organizations/{}", org1_id),
        Some(&token_a),
        Some(json!({ "name": "Alpha United States" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(upd_org["name"], "Alpha United States");

    // Get & update organization settings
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
