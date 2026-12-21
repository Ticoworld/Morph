# Executed lifecycle evidence

Fixture: `factory_policy_owner_authorized_exchange_preserves_vaults_and_retirement`

1. Two disjoint three-member Factories initialize with compatible policy commitments.
2. Factory A carries 400 CKB reserve, Alice's 100 CKB claim and an unrelated 150 CKB claim.
3. Factory B carries 400 CKB reserve, Bob's 100 CKB claim and an unrelated 250 CKB claim.
4. Both Factories activate in local CKB-VM.
5. A policy exchange changes Alice's and Bob's economic ownership with two owner signatures and no governance signatures.
6. Vault capacities, economic roots, Factory rosters and unrelated claims remain unchanged.
7. Both Factories reactivate and perform ordinary governance updates under their original three-member rosters.
8. Alice and Bob recover their exchanged 100 CKB claims independently.
9. The unrelated 150 CKB and 250 CKB claims recover independently.
10. Both Factories retire through the canonical two-roster child arrangement and release the remaining 400 CKB reserve per Factory as two 200 CKB member exits.

Recorded focused output:

```text
atomic_exchange policy_only=true bytes=4642 exchange_cycles=10539434
economic_backing_ckb=1400 vaults_unchanged=1 owner_signatures=2 exchange_governance_signatures=0
post_exchange_governance_signatures=6
a_governance_cycles=7220248 b_governance_cycles=7202214
bob_recovery_bytes=2252 bob_recovery_cycles=2696982
alice_recovery_bytes=2252 alice_recovery_cycles=2681096
unrelated_a_recovery_bytes=2252 unrelated_a_recovery_cycles=2697940
unrelated_b_recovery_bytes=2252 unrelated_b_recovery_cycles=2730540
a_retirement_cycles=8144968 b_retirement_cycles=8162058
```

The cycle figures are one local pinned-toolchain run and may vary with VM cache. The transaction uses exact shannon accounting. 1 CKB equals 100,000,000 shannons.
