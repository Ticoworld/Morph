# Opt-in portable cross-Factory payout

This note records checkpoint `2924a8a`. The follow-up [offline recovery and reserve exit](OFFLINE-RECOVERY.md) verifies payout with both rosters offline and adds a terminal reserve exit to the opt-in profile.

The opt-in profile is for newly funded plain-CKB Factories. Each of the two current claim owners authorizes a single atomic exchange and payout against two identified, bound Open allocations. The agreement commits the chain and Factory Type identities, full economic and governance context, allocation numbers, both before and after registries and manifests. Exactly one unpaid claim in each Factory changes hands and is paid in full to the other owner’s committed lock. The corresponding business capacity funds that payout. All other records, Vault locks and member reserves are preserved.

The transaction may choose current State and Vault outpoints and a fee carrier. The selected live allocations must match the signed headers after excluding only the physical Vault outpoint commitment. The verifier separately authenticates each input Vault against its live State binding and manifest. A same-allocation renewal may replace the State and Vault together with exact full-roster approval, followed by canonical rebinding. It cannot alter amounts, registry, sequence, locks or reserve. The portable authorization does not survive an intervening allocation change, withdrawal, different custody contents, or a missing bound pair without an admissible successor.

| Design | Completion and recovery |
| --- | --- |
| Exact body with backup and alternate prepared fee inputs | Strongly binds the intended transaction. Each alternative must be signed before interruption and its dependent withdrawals must also be available. An unforeseen outpoint change still breaks the package. |
| Portable joint authorization with later exact withdrawals | Can transport joint approval across compatible wrappers. A changed joint hash still breaks the absent beneficiary’s exact withdrawal. A second portable withdrawal authorization or that beneficiary’s fresh signature is required. |
| Portable atomic exchange and payout | Both payouts are effects of the same signed economic agreement. A replacement wrapper requires no new claim-owner approval, and no later claim withdrawal is needed for either traded leg. This is the implemented bounded candidate. |
| Conditional escrow or pre-funded child outputs | Can make an alternative path or timeout enforceable. It adds a separate funding, timeout and monitoring lifecycle and changes custody. |

The approval is separate from fee authorization. A relay needs the complete signed terms, the current live State and Vault data and their dependencies, and a usable separately authorized fee cell. An old owner can recover their original claim while it remains outstanding by signing a local withdrawal. Once that withdrawal is confirmed, the stale portable agreement cannot complete. An unavailable holder retains their claim where it is still backed. The mechanism has no unsigned cancellation, timer or guarantee of transaction inclusion.

## Lifecycle and accounting

The fixture prepares two copies of the serialized authorization while Alice and Bob can both sign. Their agreement signs the pre-renewal allocations. It first checks the payout against those allocations and with a different fee input. Bob then becomes unavailable. B's distinct governance roster signs a renewal of the exact State and Vault pair, using the previously planned payout fee cell. The old payout has three unavailable inputs. B rebinds its renewed Vault and the relay builds a different payout transaction using Alice's retained frame unchanged. CKB-VM checks both Factory legs and the two exact payout outputs in that single transaction. The fixture retains bytes in two buffers. It does not add process restart or a durable delivery ceremony for this new profile.

| Factory | Business backing before the trade | Atomic payout | Unrelated liability after payout | Member reserve |
| --- | ---: | ---: | ---: | ---: |
| A | 25,000,000,000 shannons (250 CKB) | 10,000,000,000 to Bob (100 CKB) | 15,000,000,000 (150 CKB) | 40,000,000,000 (400 CKB) |
| B | 35,000,000,000 shannons (350 CKB) | 10,000,000,000 to Alice (100 CKB) | 25,000,000,000 (250 CKB) | 40,000,000,000 (400 CKB) |

Each unrelated record is unchanged at payout. The test then rebinds each residual Vault and recovers both unrelated claims with their respective beneficiary signatures. That leaves zero business liability and both member reserves intact. Renewal and payout each take 10,000 shannons from an external synthetic fee cell. The new lifecycle charges 20,000 shannons after setup. The two roots and two activations cost another 40,000 shannons in the fixture. Rebindings and local withdrawals have zero fee delta in the fixture.

In the conflict test, Alice recovers her original 100 CKB from A and A rebinds. Both inputs to the new candidate resolve, but the changed allocation fails verification. Bob's original State and backing on B are still available. An available holder can sign their own valid withdrawal. Spending the original claim and the portable payout compete for the same allocation, so a holder seeking cancellation must observe confirmation before relying on it.

## Boundaries

This profile uses Open allocations and has no 48-block selection window. A relay must observe the canonical live pairs, look for competing withdrawals or renewal, obtain a valid fee input and arrange inclusion. A compatible renewal needs the full Factory roster even while the trading owner is unavailable. Rebinding is unsigned once the admissible successor exists. A claim or custody change, unavailable scripts without compatible dependencies, or failure to obtain a fee cell can still prevent completion. All owners need the full agreement and usable chain data. Participants must use the intended State and Vault lock code when funding and approving the profile.

The test uses synthetic cells, keys and fee and payout locks. It does not qualify real fee input signing, wallet relay, zero-fee inclusion, reorgs, or production durability. This bounded profile implements no terminal member-reserve exit. Existing Factories keep their original profile. A half-published exchange under that profile still needs its exact authorized chain. VM execution provides bounded evidence for these transactions.

## Fixtures

The focused run passed all three tests. The full contract run passed all 146 tests, including the previous owner-package fixtures.

- `factory_portable_payout_survives_state_vault_and_fee_renewal` checks fee-only replacement and the live renewal, rebinding, joint payout and unrelated withdrawals with the original owner approval frame.
- `factory_portable_payout_conflict_preserves_original_owner_recovery` verifies original-owner withdrawal, rebinding, rejection against the changed live allocation, and the other Factory's intact custody.
- `factory_portable_payout_rejects_legacy_and_changed_terms` rejects the portable frame under the legacy profile, a missing counterparty signature, payout redirection, reduced backing, a missing leg, and a byte-identical Vault with an unbound outpoint.

## Reproduction

```bash
CARGO_NET_OFFLINE=true bash scripts/build-contracts.sh
cargo test --locked --offline -p morph-core --test contract_scripts \
  factory_portable_payout -- --ignored --test-threads=1 --nocapture
cargo test --locked --offline -p morph-core --test contract_scripts \
  -- --ignored --test-threads=1
```
