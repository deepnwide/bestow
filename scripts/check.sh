#!/usr/bin/env bash
# Same checks as CI, run locally (on macOS this also covers the macOS build).
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH"

echo "==> fmt";    cargo fmt --check
echo "==> clippy"; cargo clippy --all-targets -q -- -D warnings
echo "==> test";   cargo test -q
echo "==> build";  cargo build --release -q

echo "==> refuses when stdout is not a pipe"
tmp=$(mktemp)
if ./target/release/bestow demo > "$tmp" 2>/dev/null; then echo "bestow wrote to a file"; exit 1; fi
test ! -s "$tmp"; rm -f "$tmp"
out=$(./target/release/bestow-askpass "Password:" 2>/dev/null | cat || true)
test -z "$out"

echo "OK ($(uname -s))"
