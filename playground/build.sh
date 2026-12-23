#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
cargo build --manifest-path wasm/Cargo.toml --locked --release --target wasm32-unknown-unknown
cp wasm/target/wasm32-unknown-unknown/release/worm_playground.wasm web/
