#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."

cargo clippy --manifest-path integrations/Cargo.toml --workspace --all-targets -- -D warnings
cargo test --manifest-path integrations/Cargo.toml --workspace --exclude compile-tests
pinned_toolchain=$(sed -n 's/^channel = "\(.*\)"/\1/p' rust-toolchain.toml)
cargo +"$pinned_toolchain" test --manifest-path integrations/Cargo.toml -p compile-tests

cargo check --manifest-path integrations/Cargo.toml -p no-std --target thumbv6m-none-eabi
cargo check -p er --target thumbv6m-none-eabi --no-default-features
cargo check --manifest-path integrations/Cargo.toml -p unsync --target thumbv6m-none-eabi

cargo clippy --manifest-path integrations/no-src-locations/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path integrations/no-src-locations/Cargo.toml

cargo clippy --manifest-path extras/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path extras/Cargo.toml
