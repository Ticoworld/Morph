# Voluntary Factory Departure Through Atomic Succession

Can a member leave a Factory while the remaining members keep their funds in shared custody and operate without the departing member’s signature? Morph binds each Factory to a participant commitment. Ordinary rights updates preserve that commitment, and even a member whose claim falls to zero remains part of the signing roster. A withdrawal can therefore settle Alice’s claim while leaving Bob and Charlie dependent on her for future all-member authorizations. This research examines a voluntary three-to-two departure from a Factory with one native-CKB Vault. [Membership-change criteria](https://github.com/Morph-Channel-Network/Morph/issues/48) · [Factory rights adjudication](https://github.com/Morph-Channel-Network/Morph/issues/65)

## Design choice

The comparison starts with a bound, resolved Factory and ends with an active successor.

| Approach | Custody and authority |
| --- | --- |
| Wallet settlement and fresh funding | The old roster authorizes terminal settlement to individual wallets. Bob and Charlie can recover their wallet outputs independently during the interval, then fund and activate a new Factory. This takes three transactions and interrupts shared custody. |
| Atomic succession | One transaction pays Alice and transfers the surviving funds directly into a fresh Factory. A second transaction binds the successor Vault. The retired roster authorizes the handoff, and the successor roster accepts the same transaction under a separate signature domain. |
| In-place membership change | Retained funds could stay in shared custody under the existing Factory identifier. The design would need a membership generation bound into authorizations, rights proofs and recovery records to distinguish old and new authority. Vault activation would still require a verified binding scheme. |

Atomic succession preserves shared custody and keeps Morph’s fixed membership commitment within each Factory identity. It adds a dedicated transition between identities, with new verification and recovery-coordination requirements at that boundary. Wallet settlement remains a fallback for designs that can tolerate the break in shared custody. [Design comparison and host model](WO-MORPH-MEMBER-DEPARTURE-02/decision.md) · [Wallet-settlement model](WO-MORPH-MEMBER-DEPARTURE/decision.md)

## The succession mechanism

1. **Resolve the old allocation.** The source must be a phase-versioned, resolved Factory with its Vault bound. The bridge verifies the exact source State and Vault and authenticates the complete old ReserveClaim snapshot against the selected rights root. The old roster retains authority until the bridge spends that source.
2. **Retire the source and create the successor.** All three old members authorize the exact bridge body. The two survivors sign the same body and witness terms under a separate recovery domain. The bridge consumes the old State and Vault and creates a wallet payout for Alice, a fresh successor State and its Vault. The successor identity derives from the old State input and the successor State output index. The new rights root commits to the surviving ReserveClaim records. The signed terms bind Alice’s payout lock and the agreed allocation of reserve and State carrier capacity.
3. **Bind the successor Vault.** Anyone holding the activation data and an external fee cell can bind the exact bridge-produced Vault by OutPoint without a member signature. During the interval the funds remain in successor custody. Once activated, the new Factory uses its two-member roster. Previously materialised children keep their original cells and bilateral authority.

The bridge requires an immutable succession-capable Factory Type and Vault Lock from initial funding. Changing the successor’s script cannot authorize spending a legacy input. The CKB-VM legacy control rejected the attempted bridge. [Succession verifier](../contracts/morph-script-common/src/factory_multi_asset_runtime/succession.rs) · [Legacy control](../crates/morph-core/tests/contract_scripts/factory_succession.rs)

## CKB-VM evidence

The TestTool fixture used synthetic participants and funds with real signature verification. It opened an epoch, published an allocation certificate, corrected it with a higher certificate and selected the matured allocation. The bridge then paid Alice under her wallet lock. From the same unbound successor State, two activations with distinct fee inputs passed VM verification. One was applied to the fixture ledger. Bob and Charlie jointly authorized a rights update, Bob alone authorized a 300 CKB reduced withdrawal, and permissionless rebind restored the Vault binding. The previously materialised Bob–Dana child independently activated, published its saved state and recovered using its existing bilateral authority.

The VM rejected an underpayment to Alice, an incorrect recovery signature domain, an unauthenticated rights snapshot, activation against the old Vault and a successor update signed by the wrong roster. The separate fixture ledger rejected duplicate application of the consumed bridge. Both focused tests passed, and the contract regression suite passed 118 tests including those two. [VM qualification and reproduction commands](WO-MORPH-MEMBER-DEPARTURE-03/qualification.md)

## Capital and measured costs

The bridge distributed **10,600 CKB** of old shared custody. Alice received **2,100 CKB**, comprising her **2,000 CKB** selected claim and **100 CKB** of agreed reserve. The successor retained **8,500 CKB**, comprising **6,900 CKB** of business capacity, **600 CKB** of reserve and the existing **1,000 CKB** State carrier. The surviving claims totalled **6,500 CKB**. The other **400 CKB** of business capacity stayed in shared custody. The child’s **1,500 CKB** was already held in its own Vault and State carrier.

| Accepted path | VM cycles | Serialized bytes | Fixture fees |
| --- | ---: | ---: | ---: |
| Succession bridge | 23,210,421 | 2,597 | 0.05 CKB |
| Bridge and successor activation | 25,158,876 | 3,853 | 0.10 CKB |
| Full 16-transaction lifecycle | 138,602,229 | 33,616 | 0.7501 CKB |

The handoff adds zero fresh Factory custody capital. The fixture used two 1,000 CKB fee cells and returned 999.95 CKB from each. The **29,000.0502 CKB** of gross seeded capacity covers the full fixture, including initial custody and fee liquidity. The experimental Factory prefunded **300 CKB** more reserve than the legacy control. That amount reflects the fixture’s allocation and reserve choices. Bridge outputs occupied **456, 105, 61 and 61 CKB** in output order. Deployment capital, native fees and exit-liveness funding remain unmeasured. [Per-transaction measurements](WO-MORPH-MEMBER-DEPARTURE-03/qualification.md#measurements) · [Full capital reconciliation](WO-MORPH-MEMBER-DEPARTURE-04/acceptance-review.md#capital-accounting)

## Remaining research

The VM evidence covers an authorized departure on one synthetic branch. The host model exercises interrupted delivery, rollback and replay against a competing old-State spend, and a lone survivor’s fallback, maturity and eligible claim using idealized journals, receipts and chain observations. If the bridge is orphaned, the old authority can become live again and further progress can require renewed consent. Recovery of an already materialised child depends on its own continued canonical inclusion and possession of its saved recovery data.

The successor signatures establish acceptance of the exact bridge. Durable recovery packet delivery, signer reservations, crash recovery and fair exchange remain open. Production qualification also requires review of script-group binding and native-node testing of confirmation, maturity, competing spends, reorg handling and exit liveness. Joins, key rotation, unavailable-member removal and general asset and obligation accounting remain outside the evaluated profile. [Atomic succession host-model tests](WO-MORPH-MEMBER-DEPARTURE-02/tests.rs) · [Research acceptance and outstanding requirements](WO-MORPH-MEMBER-DEPARTURE-04/acceptance-review.md)
