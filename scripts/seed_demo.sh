#!/usr/bin/env bash
set -euo pipefail

# Easy idempotent demo seeding & replication entrypoint.
# Usage: ./scripts/seed_demo.sh [postgres_connection_url]

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"
DB_URL="${1:-${DATABASE_URL:-postgres://postgres@localhost:5432/accounting_dev}}"

echo "==> Seeding LedgerAI Accounting Platform into: ${DB_URL}"

if command -v psql >/dev/null 2>&1; then
  DB_NAME="${DB_URL##*/}"
  DB_BASE="${DB_URL%/*}/postgres"
  if ! psql "${DB_URL}" -c "SELECT 1" >/dev/null 2>&1; then
    echo "==> Database '${DB_NAME}' not found; creating it..."
    psql "${DB_BASE}" -c "CREATE DATABASE ${DB_NAME};"
  fi
fi

echo "==> Running SQL migrations and idempotent Rust domain seeder (backend/src/bin/seed_demo.rs)..."
(
  cd "${ROOT_DIR}/backend"
  CARGO_NET_OFFLINE="${CARGO_NET_OFFLINE:-true}" DATABASE_URL="${DB_URL}" cargo run --offline --bin seed_demo
)

if command -v psql >/dev/null 2>&1; then
  echo ""
  echo "==> Shared Demo Company (DEMO-CO) Verification Summary:"
  psql "${DB_URL}" -c "
    SELECT o.code,
           o.name,
           (SELECT COUNT(*) FROM tenant_users tu WHERE tu.tenant_id = o.tenant_id) AS assigned_users,
           (SELECT COUNT(*) FROM chart_of_accounts c WHERE c.organization_id = o.id) AS accounts,
           (SELECT COUNT(*) FROM journal_entries j WHERE j.organization_id = o.id) AS journals,
           (SELECT COUNT(*) FROM invoices i WHERE i.organization_id = o.id) AS invoices,
           (SELECT COUNT(*) FROM bills b WHERE b.organization_id = o.id) AS bills,
           (SELECT COUNT(*) FROM bank_accounts ba WHERE ba.organization_id = o.id) AS banks,
           (SELECT COUNT(*) FROM inventory_items ii WHERE ii.organization_id = o.id) AS items,
           (SELECT COUNT(*) FROM employees e WHERE e.organization_id = o.id) AS employees,
           (SELECT COUNT(*) FROM fixed_assets fa WHERE fa.organization_id = o.id) AS assets,
           (SELECT COUNT(*) FROM documents d WHERE d.organization_id = o.id) AS documents,
           (SELECT COUNT(*) FROM integrations ig WHERE ig.organization_id = o.id) AS integrations
    FROM organizations o
    WHERE o.code = 'DEMO-CO';
  "
fi

echo "==> Ready! Login credentials:"
echo "    Shared Demo Explorer : demo@ledgerai.io / DemoPass123!"
echo "    Multi-Company Admin  : admin@apexglobal.io / DemoPass123!"
echo "    Second Workspace     : nordic@nordicventures.io / DemoPass123!"
