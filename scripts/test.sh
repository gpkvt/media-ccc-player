#!/usr/bin/env bash
set -euo pipefail

rust_libdir="$(rustc --print target-libdir)"
export LD_LIBRARY_PATH="$rust_libdir${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"

cargo test --workspace
