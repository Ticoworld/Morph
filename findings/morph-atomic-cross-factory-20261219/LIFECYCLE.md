# Atomic cross-Factory exchange lifecycle

## Economic accounting

One CKB equals 100,000,000 shannons. The fixture tracks economic backing separately from State carriers, occupied capacity and fees.

| Stage | Factory A | Factory B | Combined |
| --- | ---: | ---: | ---: |
| Initial reserve | 400 CKB | 400 CKB | 800 CKB |
| Outstanding claims | Alice 100 CKB + unrelated 150 CKB | Bob 100 CKB + unrelated 250 CKB | 600 CKB |
| Initial accounted backing | 650 CKB | 750 CKB | 1,400 CKB |
| After exchange | 650 CKB, with Alice's 100 CKB record owned by Bob | 750 CKB, with Bob's 100 CKB record owned by Alice | 1,400 CKB |
| After exchanged-owner recovery | 640 CKB | 740 CKB | 1,380 CKB |
| After unrelated recovery | 400 CKB reserve | 400 CKB reserve | 800 CKB |
| Terminal child allocations | 200 CKB per member exit | 200 CKB per member exit | 800 CKB across both rosters |

The 600 CKB claim total is paid exactly once. The 800 CKB remaining reserve is split into four independently recoverable 200 CKB member exits during terminal retirement. State carriers use the synthetic `CELL_CAPACITY` of 100,000,000,000 shannons, or 1,000 CKB, and are not included in the economic backing totals. Fee inputs add 10,000 shannons where constructed and are accounted for as transaction geometry.

## Executed lifecycle

`factory_atomic_cross_roster_ownership_exchange_preserves_vaults`

1. Factory A and Factory B are independently rooted and activated with disjoint three-member rosters.
2. Each registry carries one 100 CKB exchangeable claim and one unrelated claim.
3. One transaction consumes both States and both Vaults and produces both updated States and both unchanged-capacity Vaults.
4. The two 100 CKB records exchange owners. Alice and Bob remain external beneficiaries and do not enter either participant commitment.
5. Both Factories reactivate, then each performs an ordinary three-member governance update with its outstanding claims preserved.
6. Bob recovers 100 CKB from Factory A and Alice recovers 100 CKB from Factory B.
7. The unrelated 150 CKB and 250 CKB claims recover from their original Factories.
8. Each Factory rebinds to its unchanged Vault after recovery.
9. A dedicated terminal materialisation is built with the correct roster, Factory identity, Factory Type and shared VM context for each Factory.
10. Each terminal transaction verifies and creates a child arrangement with two 200 CKB member allocations. The child arrangement is activated, published and finalized through independent private exits for the remaining members.

Measured local output:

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

The exact cycle count varies slightly with the local build and VM cache. The focused run above is the recorded evidence for this checkpoint.

## Authorization and continuity

The exchange frame contains both old and new registry images, both old Vault manifests, complete three-member governance signatures for both rosters and Alice and Bob signatures over the exact exchange transaction and registry terms. The runtime accepts the frame only when both Factory Type groups validate the same body.

The exchange State outputs are intentionally unbound for the atomic transaction. Each Factory then performs normal activation against its unchanged Vault outpoint. Governance, recovery and terminal retirement each require the applicable Factory roster. The terminal fixture now binds the correct roster commitment for A and B independently.

## Retirement result

Terminal retirement is qualified for both Factories in the local CKB-VM fixture. Every outstanding beneficiary claim is settled before retirement. The two 400 CKB reserve lanes remain fully accounted and are released through two 200 CKB member exits per Factory. The child arrangement's private-exit path is verified in VM for each roster.

This demonstrates the complete lifecycle for the jointly authorized exchange profile. It does not establish a production guarantee for owner-only transfers or formal security.
