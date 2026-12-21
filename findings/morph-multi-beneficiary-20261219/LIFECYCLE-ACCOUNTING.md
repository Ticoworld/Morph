# Three-beneficiary shared-Vault lifecycle accounting

## Economic units

One CKB equals 100,000,000 shannons.

| Economic lane | Shannons | CKB |
| --- | ---: | ---: |
| Member reserve | 40,000,000,000 | 400 |
| Beneficiary 1 entitlement | 10,000,000,000 | 100 |
| Beneficiary 2 entitlement | 15,000,000,000 | 150 |
| Beneficiary 3 entitlement | 25,000,000,000 | 250 |
| Total beneficiary backing | 50,000,000,000 | 500 |
| Total Factory economic value | 90,000,000,000 | 900 |

The 400 CKB reserve and the 500 CKB claim lane are disjoint. A beneficiary claim is not also a member payout. The Factory uses three synthetic governance signers. The existing child settlement descriptor is bilateral, so this fixture has two economic reserve lanes, member A and member B. The third signer is a Factory governance signer without a separate child payout lane. A three-way economic child remains unqualified.

## Separate capacity geometry

The fixture constant `CELL_CAPACITY` is 100,000,000,000 shannons, or 1,000 CKB. It is used for State carriers, child carriers and synthetic fee/change cells. Those carriers and fee cells are separate from the 900 CKB economic accounting.

The root and active construction use a State carrier at the `CELL_CAPACITY` floor. The retained materialisation adds one child State carrier through a 1,000 CKB external carrier contribution. Fee inputs are synthetic cells sized as `CELL_CAPACITY + 10,000` or `2 * CELL_CAPACITY + 10,000` shannons in the construction helpers. The 10,000-shannon increment is 0.0001 CKB. These are fixture funding geometries, not production fee estimates or occupied-capacity measurements.

## Lifecycle ledger

| Stage | Beneficiary 1 | Beneficiary 2 | Beneficiary 3 | Member A | Member B | Factory backing |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| Root and activation | 100 CKB outstanding | 150 CKB outstanding | 250 CKB outstanding | 200 CKB reserve | 200 CKB reserve | 400 CKB reserve + 500 CKB claim lane = 900 CKB |
| After beneficiary 1 | 100 CKB settled | 150 CKB outstanding | 250 CKB outstanding | 200 CKB reserve | 200 CKB reserve | 400 CKB reserve + 400 CKB remaining claim lane = 800 CKB |
| Retained split | 100 CKB settled | 150 CKB outstanding | 250 CKB outstanding | 100 CKB child reserve available | 100 CKB child reserve available | Retained Factory 200 CKB reserve + 400 CKB claims. Child 200 CKB reserve |
| After member child exits | 100 CKB settled | 150 CKB outstanding | 250 CKB outstanding | 100 CKB settled from child | 100 CKB settled from child | Retained Factory still holds 200 CKB reserve + 400 CKB claims |
| After beneficiary 3 | 100 CKB settled | 150 CKB outstanding | 250 CKB settled | 100 CKB settled | 100 CKB settled | Retained Factory 200 CKB reserve + 150 CKB claim |
| After beneficiary 2 | 100 CKB settled | 150 CKB settled | 250 CKB settled | 100 CKB settled | 100 CKB settled | Retained Factory 200 CKB reserve, zero outstanding liability |
| Final retirement | 100 CKB settled | 150 CKB settled | 250 CKB settled | additional 100 CKB settled, 200 CKB total | additional 100 CKB settled, 200 CKB total | No Factory economic value remains |

The first recovery changes only beneficiary 1's settled amount and reduces business backing by 100 CKB. The retained split moves only 200 CKB of reserve into the child. Member exits consume only that child reserve. Beneficiary 3 then beneficiary 2 recover from the retained Factory in reverse order. The final child receives the remaining 200 CKB reserve and pays 100 CKB to each member.

At every recovery, the registry aggregate equals the sum of the two or three unsettled records. The State root and aggregate are part of the authenticated State transition. The final retirement marker binds the fully settled registry root and is accepted only with zero aggregate liability.

## Executed fixture

`crates/morph-core/tests/contract_scripts/factory_multi_asset.rs`

`factory_three_beneficiary_registry_preserves_claims_through_recovery_and_governance`

The fixture passed in local CKB-VM. It creates the three-claim root, activates it, performs ordinary governance, settles beneficiary 1, reactivates, materialises the retained Factory plus a reserve child, recovers both members from the child, settles beneficiary 3 and then beneficiary 2, reactivates the fully settled Factory and retires the remaining 200 CKB reserve.

Negative paths in the same fixture reject a changed signature, altered beneficiary payout, mutation of an unrelated record, stale aggregate liability and a repeated recovery delta.

