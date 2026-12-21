# Reproduction

```sh
scripts/build-contracts.sh
cargo test -p morph-core --test contract_scripts factory_cross_roster_economic_dispute_recovers_both_exchanged_and_unrelated_claims -- --ignored --nocapture --test-threads=1
make contract-tests
cargo fmt --all -- --check
```

The fixture is in `crates/morph-core/tests/contract_scripts/factory_multi_asset.rs`. The full suite passes 134 tests. The preserved reference baseline before this fixture is 133 tests.
