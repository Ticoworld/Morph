# Independent economic ownership integration readiness

Research candidate on `research/ownership-integration-readiness`, based on native VM checkpoint `da386918`. The proposed first profile is optional, uses one bound native CKB Vault per Factory, and supports owner operations in Open. [Integration roadmap and design alternatives](INTEGRATION-ROADMAP.md)

## Upstream compatibility

The upstream remote advertised `refs/heads/main` at `5c13876a1620724b1c56d6a2d6eeb8acdb13057e`. This is the same revision cited in the proposal. The older cached `origin/main` in the local clone pointed to its parent, `1b6f55a`. The FX commit adds a Factory Type operation, exchange package and journal paths, and CLI support. The assessment uses the advertised revision and the locally available commit object. [Pinned commit](https://github.com/Morph-Channel-Network/Morph/commit/5c13876a1620724b1c56d6a2d6eeb8acdb13057e)

| Boundary | Arthur’s core design | Proposed ownership adapter |
| --- | --- | --- |
| Authority | Both rosters authorize the exact FX transaction, including its fees. Open signing uses the latest complete local allocation and checks for pending votes. Selected uses the live allocation. | Current owners authorize the complete ordered entitlement terms against live sources. Core remains responsible for admitting the profile, authenticating the chain state, and handling its own certificates. Exact fee authorization and submission are application and core transaction concerns. |
| State and custody | FX consumes both States, preserves both bound Vault OutPoints, and rotates the non-interference commitment. Two bound Open or two Selected Factories are eligible in the upstream native CKB profile. | Reuse the two-State atomic transaction and bound Vault checks for Open. Add an independently authenticated economic root. The host uses a shared round to demonstrate invalidation, pending a decision on how to bind it to upstream certificates and rounds. |
| Lifecycle | Core handles funding and binding, publish/challenge/select, release, child materialisation, custody replacement, and voluntary succession. | Carry forward the authenticated economic root and its backing, apply an authorized ownership effect, or prove discharge. Core withdrawal must authenticate the payout and rebinding. Admission must account for surviving claims through core phase or custody changes. |
| Adoption and recovery | The FX journal persists reservations and receipts, adopts canonical outputs, and reconciles on rollback. A changed transaction requires fresh FX approvals. | Retain the owner frame and registry and custody preimages separately from canonical observations. Native VM fee substitution is prior evidence. Coordinate the two journals before attempting integrated relay, restart, or reorg handling. |

The compatible primitives are canonical State and Vault identity, the two-State transaction, separate exact custody actions, and canonical journal adoption. The unresolved interface is external-owner authority and its effect on the economic root, private roster votes, and downstream lifecycle. No upstream wire or journal format was adopted by the host implementation. [FX design and journal flow](https://github.com/Morph-Channel-Network/Morph/blob/5c13876a1620724b1c56d6a2d6eeb8acdb13057e/docs/factory-exchange.md) · [Core lifecycle ADR](https://github.com/Morph-Channel-Network/Morph/blob/5c13876a1620724b1c56d6a2d6eeb8acdb13057e/docs/adr/009-factory-disputes-and-succession.md)

## Provisional interface

Core supplies an authenticated view of chain and Factory identity, authority Type, profile, phase, governance commitment, current round, economic root, and exact bound custody. It reports business backing separately from reserve and State carrier. A production adapter must retain the exact live State reference and authenticate observation provenance. The host view represents that trust boundary with fixture data. The application supplies an allocation preimage and signed terms. The extension verifies the preimage against the root in the core view. A retained package cannot establish the live view.

| Operation | Extension input and output | Core and application responsibility |
| --- | --- | --- |
| `stage_transfer` | Source views and allocation preimages plus one owner-approved leg or a paired agreement. Returns all successor allocations together, with no mutation of the source views. | Core authenticates sources and adopts the whole batch with the appropriate roots and rounds. For exchange, both State inputs are consumed and both Vaults remain dependencies. Applications collect approvals and arrange relay and fees. |
| `stage_withdrawal` | Source view, allocation preimage, and separate beneficiary approval. Returns successor allocation and the required asset, quantity, and payout lock. | Core checks the actual spent Vault, exact payout, reduction in backing, and authorized residual Vault binding before adopting the successor. The signed request supplies the proposed successor binding. |
| Ordinary core operation | A current economic commitment that can be preserved or an extension effect to reconcile with backing. | The core adapter determines which authority and transition apply. For governance, preserve the claims and backing. For terminal retirement, require zero liability and business backing before the exact roster-authorized exit, with separate reserve and carrier accounting. |

Whole and partial transfers use the same debit-and-credit rule. A whole balance transfers its full outstanding amount, and a partial transfer leaves a positive balance. Two legs share one approval context and are staged together. Debits are evaluated from the source balances. A later exchange can use the acquired balance and a new approval. A withdrawal separately reduces liability and native backing by the paid quantity. Host buckets merge only when asset, beneficiary key, and payout lock agree. VM fixtures use explicit bounded claim IDs, so a whole bucket in this model corresponds to the accounting effect of a whole-claim exchange. The consensus claim representation is still a design decision.

The [ownership model](../../crates/morph-core/examples/composable_rights/model.rs) supplies staging and reuses the original accounting and signature checks. The [native harness](../../crates/morph-core/examples/composable_rights/native.rs) supplies modeled observations and shared-round adoption, with an approval bound to the exact Vault view. Existing composable and retained-package examples still use their historical logical-custody binding. Local signing digests, fixture amounts, and simulated round derivation are reference encodings. The eventual adapter must define canonical State identity, transaction and certificate binding, occupied capacity, and immutable Type compatibility.

## Recorded functional evidence

The [reference runner](../../scripts/composable-rights-reference.sh) completed under Rust 1.95.0 in Ubuntu WSL with cached dependencies. All eight example tests passed. The native case starts from the existing 300/400 fixtures. It exchanges 75 for 125, exchanges the acquired balances back in full, repeats the partial exchange, and transfers 25 locally. Governance preserves the economic commitment and original Vault references. The five independent settlements pay 225, 50, and 25 from A and 275 and 125 from B. The modeled terminal transitions record zero business backing and liability, with separate 400 reserve and 1,000 carrier in each Factory.

A separate case checks both orderings of a pending roster operation and paired owner exchange. A modeled confirmation invalidates the old roster source. Governance first invalidates the paired approval with no update to either economic allocation. Reapplying after restoring the synthetic predecessor produces the same successors. Another case changes one Vault OutPoint with the logical backing unchanged and verifies that an exact-source approval leaves both allocations untouched. Canonical observation and persistent journal rollback remain upstream integration work. The previous demo and both separate-process owner restores and recoveries also completed.

| Evidence class | Preserved result |
| --- | --- |
| Historical CKB-VM | `f856173` whole-claim lifecycle, `b80663b` native partial transfer, and `da386918` native partial exchange and reuse. The last saved run passed 2 focused tests and 153 contract-script regressions. [Native VM evidence](PARTIAL-EXCHANGE-VM.md) |
| Host reference | `49292ae` composable accounting and synthetic package restoration, plus the new single-interface lifecycle and round-ordering case. [Composable evidence](COMPOSABLE-RIGHTS.md) |
| Unfinished multi-asset CKB-VM | A locally retained xUDT run reached mixed exchange and two token withdrawals, then failed during construction of the third token withdrawal. Token retirement and full regression evidence remain open. |

Reproduce from this worktree with `bash scripts/composable-rights-reference.sh` using the pinned toolchain and local dependency cache. The separate `cargo test --locked --offline -p morph-core --lib` run passed all 30 core library tests. Contract tests were not rerun for this host-only milestone.

## Decisions requiring Arthur

1. **Commitment and admission.** Choose the economic root location, capability and version binding, and the exact core State, custody, and certificate fields an observer must authenticate.
2. **Ordering and journals.** Decide whether owner updates rotate the existing non-interference round or a separately enforced round, and how the latest complete or pending private vote interacts with an owner exchange. Define reservation, canonical adoption, and rollback rules for both journals.
3. **Lifecycle continuity.** Agree which operations carry the root, settle rights, or require transition restrictions, especially challenge and selection, reduced release, child materialisation, rebinding, succession, and retirement. Establish beneficiary recovery when a Factory leaves Open.
4. **Wire and deployment compatibility.** Decide how the extension coexists with member FX and immutable legacy deployments, including instance admission, cross-version pairing, recipient acceptance, and consent for any migration.

Independent work can refine the ownership effect API, bounded claim representation and capacity accounting, fixture parity, and retained-package schemas. Core integration depends on the commitment, round, lifecycle, and deployment decisions above. Additional assets remain a subsequent extension.

## Acceptance criteria for a first upstream candidate

- An opted-in native Open Factory can fund and bind its allocation, and both the core and extension resolve the same canonical State, round, root, and Vault backing. Ordinary and member-FX profiles pass their existing qualification unchanged.
- An owner-authorized whole or partial exchange commits both States atomically, preserves both exact Vault OutPoints, conserves per-Factory backing and liabilities, and preserves unrelated claims, rosters, reserves, and carriers. Both leg orders, incomplete approvals, changed terms, and a consumed source are covered.
- Actual upstream certificates and signer journals exercise both orderings of roster and owner operations, canonical adoption, restart, and rollback. A pending operation follows the agreed invalidation rule, and a losing exchange leaves each surviving backed claim exercisable.
- Core and owner fixtures exercise governance, independent withdrawal to the committed lock, authenticated rebind, and roster-authorized retirement at zero liability and backing. Every other reachable lifecycle path accounts for live claims and has an explicit admission or recovery rule.
- A relay can restore independently retained approvals and preimages, independently resolve canonical cells and dependencies, and use the agreed fee authorization without beneficiary keys. Withdrawal authorization remains separate. Native integrated VM and contract regressions pass against a pinned upstream revision.
