# Replicable Demo Data Seeding Guide

Every module in LedgerAI can be populated idempotently into any PostgreSQL database using the shared seeding entrypoint. Missing sections inside the shared **Demo Company (`DEMO-CO`)** are automatically backfilled if absent without duplicating existing entries.

## Quick Replication Commands

- **Using the standalone script** (creates the database if missing, applies all SQL migrations, runs all Rust domain services, and prints live row counts):
  ```bash
  ./scripts/seed_demo.sh
  ```
- **Target a custom Postgres URL**:
  ```bash
  ./scripts/seed_demo.sh postgres://user:pass@host:5432/my_accounting_db
  ```
- **Using Makefile**:
  ```bash
  make seed
  ```
- **Clean database reset + fresh seed**:
  ```bash
  make db-reset && ./scripts/seed_demo.sh
  ```

## Architecture & Source Files

- [scripts/seed_demo.sh](file:///Users/tekhne/web/accounting/scripts/seed_demo.sh): Shell wrapper for zero-friction replication and verification.
- [scripts/demo_seed_manifest.json](file:///Users/tekhne/web/accounting/scripts/demo_seed_manifest.json): Canonical inventory of seeded accounts, credentials, and modules.
- [backend/src/modules/demo/service.rs](file:///Users/tekhne/web/accounting/backend/src/modules/demo/service.rs): `DemoCompanyService::ensure_seeded` — creates `Demo Sandbox` (`demo-sandbox`) and `Global Commerce Demo Company` (`DEMO-CO`), assigns every active/new user to it, and idempotently checks each module table (`SELECT COUNT(*) FROM ... WHERE organization_id = $1`) so missing modules are seeded cleanly even on existing environments.
- [backend/src/bin/seed_demo.rs](file:///Users/tekhne/web/accounting/backend/src/bin/seed_demo.rs): Full CLI seeder populating `Apex Global Holdings`, `Nordic Ventures AB`, and invoking `DemoCompanyService::ensure_seeded`.

## Seeded Accounts & Shared Demo Access

| Account Email | Password | Primary Workspace | Shared Demo Access (`DEMO-CO`) |
| :--- | :--- | :--- | :--- |
| `demo@ledgerai.io` | `DemoPass123!` | `Demo Sandbox` | Full `org_admin` |
| `admin@apexglobal.io` | `DemoPass123!` | `Apex Global Holdings` | Assigned automatically |
| `nordic@nordicventures.io` | `DemoPass123!` | `Nordic Ventures AB` | Assigned automatically |
| Any newly registered user | User password | User's own workspace | Assigned automatically at signup |
