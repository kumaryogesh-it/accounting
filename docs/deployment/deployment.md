# Deployment Guide (Phase 1)

## Docker Compose Deployment

1. Copy `.env.example` to `.env` and replace `JWT_SECRET`, `MCP_TOKEN_SECRET`, and `POSTGRES_PASSWORD` with strong random values.
2. Start all services:
   ```bash
   docker compose up -d --build
   ```
3. Verify health and readiness:
   ```bash
   curl http://localhost:8080/health
   curl http://localhost:8080/ready
   ```
4. Access the web UI at `http://localhost:3000` (proxied via Nginx to `/api/*` and `/mcp`).

## Database Migrations

Migrations in `migrations/` are embedded into the Rust binary via `sqlx::migrate!("../migrations")` and executed safely inside advisory-locked transactions on startup. Never modify an already-applied migration file; create a new sequential `.sql` file instead.
