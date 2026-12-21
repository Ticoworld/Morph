# Executed separate-domain lifecycle

Executed fixture name

`factory_separate_economic_domain_settles_while_factory_remains_open`

Observed stages

- Factory root funding: pass.
- Factory activation: pass.
- Ordinary governance before domain settlement: pass.
- Separate-domain recovery against shared Vault: pass.
- Canonical post-recovery Vault rebinding: pass.
- Ordinary governance after rebinding: pass.
- Owner-to-owner transfer, transfer rebinding and new-owner recovery: pass.
- Terminal retirement and member reserve recovery: pass.

Measured focused VM output

`recovery_cycles=2807259 governance_cycles=7162260 transfer_cycles=2807667 second_recovery_cycles=2741725 retirement_cycles=8249293 business_backing=250_CKB beneficiary_claims=250_CKB member_reserve_per_payout=200_CKB member_reserve_total=400_CKB carrier_capacity=1000_CKB_each fee_delta=0.0001_CKB monitoring=48_blocks`

The pre-fix failing construction remains preserved at checkpoint `0b25f9b`. Its recovery witness advanced the registry and Vault but left the State claim-registry commitment and outpoint root unchanged. The later governance input therefore described a different economic state and was rejected with `FactoryMultiAssetPartitionMismatch`.

No external publication or deployment occurred.
