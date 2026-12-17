#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."

workspaces=$(find . -name target -prune -o -name Cargo.toml -exec grep -l '^\[workspace\]' {} +)
for manifest in $workspaces; do
    cargo fmt --manifest-path "$manifest" --all --check
done

cargo test --workspace --all-features
cargo test -p er --no-default-features --test api --test snapshot
cargo test -p er --no-default-features --features stack_traces --test saved
cargo test -p er --no-default-features --features macros,stack_traces --test saved --test tree
cargo test -p er --no-default-features --features src_locations --test api
cargo test -p er --no-default-features --features macros
cargo test -p er --no-default-features --features macros,src_locations --test format

# Lints
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p er --all-targets --no-default-features -- -D warnings
cargo clippy -p er --all-targets --no-default-features --features macros -- -D warnings

# Docs
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
RUSTDOCFLAGS="-D warnings" cargo doc -p er --no-default-features --no-deps
RUSTDOCFLAGS="-D warnings" cargo doc -p er-unsync --no-default-features --no-deps
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps
