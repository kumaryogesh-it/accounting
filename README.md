# AI-First Global Accounting & Financial Management Platform

An API-first, MCP-native, multi-tenant accounting and financial management platform built with **Rust** (Axum, SQLx, Tokio), **PostgreSQL**, and **React + TypeScript**.

## Current Status: Phase 1 — Foundation

Phase 1 establishes the core platform foundation:
- **Repository & Documentation Structure**: Modular Rust backend, React/TypeScript frontend, versioned SQLx PostgreSQL migrations, Docker deployment configuration, and living documentation in `docs/`.
- **Authentication & Security**: Email/password registration and login with Argon2id hashing, JWT access tokens, refresh token rotation, and scoped MCP personal/service tokens.
- **Multi-Tenant & Organization Management**: Strict tenant isolation, multi-organization support per tenant, organization settings (functional currency, locale, timezone, fiscal year start, accounting basis), and archival.
- **Role-Based Access Control (RBAC)**: System roles (`super_admin`, `org_admin`, `accountant`, `finance_manager`, `ap_officer`, `ar_officer`, `auditor`, `read_only`) and fine-grained permissions enforced across both REST API and MCP tools.
- **Audit Trail**: Immutable `audit_logs` capturing web, REST, and MCP operations with user, tenant, organization, source interface, and value diffs.
- **MCP-Native Server**: Model Context Protocol server implementing JSON-RPC 2.0 over both **Streamable HTTP** (`POST /mcp`) and **STDIO** (`--stdio`), sharing the exact same application services as the REST API.

## Architecture Overview

```
Web UI (React/TS) ──▶ REST API (/api/v1/*) ──┐
                                              ├──▶ Shared Application Services ──▶ PostgreSQL (SQLx)
AI / MCP Clients  ──▶ MCP Server (/mcp|stdio) ┘                                     └── Audit Logs
```

See [docs/architecture/system-architecture.md](docs/architecture/system-architecture.md) and [docs/architecture/technology-decisions.md](docs/architecture/technology-decisions.md) for details.

## Quick Start (Local Development)

### Prerequisites
- Rust (stable) & Cargo
- PostgreSQL 14+
- Node.js 18+ & npm

### 1. Environment Setup
```bash
cp .env.example .env
```

### 2. Backend & Demo Seed Data
```bash
make test     # Run all backend, MCP, DB, and frontend tests
make seed     # Populate realistic demo tenant, users, organizations, MCP tokens & audit logs
make dev-backend
```
Demo credentials seeded by `make seed`:
- Admin: `admin@apexglobal.io` / `DemoPass123!` (`org_admin`)
- Other roles: `manager@apexglobal.io`, `accountant@apexglobal.io`, `auditor@apexglobal.io`, `viewer@apexglobal.io` / `DemoPass123!`
- Second tenant: `nordic@nordicventures.io` / `DemoPass123!`

The backend runs migrations automatically on startup and listens on `http://localhost:8080`.
- OpenAPI / Swagger UI: `http://localhost:8080/docs`
- Health check: `http://localhost:8080/health`
- MCP Streamable HTTP endpoint: `http://localhost:8080/mcp`
- MCP STDIO mode: `cargo run -- --stdio`

### 3. Frontend
```bash
cd frontend
npm install
npm run dev
```
The web interface runs on `http://localhost:5173`.

### 4. Docker Compose
```bash
docker compose up --build
```
