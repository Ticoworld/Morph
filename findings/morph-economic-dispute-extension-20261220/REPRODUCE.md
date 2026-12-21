# Reproduction

Use Ubuntu WSL and the pinned toolchain from `research/offchain-economic-state`.

```sh
scripts/build-contracts.sh
cargo test -p morph-core --test contract_scripts factory_economic_dispute_selects_latest_owner_state_with_shared_vault_backing -- --ignored --nocapture --test-threads=1
make contract-tests
cargo fmt --all -- --check
```

The fixture is in `crates/morph-core/tests/contract_scripts/factory_multi_asset.rs`. The dispute runtime extension is in `contracts/morph-script-common/src/factory_multi_asset_runtime.rs`.

The previous 132-test suite remains the reference. The economic dispute fixture raises the full contract script suite to 133 passing tests.
