FROM rust:1.83-bookworm AS builder

WORKDIR /app
COPY backend/Cargo.toml backend/Cargo.lock* ./backend/
COPY migrations ./migrations

# Cache dependencies
RUN mkdir -p backend/src && echo "fn main() {}" > backend/src/main.rs
RUN cd backend && cargo build --release || true
RUN rm -rf backend/src

COPY backend/src ./backend/src
RUN cd backend && cargo build --release

FROM debian:bookworm-slim AS runtime
RUN apt-get update && apt-get install -y ca-certificates libssl3 && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=builder /app/backend/target/release/accounting-backend /usr/local/bin/accounting-backend
COPY migrations ./migrations

EXPOSE 8080
CMD ["accounting-backend"]
