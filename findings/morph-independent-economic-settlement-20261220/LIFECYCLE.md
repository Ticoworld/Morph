# Executed lifecycle

Fixture: `factory_policy_batched_exchange_preserves_vaults_and_retirement`

1. Two disjoint three-member Factories initialize with compatible policy roots.
2. Factory A carries 400 CKB reserve, a 100 CKB claim and a 150 CKB claim.
3. Factory B carries 400 CKB reserve, a 100 CKB claim and a 250 CKB claim.
4. Both Factories activate in local CKB-VM.
5. One batch transaction exchanges both claim pairs. The 100 CKB pair and the unequal 150 CKB and 250 CKB pair settle together.
6. Four owner signatures authorize the batch. No Factory governance signatures appear in the exchange frame.
7. Both Factories continue with ordinary governance under their original rosters.
8. All four beneficiaries recover independently.
9. Both Factories retire and release the remaining reserve through independent member exits.

Recorded batch output:

```text
atomic_exchange policy_only=true batch=true trades=2 bytes=4962 exchange_cycles=19825564
economic_backing_ckb=1400 vaults_unchanged=1 owner_signatures=4 exchange_governance_signatures=0
post_exchange_governance_signatures=6
a_governance_cycles=7172489 b_governance_cycles=7243579
bob_recovery_bytes=2252 bob_recovery_cycles=2743409
alice_recovery_bytes=2252 alice_recovery_cycles=2748284
unrelated_a_recovery_bytes=2252 unrelated_a_recovery_cycles=2721425
unrelated_b_recovery_bytes=2252 unrelated_b_recovery_cycles=2743431
a_retirement_cycles=8157468 b_retirement_cycles=8185485
```

One-trade policy reference output on the same branch measured 4,642 bytes and 10,504,716 exchange cycles. The batch settles two trades in one State-consuming transaction. Two single-trade executions would require two State transitions and a normalized 9,284 bytes. The measured batch is 4,962 bytes and 19,825,564 cycles. This comparison is a local fixture normalization, not a production throughput result.

One CKB equals 100,000,000 shannons. The combined economic backing is 140,000,000,000 shannons, or 1,400 CKB. State carriers use the existing synthetic 100,000,000,000-shannon capacity floor and remain separate from economic backing.
