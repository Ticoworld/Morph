# Cross-Factory settlement when a participant goes offline

**Can either owner finish after one Factory accepts the new allocation and the other owner goes offline?** Under the existing exact-transaction profile, yes if the remaining owner already has the compatible signed vote, the exact four-signature joint settlement and the other evidence needed to execute that chain, and its inputs are still live. A missing approval or a changed joint input can stop completion. The fixture does not establish a general way to finish a half-published exchange.

The new opt-in profile funds a different Factory type. The two original claim owners authorize one transaction outcome that pays both agreed beneficiaries directly. Both Factory legs execute atomically. The exchanged claim records become paid in full in the same operation, so the recipients do not hold transferred outstanding claims that need a later withdrawal. This profile has no migration or repair route for an exchange already half-published under the existing profile.

## What was checked

| Question | Implementation and test evidence |
| --- | --- |
| Does the agreement fix the deal? | The digest binds the ordered Factory Type identities, both allocation headers with only the physical Vault outpoint root excluded, and both before/after registries and manifests. The verifier allows one unpaid record change per side, checks the reciprocal recipient key and lock, and requires exact plain-CKB payouts. It preserves the other records, member reserves and State carriers. |
| Which input changes are compatible? | Each live State must match the signed economic context. Its current commitment authenticates the exact live Vault and manifest. A different fee cell can fund the same application-level payout. The fee payer must independently authorize its input. Changed backing, claims or an unbound Vault substitute cannot stand in for the approved allocation. |
| What if Bob and both rosters are offline? | Alice can use an available compatible pair and the retained owner approvals without further owner or roster signatures. The renewal fixture also replays a successor transaction the full B roster signed **before** it became unavailable. Its rebinding needs no signer. These results do not authorize creation of a new successor without the roster or allow a relay to restore a missing live cell from saved bytes. |
| What can beneficiaries and members recover? | Both trading payouts are immediate. An unrelated beneficiary can withdraw from the rebound residual Vault with their own exact withdrawal signature. A member-reserve exit has separate conditions: authenticated zero claims, zero business capacity, live bound custody, and exact full-roster approval. The fixture exits once the rosters return. |
| What evidence can an owner retain? | The existing-profile fixture exports all seven packed transactions and witnesses, with registry/manifest data and exact external cell descriptions. A fresh process uses one owner's file plus a separate synthetic live view. It rejects missing or invalid evidence and checks the whole remaining chain before submission. The opt-in fixture retains two copies of the portable approval frame in memory. |

The incompatible-allocation fixture also exercises a competing original-owner withdrawal. The original owner recovers their own claim first, and the previous portable agreement fails against the changed live allocation. The counterparty's original claim remains backed. This is a confirmed withdrawal path requiring that owner's signature and timely inclusion.

## Accounting and reproduction

The opt-in lifecycle starts with 250 CKB business backing in A and 350 CKB in B. It pays Bob 100 CKB from A and Alice 100 CKB from B, then pays unrelated claims of 150 CKB and 250 CKB respectively. Each 400 CKB member reserve is released only after that Factory reaches zero liability. Each exit separately returns its 1,000 CKB synthetic State carrier. The offline fixture charges 40,000 shannons after setup and another 40,000 for the two roots and activations. The fee cells are synthetic, and the rebinds and unrelated withdrawals use zero fee delta.

```bash
CARGO_NET_OFFLINE=true bash scripts/build-contracts.sh
cargo test --locked --offline -p morph-core --test contract_scripts preauthorized_completion \
  -- --ignored --test-threads=1
cargo test --locked --offline -p morph-core --test contract_scripts factory_portable_ \
  -- --ignored --test-threads=1 --nocapture
cargo test --locked --offline -p morph-core --test contract_scripts \
  -- --ignored --test-threads=1
```

The tests use synthetic keys, local CKB-VM and a live-cell harness. They depend on receipt of complete approvals, authentic current cells and code dependencies, independent fees and timely inclusion. The existing dispute fixture checks relative maturity with synthetic heights. The opt-in profile operates against Open allocations without that challenge delay. The results provide bounded execution evidence. They do not qualify network relay, zero-fee inclusion, reorg handling, durable delivery of the opt-in agreement, or production use.

The review reran 8 existing-profile focused tests, 4 opt-in focused tests, and all 147 contract regression tests successfully with freshly built RISC-V contracts. The package test now reports a stage-specific error for an invalid capacity total or fee balance. A malformed withdrawal tests that rejection before any publication step.

[Portable verifier and reserve exit](../../contracts/morph-script-common/src/factory_multi_asset_runtime/portable_payout.rs) · [Portable lifecycle fixtures](../../crates/morph-core/tests/contract_scripts/factory_portable_payout.rs) · [Owner package and restart fixture](../../crates/morph-core/tests/contract_scripts/factory_owner_packages.rs) · [Changed-input fixtures](../../crates/morph-core/tests/contract_scripts/factory_changed_inputs.rs) · [Offline recovery details](OFFLINE-RECOVERY.md)
