#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."

export RUSTUP_TOOLCHAIN=1.89.0

cargo check --workspace --all-features --all-targets
cargo check -p er --no-default-features --all-targets
cargo check -p er-unsync --no-default-features --all-targets
cargo check -p er --no-default-features --features stack_traces --test saved
cargo check -p er --no-default-features --features macros,stack_traces --test saved --test tree
cargo check -p er --no-default-features --features src_locations --test api
cargo check -p er --no-default-features --features macros --all-targets
cargo check -p er --no-default-features --features macros,src_locations --test format

cargo test -p er --all-features --test saved --test format --test derive

cargo test --manifest-path integrations/Cargo.toml -p compile-tests --test compile accept -- --exact
cargo test --manifest-path integrations/Cargo.toml -p boundary -p boundary-consumer
