#!/usr/bin/env bash
set -euo pipefail

export PATH="$HOME/.cargo/bin:$PATH"

echo "==> Running Rust formatting check"
(cd backend && cargo fmt --check)

echo "==> Running Rust clippy"
(cd backend && cargo clippy --all-targets -- -D warnings)

echo "==> Running Rust unit & integration tests"
(cd backend && cargo test)

echo "==> Running Frontend typecheck & production build"
(cd frontend && npm run typecheck && npm run build)

echo "All Phase 1 checks passed."
