#!/usr/bin/env bash
# Build the NAYR C library and run the C test against the shared vectors.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../.." && pwd)"
export PATH="/home/sandbox/.cargo/bin:$PATH"
cd "$repo"
cargo build --release -p nayr-ffi
cc -O2 -Wall -Wextra -std=c11 \
   -I"$here" -I"$repo/bindings/vectors" \
   "$here/test_nayr.c" \
   -L"$repo/target/release" -lnayr_ffi \
   -o "$repo/target/nayr_ctest"
LD_LIBRARY_PATH="$repo/target/release" "$repo/target/nayr_ctest"
