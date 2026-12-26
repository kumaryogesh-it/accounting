# Technology Decisions (Phase 1)

This document records the backend, database, MCP, and frontend technology choices for the AI-First Global Accounting & Financial Management Platform, along with rationale and trade-offs.

## Backend Stack (Rust)

| Component | Choice | Rationale |
|---|---|---|
| Language | **Rust (2021 edition)** | Memory safety, zero-cost abstractions, strong type system, and predictable performance for financial calculations. |
| HTTP Framework | **Axum 0.8** | Ergonomic, modular, built on Tokio and Tower, strong extractor pattern for auth/tenant context. |
| Async Runtime | **Tokio** | Industry-standard async runtime in Rust supporting both HTTP servers and STDIO MCP transport. |
| Database Access | **SQLx 0.8 (Postgres)** | Compile-time/runtime-checked SQL queries, built-in connection pooling (`PgPool`), native `rust_decimal` / `uuid` / `chrono` support, and embedded versioned migrations (`sqlx::migrate!`). |
| Decimal Precision | **`rust_decimal`** | Exact base-10 decimal arithmetic (up to 28-29 significant digits), eliminating IEEE-754 floating-point rounding errors. |
| Serialization | **`serde` / `serde_json`** | Standard JSON serialization/deserialization for REST APIs and JSON-RPC 2.0 MCP messages. |
| OpenAPI Docs | **`utoipa` + `utoipa-swagger-ui`** | Generates OpenAPI 3.1 specifications directly from Rust request/response types and Axum handlers. |
| Middleware | **`tower` / `tower-http`** | CORS, request tracing, request IDs, and body size limits. |
| Observability | **`tracing` + `tracing-subscriber`** | Structured JSON/text logging with request and tenant/organization spans. |
| Authentication | **`argon2` + `jsonwebtoken` + `sha2`** | Argon2id password hashing per OWASP recommendations; HS256 JWT access tokens; SHA-256 hashed refresh and scoped MCP tokens stored in PostgreSQL. |
| Validation | **`validator`** | Declarative request payload validation (email format, string lengths, ISO codes). |
| MCP Server | **Custom JSON-RPC 2.0 MCP Server (Streamable HTTP + STDIO)** | Implements the Model Context Protocol (`2024-11-05` / `2025-03-26` JSON-RPC 2.0 initialize, `tools/list`, `tools/call`, `resources/list`, `resources/read`, `prompts/list`, `prompts/get`) directly over shared Rust application services, supporting both Streamable HTTP (`POST /mcp`) and STDIO (`--stdio`) without protocol drift or external SDK instability. |

## Database (PostgreSQL)

- **PostgreSQL 14+** with `pgcrypto` for `gen_random_uuid()`.
- Version-controlled SQL migrations in `migrations/`.
- Database-level immutability triggers (`trigger_prevent_mutation`) protecting `audit_logs`.
- Tenant isolation enforced via mandatory `tenant_id` foreign keys and service-layer query scoping.

## Frontend Stack (React + TypeScript)

| Component | Choice | Rationale |
|---|---|---|
| Framework | **React 18 + TypeScript + Vite** | Fast HMR development, strict static typing aligned with backend OpenAPI schemas. |
| Styling | **Tailwind CSS** | Consistent, responsive design tokens and clean SaaS layout. |
| Server State | **TanStack Query (React Query)** | Caching, background refetching, and mutation invalidation for REST API calls. |
| Forms & Validation | **React Hook Form + Zod** | Ergonomic client-side form state and schema validation (no accounting business logic in frontend). |
| Icons | **Lucide React** | Crisp, uniform UI iconography. |
