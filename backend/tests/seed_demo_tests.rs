mod common;

use std::process::Command;

use common::{setup_test_app, test_db_url};

#[tokio::test]
async fn test_seed_demo_binary_populates_and_is_idempotent() {
    let (_app, pool) = setup_test_app().await;

    let bin = env!("CARGO_BIN_EXE_seed_demo");

    // First run populates demo data
    let out1 = Command::new(bin)
        .env("DATABASE_URL", test_db_url())
        .output()
        .expect("Failed to execute seed_demo binary");
    assert!(
        out1.status.success(),
        "seed_demo failed: {}",
        String::from_utf8_lossy(&out1.stderr)
    );

    // Second run must be idempotent
    let out2 = Command::new(bin)
        .env("DATABASE_URL", test_db_url())
        .output()
        .expect("Failed to re-execute seed_demo binary");
    assert!(out2.status.success());

    let tenant_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM tenants WHERE name IN ('Apex Global Holdings', 'Nordic Ventures AB')",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(tenant_count, 2);

    let org_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM organizations WHERE code IN ('APEX-US', 'APEX-UK', 'APEX-IN', 'APEX-AE', 'APEX-OLD', 'NORDIC-SE')",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(org_count, 6);

    let mcp_audit_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM audit_logs WHERE source_interface = 'mcp_http' AND mcp_client_name = 'Claude CFO Assistant'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(mcp_audit_count >= 2);

    let posted_je_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM journal_entries WHERE status IN ('posted', 'reversed')",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(posted_je_count >= 6);

    let unbalanced_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM journal_entries WHERE status IN ('posted', 'reversed') AND total_debit <> total_credit",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(unbalanced_count, 0);
}
