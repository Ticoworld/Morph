# Executed lifecycle and accounting

The focused fixture is `factory_separate_economic_domain_settles_while_factory_remains_open` in `crates/morph-core/tests/contract_scripts/factory_multi_asset.rs`.

## Stages

1. Fund and activate one three-member Factory with a 250 CKB business Vault and two claims of 100 CKB and 150 CKB.
2. Execute ordinary governance while the economic domain is present.
3. Resolve the first domain claim. The State publishes the settled registry, reduced manifest and zero outpoint root.
4. Rebind the recovered Vault through the canonical activation transition.
5. Execute ordinary governance again under the original roster.
6. Transfer the remaining 150 CKB claim from the original owner to Carol using the opt-in domain transfer witness. The Vault capacity and business backing remain unchanged.
7. Rebind the transfer State.
8. Carol recovers 150 CKB independently.
9. Rebind the final State and retire the Factory.

## Accounting

- Business backing in the shared Vault: 250 CKB (25,000,000,000 shannons).
- Beneficiary claims: 100 CKB plus 150 CKB, totaling 250 CKB (25,000,000,000 shannons). These are liabilities against the business backing and are not additional capital.
- Member reserve at retirement: 200 CKB per payout slot, 400 CKB across the two payout slots (40,000,000,000 shannons total). This is separate from the beneficiary liabilities.
- Carriers, domain-cell capacity and transaction fees: supplied by distinct synthetic fee/carrier cells and reported separately by the fixture.
- The owner transfer moves the 150 CKB claim record from the original beneficiary to Carol. It does not move Vault capacity or create backing.

Focused final execution reported

`recovery_cycles=2807259 governance_cycles=7162260 transfer_cycles=2807667 second_recovery_cycles=2741725 retirement_cycles=8249293 business_backing=250_CKB beneficiary_claims=250_CKB member_reserve_per_payout=200_CKB member_reserve_total=400_CKB carrier_capacity=1000_CKB_each fee_delta=0.0001_CKB monitoring=48_blocks`

The preserved stale construction is rejected with `FactoryMultiAssetPartitionMismatch` when its State retains the old registry commitment and consumed-Vault outpoint root.


Conversion rule: 1 CKB = 100,000,000 shannons. Each 100,000,000,000-shannon synthetic carrier is 1,000 CKB. The 10,000-shannon fee delta is 0.0001 CKB.
