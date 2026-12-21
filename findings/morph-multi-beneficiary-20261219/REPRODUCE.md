# Reproduction

Use the frozen local branch `research/multi-beneficiary-shared-vault` from the commit history rooted at `db92202c24c440f0d877abdd81f972d1ae14ce5d`.

From the repository root:

```sh
scripts/build-contracts.sh
cargo test -p morph-core --lib experimental_ownership -- --nocapture
cargo test -p morph-core --test contract_scripts -- --ignored --nocapture --test-threads=1 factory_three_beneficiary_registry_preserves_claims_through_recovery_and_governance
cargo test -p morph-core --test contract_scripts -- --ignored --test-threads=1
cargo fmt --all -- --check
```

On Windows, run the contract build inside WSL from the same checkout. The test commands use the pinned Rust toolchain and local synthetic CKB-VM contracts.

Recorded result for the final lifecycle run:

```text
factory_three_beneficiary_registry_preserves_claims_through_recovery_and_governance ... ok
three_beneficiary_registry lifecycle first_recovery_bytes=2252 retained_materialisation_bytes=4355 third_recovery_bytes=2252 second_recovery_bytes=2252 final_retirement_cycles=8203955
full ignored contract suite: 128 passed, 0 failed
```

The fixture creates synthetic beneficiary locks and keys, a plain CKB Vault, a three-record registry, local State and Vault scripts, and synthetic fee/carrier cells. It does not use a node, deployment or real funds.

