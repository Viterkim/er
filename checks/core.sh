#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."

cargo fmt --all --check

cargo +1.89.0 check --workspace --all-features --all-targets
cargo +1.89.0 check -p er --no-default-features --all-targets
cargo +1.89.0 check -p er-unsync --no-default-features --all-targets
cargo +1.89.0 check -p er --no-default-features --features stack_traces --test saved
cargo +1.89.0 check -p er --no-default-features --features macros,stack_traces --test saved --test tree
cargo +1.89.0 check -p er --no-default-features --features src_locations --test api
cargo +1.89.0 check -p er --no-default-features --features macros --all-targets
cargo +1.89.0 check -p er --no-default-features --features macros,src_locations --test format

cargo +1.89.0 test -p er --all-features --test saved --test format --test derive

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
