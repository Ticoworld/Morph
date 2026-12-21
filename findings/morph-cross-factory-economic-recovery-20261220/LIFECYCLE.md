# Lifecycle evidence

Fixture: `factory_cross_roster_economic_dispute_recovers_both_exchanged_and_unrelated_claims`

1. Initialize two independently governed dispute-enabled Factories with disjoint rosters and owner authorization commitments.
2. Activate both Factories against their own Vaults.
3. Publish older and newer economic votes independently for both Factories.
4. Reject stale replay on both domains.
5. Select both newer states after the 48-block challenge delay.
6. Recover Bob's exchanged claim from Factory A.
7. Recover Alice's exchanged claim from Factory B.
8. Leave unrelated records intact in both registries.

Recorded output:

```text
cross_factory_economic_dispute selected_a=PASS selected_b=PASS
bob_recovery=PASS alice_recovery=PASS
bob_cycles=2732291 alice_cycles=2699469
backing_a=25_CKB backing_b=35_CKB
```

Both selections and both recoveries execute in local CKB-VM. The domains settle independently, so the fixture demonstrates consistency of the selected mappings and recovery outcomes rather than atomic cross-domain commitment.
