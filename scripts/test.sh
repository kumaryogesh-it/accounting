#!/usr/bin/env bash
set -euo pipefail

export PATH="$HOME/.cargo/bin:$PATH"
export TEST_DATABASE_URL="${TEST_DATABASE_URL:-postgres://postgres@localhost:5432/accounting_test}"

echo "==> [1/6] Ensuring test database exists"
if command -v psql >/dev/null 2>&1; then
  psql -U postgres -tc "SELECT 1 FROM pg_database WHERE datname = 'accounting_test'" | grep -q 1 \
    || psql -U postgres -c "CREATE DATABASE accounting_test;"
fi

echo "==> [2/6] Checking Rust formatting (cargo fmt)"
(cd backend && cargo fmt --check)

echo "==> [3/6] Running Rust static analysis (cargo clippy)"
(cd backend && cargo clippy --all-targets -- -D warnings)

echo "==> [4/6] Running Rust unit, PostgreSQL integration, and MCP HTTP+STDIO tests"
(cd backend && cargo test)

echo "==> [5/6] Running Frontend Vitest unit & component tests"
(cd frontend && npm test)

echo "==> [6/6] Running Frontend TypeScript check & production build"
(cd frontend && npm run typecheck && npm run build)

echo ""
echo "All backend, MCP, database, and frontend automated tests passed."
