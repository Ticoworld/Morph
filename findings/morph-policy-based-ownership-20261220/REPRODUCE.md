# Reproduction

Use Ubuntu WSL and the pinned repository toolchain from `research/policy-based-financial-ownership`.

```sh
scripts/build-contracts.sh
cargo test -p morph-core --test contract_scripts factory_policy_owner_authorized_exchange_preserves_vaults_and_retirement -- --ignored --nocapture --test-threads=1
make contract-tests
cargo fmt --all -- --check
```

The policy fixture is in `crates/morph-core/tests/contract_scripts/factory_multi_asset.rs`. The cooperative reference fixture remains `factory_atomic_cross_roster_ownership_exchange_preserves_vaults`.

The reference regression baseline remains 129 passing tests. The policy branch adds one focused lifecycle test, so the full contract script suite is expected to report 130 passing tests after the new test is included.
