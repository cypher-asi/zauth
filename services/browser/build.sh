#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --locked --release -p zero-auth-browser --target wasm32-unknown-unknown
target=$(cargo metadata --format-version 1 --no-deps | python3 -c 'import json,sys;print(json.load(sys.stdin)["target_directory"])')
mkdir -p web/dist
wasm-bindgen --target web --no-typescript --out-dir web/dist "$target/wasm32-unknown-unknown/release/zero_auth_browser.wasm"
