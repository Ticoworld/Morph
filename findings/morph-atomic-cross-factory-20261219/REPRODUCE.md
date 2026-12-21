# Reproduction

From the local branch `research/owner-authorized-cross-factory`:

```sh
scripts/build-contracts.sh
cargo test -p morph-core --test contract_scripts factory_atomic_cross_roster_ownership_exchange_preserves_vaults -- --ignored --nocapture --test-threads=1
make contract-tests
cargo fmt --all -- --check
```

Recorded focused result:

```text
atomic_exchange bytes=4642 exchange_cycles=38626050
a_governance_cycles=7163160 b_governance_cycles=7186396
bob_recovery bytes=2252 cycles=2762099
alice_recovery bytes=2252 cycles=2701402
unrelated_a_recovery bytes=2252 cycles=2700669
unrelated_b_recovery bytes=2252 cycles=2696320
a_retirement_cycles=8165286 b_retirement_cycles=8165393
economic_backing_ckb=1400 vaults_unchanged=1 owner_signatures=2 governance_signatures=6
```

The full contract regression suite passed 129 tests, including the atomic exchange fixture. All funds and keys are synthetic and all execution is local CKB-VM.
