.PHONY: test test-backend test-frontend test-mcp lint seed dev-backend dev-frontend db-reset

export PATH := $(HOME)/.cargo/bin:$(PATH)
TEST_DATABASE_URL ?= postgres://postgres@localhost:5432/accounting_test
DATABASE_URL ?= postgres://postgres@localhost:5432/accounting_dev

## Run the complete automated test suite (backend unit, DB integration, MCP HTTP+STDIO, frontend Vitest + typecheck + build)
test:
	./scripts/test.sh

## Run all Rust backend unit, PostgreSQL integration, and MCP tests
test-backend:
	cd backend && TEST_DATABASE_URL=$(TEST_DATABASE_URL) cargo test

## Run only MCP protocol, authorization, and STDIO transport tests
test-mcp:
	cd backend && TEST_DATABASE_URL=$(TEST_DATABASE_URL) cargo test --test mcp_protocol_tests

## Run all frontend Vitest unit/component tests and TypeScript check
test-frontend:
	cd frontend && npm test && npm run typecheck

## Run formatting and Clippy lint checks
lint:
	cd backend && cargo fmt --check && cargo clippy --all-targets -- -D warnings

## Reset local development and test databases
db-reset:
	psql -U postgres -c "DROP DATABASE IF EXISTS accounting_dev;"
	psql -U postgres -c "CREATE DATABASE accounting_dev;"
	psql -U postgres -c "DROP DATABASE IF EXISTS accounting_test;"
	psql -U postgres -c "CREATE DATABASE accounting_test;"

## Seed realistic demo data into local development database (idempotent)
seed:
	cd backend && DATABASE_URL=$(DATABASE_URL) cargo run --bin seed_demo

## Run local backend dev server
dev-backend:
	cd backend && DATABASE_URL=$(DATABASE_URL) cargo run

## Run local frontend dev server
dev-frontend:
	cd frontend && npm run dev
