# System Architecture

## Architectural Overview

The platform is an **API-first, MCP-native, multi-tenant** accounting application built on a single shared Rust service layer. Both the REST API (used by the React web application and external API integrations) and the MCP Server (used by AI assistants and autonomous agents over Streamable HTTP or STDIO) invoke the exact same application services.

```
┌───────────────────────────┐      ┌──────────────────────────────────┐
│   Web UI (React + TS)     │      │   AI Assistants / MCP Clients    │
└─────────────┬─────────────┘      └────────┬─────────────────┬───────┘
              │ HTTPS / JSON                │ Streamable HTTP │ STDIO
              ▼                             ▼                 ▼
┌───────────────────────────┐      ┌──────────────────────────────────┐
│   REST API (/api/v1/*)    │      │   MCP Server (/mcp & --stdio)    │
│   Axum + OpenAPI (Utoipa) │      │   JSON-RPC 2.0 + Scope Guards    │
└─────────────┬─────────────┘      └────────────────┬─────────────────┘
              │                                     │
              └──────────────┬──────────────────────┘
                             ▼
┌─────────────────────────────────────────────────────────────────────┐
│                   Shared Application Services (Rust)                │
│  auth | tenants | organizations | rbac | mcp_tokens | audit         │
│  (Enforces tenant isolation, RBAC permissions, & audit logging)     │
└────────────────────────────┬────────────────────────────────────────┘
                             ▼
┌─────────────────────────────────────────────────────────────────────┐
│                     PostgreSQL (SQLx Pool)                          │
│  Versioned Migrations | Foreign Keys | Immutable Audit Logs         │
└─────────────────────────────────────────────────────────────────────┘
```

## Module Responsibilities (Phase 1)

- `config`: Loads validated environment configuration (`DATABASE_URL`, `JWT_SECRET`, `APP_PORT`, CORS origins).
- `database`: Manages PostgreSQL `PgPool` and embeds/runs versioned migrations from `migrations/`.
- `common`: Shared `AppError`, pagination types, request context (`AuthContext`, `SourceInterface`), and validation helpers.
- `auth`: User registration, login (Argon2id), JWT access tokens, refresh token rotation, and MCP scoped token authentication.
- `modules::tenants`: Tenant creation, retrieval, update, and user membership management.
- `modules::organizations`: Organization creation, listing, retrieval, update, archival, and organization accounting settings management.
- `modules::rbac`: Roles, permissions, permission checks, and per-tenant/per-organization role resolution.
- `modules::audit`: Append-only audit log writer and query service (with database-level immutability triggers).
- `mcp`: Protocol-compliant MCP server exposing Phase 1 tools, resources, and prompts over `POST /mcp` and `--stdio`.
- `api`: Axum router, health/readiness endpoints, Swagger UI (`/docs`), and `/api/v1/*` handlers.
