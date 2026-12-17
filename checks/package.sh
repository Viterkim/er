#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."

# Only works in the release copy from prepare.sh, er-unsync has no src of its own here.
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml)
target_dir=${CARGO_TARGET_DIR:-"$PWD/target/packaged"}

cargo package --workspace --no-verify --target-dir "$target_dir"

package_dir=$(mktemp -d "${TMPDIR:-/tmp}/er-package.XXXXXX")
trap 'rm -rf -- "$package_dir"' EXIT

mkdir "$package_dir/er" "$package_dir/er-macros" "$package_dir/er-unsync" "$package_dir/.cargo"
for package in er er-macros er-unsync; do
    # Files in a .crate all have the same old date, without -m cargo wouldn't see that they changed.
    tar -xzmf "$target_dir/package/$package-$version.crate" --strip-components=1 -C "$package_dir/$package"
done

tar --exclude=target -cf - integrations | tar -xmf - -C "$package_dir"
cp rust-toolchain.toml "$package_dir/"
cat > "$package_dir/.cargo/config.toml" <<EOF
[patch.crates-io]
er-macros = { path = "$package_dir/er-macros" }
EOF

cd -- "$package_dir"
export CARGO_TARGET_DIR="$target_dir"

# The tests already ran, this is about files or features that only the published crates miss.
cargo check --manifest-path er/Cargo.toml --all-features --all-targets
cargo check --manifest-path er-unsync/Cargo.toml --all-features
cargo check --manifest-path integrations/Cargo.toml --workspace --all-targets
cargo check --manifest-path integrations/no-src-locations/Cargo.toml --all-targets
cargo check --manifest-path integrations/Cargo.toml -p no-std -p unsync --target thumbv6m-none-eabi
