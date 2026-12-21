# Reproduction

Use Ubuntu WSL and the pinned toolchain from `research/offchain-economic-state`.

```sh
scripts/build-contracts.sh
cargo test -p morph-core --test contract_scripts multi_asset_offchain_economic_state_ten_signed_updates_requires_single_onchain_settlement_and_lacks_stale_rejection -- --ignored --nocapture --test-threads=1
make contract-tests
cargo fmt --all -- --check
```

The fixture is in `crates/morph-core/tests/contract_scripts/multi_asset.rs`. It uses existing CKB-VM State Type enforcement and final recovery. The test deliberately asserts both the unpublished latest-state rejection and the stale-state recovery result.

The preserved reference baseline is 131 tests. The new boundary fixture adds one test to the full contract suite.
