# System Architecture

## Architectural Overview

LedgerAI is an **API-first, MCP-native, multi-tenant** accounting and financial management platform built on a unified Rust application service layer. Both the REST API (`/api/v1/*` consumed by the React web application and external HTTP clients) and the Model Context Protocol (MCP) Server (`POST /mcp` over Streamable HTTP and `--stdio`) invoke the exact same Rust application services (`modules::*` and `common::*`), ensuring deterministic accounting behavior, RBAC permission enforcement, tenant isolation, and immutable audit trails regardless of interface.

```
┌───────────────────────────┐      ┌──────────────────────────────────┐
│   Web UI (React + TS)     │      │   AI Assistants / MCP Clients    │
│   Theme + UI Design Sys   │      │   Claude, OpenAI, Custom Agents  │
└─────────────┬─────────────┘      └────────┬─────────────────┬───────┘
              │ HTTPS / JSON                │ Streamable HTTP │ STDIO
              ▼                             ▼                 ▼
┌───────────────────────────┐      ┌──────────────────────────────────┐
│   REST API (/api/v1/*)    │      │   MCP Server (/mcp & --stdio)    │
│   Axum + OpenAPI (Utoipa) │      │   JSON-RPC 2.0 + Scope/AI Gates  │
└─────────────┬─────────────┘      └────────────────┬─────────────────┘
              │                                     │
              └──────────────┬──────────────────────┘
                             ▼
┌─────────────────────────────────────────────────────────────────────┐
│                   Shared Application Services (Rust)                │
│  auth | tenants | organizations | rbac | chart_of_accounts          │
│  accounting_periods | journal_entries | general_ledger | currencies │
│  accounts_receivable | accounts_payable | banking | reporting       │
│  integrations (Xero, QBO, DATEV, Zoho, Sage, Exact) | audit | errors│
└─────────────┬─────────────────────────────────────┬─────────────────┘
              │ SQLx (PostgreSQL)                   │ rustls HTTPS / HTTP
              ▼                                     ▼
┌──────────────────────────────────┐  ┌───────────────────────────────┐
│   PostgreSQL 14+                 │  │  External Accounting APIs     │
│   Versioned SQL Migrations       │  │  Xero, Intuit QBO, DATEV,     │
│   DB-Enforced Double-Entry &     │  │  Zoho Books, Sage, Exact      │
│   Immutable Audit Triggers       │  └───────────────────────────────┘
└──────────────────────────────────┘
```

## Core Backend Layers (`backend/src/`)

- `config::AppConfig`: Loads environment configuration (`APP_ENV`, `APP_HOST`, `APP_PORT`, `DATABASE_URL`, `DATABASE_MAX_CONNECTIONS`, `JWT_SECRET`, `JWT_ACCESS_TTL_SECONDS`, `JWT_REFRESH_TTL_SECONDS`, `CORS_ALLOWED_ORIGINS`) via `AppConfig::from_env`.
- `database`: `create_pool` (SQLx `PgPoolOptions`) and `run_migrations` executing embedded SQL files from `migrations/`.
- `middleware`:
  - `auth::AuthenticatedUser`: Axum extractor verifying Bearer JWTs or `mcp_` tokens into `AuthContext`.
  - `error_log::error_capture_middleware`: Captures unhandled 4xx/5xx/panic responses with secret redaction into PostgreSQL `error_logs` and structured log files.
- `common`: Deterministic decimal math & billing (`billing.rs`), request context (`context.rs`), Encrypt-then-MAC & PKCE (`crypto.rs`), unified error mapping (`error.rs`), pure-Rust CSV/PDF/XLSX exporter (`export.rs`), zero-crate HTTP/HTTPS transport (`http_client.rs`), and bounded pagination (`pagination.rs`).
- `auth`: Argon2id hashing (`password.rs`), HS256 JWT tokens (`jwt.rs`), and authentication/MCP token service (`AuthService`).
- `modules`: Business domain services (`tenants`, `organizations`, `users`, `rbac`, `chart_of_accounts`, `accounting_periods`, `journal_entries`, `general_ledger`, `currencies`, `accounts_receivable`, `accounts_payable`, `banking`, `reporting`, `integrations`, `audit`, `error_logs`).
- `mcp`: JSON-RPC 2.0 MCP server (`server.rs`), `McpToolDefinition` registry & dispatcher (`tools/*`), read-only contextual resources (`resources/*`), reusable workflow prompts (`prompts/*`), and per-tool RBAC permission mapping (`permissions/mod.rs`).
- `api`: Axum REST handlers (`api/*`) and Utoipa Swagger OpenAPI spec (`openapi.rs` at `/docs` and `/api-docs/openapi.json`).
