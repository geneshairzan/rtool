#!/usr/bin/env bash
# Release build wrapper. Run from the repo root.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cargo build --release --manifest-path "$ROOT/app/Cargo.toml"
echo "Built: $ROOT/app/target/release/toolbox"
