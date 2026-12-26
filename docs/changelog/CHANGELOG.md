# Changelog

## [0.1.0] - Phase 1: Foundation (2026-12-26)

### Added
- Initialized repository structure (`backend/`, `frontend/`, `migrations/`, `docs/`, `docker/`, `scripts/`, `tests/`).
- Added versioned PostgreSQL migrations `0001` through `0005` covering tenants, users, RBAC roles/permissions, scoped MCP tokens, ISO 4217 currencies, organizations, organization settings, and immutable audit logs.
- Implemented Rust backend (`accounting-backend`) using Axum, Tokio, SQLx, Utoipa, Argon2id, and JSON-RPC 2.0 MCP server (Streamable HTTP + STDIO).
- Implemented REST API endpoints under `/api/v1` with OpenAPI documentation at `/docs`.
- Implemented React + TypeScript + Vite + Tailwind CSS web application for authentication, tenant overview, organization management, MCP token management, and audit log viewing.
- Added comprehensive automated tests across Rust unit utilities, REST API endpoints, RBAC/per-organization overrides, all 11 MCP tools, resources, prompts, live STDIO subprocess transport, and frontend Vitest + React Testing Library suites, unified behind `make test` and `scripts/test.sh`.
- Added idempotent `seed_demo` CLI (`make seed`) populating multi-tenant demo entities, RBAC team members, scoped MCP tokens, and web/MCP audit events, plus entity profile editing and audit log pagination/filtering in the web UI.
