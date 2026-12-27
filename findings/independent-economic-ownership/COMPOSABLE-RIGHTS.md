# Composable independent economic rights

This milestone adds an executable Rust host reference and leaves the frozen full-claim VM contracts intact. It starts from the published [qualification checkpoint](https://github.com/Ticoworld/Morph/tree/f8561737235b6bab1e71c7530aaf167a6c42c760) and the local integration roadmap. [Reference model](../../crates/morph-core/examples/composable_rights/model.rs) · [Synthetic driver and tests](../../crates/morph-core/examples/composable_rights/main.rs) · [Integration roadmap](INTEGRATION-ROADMAP.md)

## Architecture and representation

| Layer | Minimal interface |
| --- | --- |
| Core Factory | Supply an independently authenticated live view of chain and Factory Type identity, capability/version, governance commitment, certificate round, lifecycle phase, committed economic root, and bound per-asset custody with locks and OutPoints. Expose the native reserve and State carrier as separate capacities. Validate custody renewal and all physical spends. |
| Economic extension | Verify the allocation preimage, derive an approval digest, stage owner-authorized deltas, and return successor economic commitments or a withdrawal accounting effect. Withhold the entire staged result if any leg fails. |
| Application | Discover peers, set quantities and price, negotiate, deliver and retain approvals, acquire trusted core observations, choose fees, build transactions, submit, monitor and reconcile. |

The `CoreView` boundary is provisional. The model accepts only capability 1 in Open phase. The synthetic driver supplies the view as trusted test input. An owner package cannot establish current chain state. In an integration, the adapter must establish canonicality, the authenticity of the Type and State, correct backing for each asset, physical live bindings, and whether outstanding approvals from another round can be used. A change of physical Vault reference in the model only represents a successor already independently authenticated by core.

| Representation | Benefits and costs |
| --- | --- |
| Split and merge individual claims | Keeps lots, origin and per-claim conditions explicit. Repeated splits grow the record set and need fresh identifiers, merge rules and recovery of all relevant lots and witnesses. |
| Aggregate owner balances | One outstanding quantity per asset and owner, with simple subtraction and addition. Fungible claims compact automatically, at the cost of lot provenance and per-claim conditions. Different payout locks must not be merged. |
| Authenticated entitlement records | Commits balances or individual lots. A full ordered snapshot gives simple validation and restoration with linear witness bytes. A sparse commitment can reduce per-transition proof disclosure and size, but introduces proof generation, availability and canonical update rules. |

The model uses **authenticated aggregate buckets**, keyed by asset, compressed owner key and payout lock within a Factory. Its ordered full snapshot is committed with the sequence. Zero buckets are pruned. Each quantity is an exact checked `u128`. The JSON wire image is a Rust model encoding, with no compatibility promise for JavaScript numeric handling or production consensus. Before integration, specify a bounded canonical codec, allocation limits and exact proof semantics. Reserve and State carrier are distinct native CKB fields. Token quantities never change those fields.

## Transition rules

For Factory `f`, asset `a`, owner identity `o`, let `E(f,a,o)` be a nonnegative outstanding amount, `L(f,a) = sum_o E(f,a,o)`, and `B(f,a)` the corresponding business backing. A valid allocation satisfies `L ≤ B`. Source snapshots must match the independently authenticated root, core round and lifecycle context.

- **Partial transfer.** Preconditions include a known asset, positive amount `x`, sufficient outgoing balance and approval of the complete ordered terms from each debited owner. Debit and credit exactly `x` in the same Factory and asset. All debits use source balances, so an incoming leg cannot fund an otherwise invalid outgoing leg. A receiver can merge fungible units into their existing bucket with the same payout identity.
- **Exchange.** One or two legs may be committed as a batch in the reference. Apply all checks and construct every successor before replacing any supplied Factory. Each touched Factory advances its sequence once. For each asset in each Factory, backing, liability, governance and Vault OutPoints stay fixed. Exchange amounts can differ across legs. There is no cross-asset conservation claim based on adding unlike units and no price rule. A CKB realization would carry both State outputs in one transaction with the Vaults as dependencies, following the frozen state-only fixture.
- **Independent withdrawal.** Require a current beneficiary signature over the model request, a valid source commitment, a positive outstanding amount and a replacement reference. Return the exact asset, quantity and payout lock. Lower local liability and business backing by the same amount and preserve other assets, reserve and carrier. This is a required accounting effect. The core adapter must separately authenticate the spent Vault, replacement and payout in the real transaction. The model signature is not a production CKB withdrawal witness.
- **Staleness.** An agreement commits both ordered legs and their source anchors, including the complete economic root and core authorization round. A completed transition changes the sequence and root. Same logical custody with a newly authorized physical binding may match, but a different root, round, backing, lock or profile does not. Cancellation by publication, expiry, economic migration and terminal retirement are outside this model. The frozen VM retirement experiment retains separate roster authorization.

## Portable evidence and local workflow

Each copy contains the format version, full signed agreement, and source snapshots with registry and backing preimages. Restore reads the selected copy and a **separate** synthetic core view, checks the retained sources against that view, verifies both signatures and applies the batch. Fee and transaction wrapper are outside the host model's signature and outside this demonstration's execution. The snapshot emitted by restore represents modeled confirmation. The separate recovery command uses synthetic current-beneficiary keys for subsequent transfers and withdrawals. Recovery requires the canonical post-exchange allocation and exact independently authorized release in a real adapter.

The Linux workflow creates new files, synchronizes them and atomically places them without overwriting a prior output. It uses directory synchronization and Linux hard links in a newly created directory. This is per-file persistence. Applications still need delivery receipts, journaling across files and owners, retained offers and canonical reconciliation. Model replay depends on available approval evidence and a trusted compatible view. Actual relay also requires code dependencies, fee funding and transaction inclusion. A saved approval cannot supply a missing live cell, recreate a successor or authorize a fee input.

```bash
cargo test --locked --offline -p morph-core --example composable_rights
cargo build --locked --offline -p morph-core --example composable_rights
runner="${CARGO_TARGET_DIR:-target}/debug/examples/composable_rights"
run="$(mktemp -d)"
"$runner" demo
"$runner" prepare "$run/packages"
"$runner" restore "$run/packages" alice
"$runner" recover "$run/packages" alice
"$runner" restore "$run/packages" bob
"$runner" recover "$run/packages" bob
```

Each command is a separate process. The two restores are independent replays against the same synthetic starting view. Restore invokes no signing helper. The synthetic demo uses public test seeds, no wallet, no RPC and no real assets.

The [reproduction script](../../scripts/composable-rights-reference.sh) runs the tests and the same process-separated workflow.

The milestone verification passed five focused tests and all 30 `morph-core` library tests. The focused cases include stale source and altered terms rejection, atomic rejection of an unfunded second leg, independent withdrawal authorization and a same-Factory cross-asset exchange with a token amount above `u64::MAX`. Both process-separated restores and subsequent recoveries completed. The frozen CKB contracts were left untouched and the earlier VM campaign was not repeated.

## Reference results and resource comparison

The single-Factory fixture conserved 500 CKB business units across balances 225/200/75, then 225/225/50, then paid 500 through three independent settlements. In the 75-for-125 two-Factory fixture, A stayed backed at 300 and B at 400 after the exchange. A's 225/75 and B's 275/125 remained usable. Bob later transferred 25 of his 75 in A to Carol, then five beneficiary settlements exhausted the business backing. In the cross-asset example A retained 500 CKB and 900 token units, while B retained 400 CKB and 600 token units at exchange. Seven independent settlements reduced the four asset lanes to zero. These are synthetic units. Native reserves and State carriers stay separate on each path.

| Measurement | Frozen whole-claim VM experiment | Composable host experiment |
| --- | --- | --- |
| Owners and records | Four distinct fixture economic owners across two Factories, two populated claim records per Factory and a three-record wire bound. | Two owners across four buckets immediately after the unequal partial exchange. Three owners and five buckets after a further transfer. No qualified on-chain cardinality limit. |
| State and agreement | 395-byte Factory State with registry commitment, 342-byte registry frame, 1,908-byte portable witness frame. | Unequal partial example allocation JSON grows from 303 to 575 bytes for A and 299 to 576 for B. The signed agreement is 2,018 bytes. Each retained package with both source preimages is 4,702 bytes. |
| Exchange and recovery count | One confirmed-style paired VM transaction, later beneficiary withdrawals and custody rebinding exercised. | One modeled atomic application, one later transfer and five withdrawal transitions for the 75-for-125 CKB case. No chain transactions are constructed. |
| Resources | 3,637 serialized transaction bytes, about 10.4 million VM cycles and 10,000 shannons in the frozen fixtures. | No VM cycles, chain transaction bytes, occupied capacity or fee measurement. JSON sizes are host evidence only and do not estimate an on-chain proof. |
| Recovery evidence | Committed registry/manifest, live pair and exact signature for each later withdrawal. | Complete terms, signatures and source preimages for restoration. For an actual release, retain the canonical successor allocation and authenticate the live custody and payout against the beneficiary's separate authorization. |

Changing ownership reallocates liabilities inside each Factory without debiting either Vault. Moving assets between Factories requires spending custody and changes the backing vector. Even the later independent withdrawal spends custody locally. A production resource comparison should hold end states equal and account for both funding and later withdrawal costs. [Frozen VM results](QUALIFICATION.md)

## Coordination decisions

Upstream main observed at `5c13876a` already has `MORPHFX!` for exact roster-authorized member-rights exchange and rotates the certificate round while preserving Vault OutPoints. Keep that implementation and its journals core-owned. Agree the economic commitment slot or companion-State strategy, who reads it in every custody path, round invalidation when either authority moves, and compatibility with Selected, challenge, child materialisation, succession and retirement. Agree limits and an asset adapter for Type-script identity, xUDT data and extension scripts, occupied CKB capacity, asset-specific change and fees. A token Type hash in a host model does not validate an on-chain token script. [Core Factory exchange](https://github.com/Morph-Channel-Network/Morph/blob/5c13876a1620724b1c56d6a2d6eeb8acdb13057e/docs/factory-exchange.md)
