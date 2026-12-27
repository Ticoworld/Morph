#!/usr/bin/env bash
set -euo pipefail

cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
cargo test --locked --offline -p morph-core --example composable_rights
cargo build --locked --offline -p morph-core --example composable_rights

runner="${CARGO_TARGET_DIR:-target}/debug/examples/composable_rights"
run="$(mktemp -d)"
"$runner" native
"$runner" demo
"$runner" prepare "$run/packages"
for owner in alice bob; do
    "$runner" restore "$run/packages" "$owner"
    "$runner" recover "$run/packages" "$owner"
done
printf 'Retained synthetic files under %s\n' "$run/packages"
