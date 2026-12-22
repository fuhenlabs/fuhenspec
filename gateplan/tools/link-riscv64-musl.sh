#!/bin/sh
# Link riscv64gc-unknown-linux-musl with zig cc. The wrapper is versioned with
# the tree; only its caches live in the ephemeral area, and the caller may
# override them through the standard zig variables.
set -eu
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
export ZIG_GLOBAL_CACHE_DIR="${ZIG_GLOBAL_CACHE_DIR:-$ROOT/.temporary/zig-cache/global}"
export ZIG_LOCAL_CACHE_DIR="${ZIG_LOCAL_CACHE_DIR:-$ROOT/.temporary/zig-cache/local}"
exec zig cc -target riscv64-linux-musl "$@"
