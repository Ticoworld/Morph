# Reproduction

Use Ubuntu WSL and the pinned repository toolchain from `research/independent-economic-settlement`.

```sh
scripts/build-contracts.sh
cargo test -p morph-core --test contract_scripts factory_policy_batched_exchange_preserves_vaults_and_retirement -- --ignored --nocapture --test-threads=1
cargo test -p morph-core --test contract_scripts factory_policy_owner_authorized_exchange_preserves_vaults_and_retirement -- --ignored --nocapture --test-threads=1
make contract-tests
cargo fmt --all -- --check
```

The executable fixtures are in `crates/morph-core/tests/contract_scripts/factory_multi_asset.rs`. The policy batch wire path is implemented in `contracts/morph-script-common/src/factory_multi_asset/state.rs` and verified in `factory_multi_asset_runtime.rs`.

The 130-test reference baseline remains available at `52f42b1`. The new batch fixture raises the full contract script suite to 131 passing tests.
