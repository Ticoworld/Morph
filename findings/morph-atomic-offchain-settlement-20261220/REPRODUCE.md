# Reproduction

From Ubuntu WSL, with the repository pinned toolchain:

```sh
cd /mnt/c/Users/timot/Desktop/2026/CKB/QuotaCell-Research/Morph/research-current-20261219
make contract-tests
cargo test -p morph-core --test contract_scripts \
  factory_cross_roster_economic_dispute_recovers_both_exchanged_and_unrelated_claims \
  -- --ignored --nocapture --test-threads=1
```

Expected focused evidence includes:

```text
selected_a=PASS selected_b=PASS joint_settlement=PASS
bob_recovery=PASS alice_recovery=PASS
backing_a=25_CKB backing_b=35_CKB
```

The full suite currently reports 134 passed and 0 failed. All keys, assets and cells are synthetic and local.
