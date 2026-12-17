#!/usr/bin/env bash
# Build the WebAssembly module and run the JavaScript round-trip test.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../.." && pwd)"
export PATH="/home/sandbox/.cargo/bin:$PATH"
cd "$repo"
cargo build --release -p nayr-ffi --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/nayr_ffi.wasm "$here/js/nayr_ffi.wasm"
cd "$here/js"
node test.mjs
