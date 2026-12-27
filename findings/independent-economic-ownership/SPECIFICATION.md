# Optional economic ownership capability

## Responsibilities

| Layer | Responsibilities |
| --- | --- |
| Core Factory | Membership, governance, authenticated State and bound Vault identities, custody changes, lifecycle and existing settlement. |
| Economic ownership | Authenticate entitlements and their backing, verify current-owner approval, conserve claims, apply a paired ownership update, validate beneficiary recovery and gate custody changes against outstanding liability. |
| Application | Price discovery, offers, matching, negotiation, agreement delivery, fee funding, broadcasting, monitoring and notification. The protocol does not interpret the parties' price or trading strategy. |

Opt in when funding. Prefer an explicit capability id and version in the integrated Factory. The reference uses a separate experimental Factory Type profile and existing claim-registry witness infrastructure. The legacy profile continues to use its own authorization paths. Cells pinned to earlier immutable code cannot accept the new witness. Migration, capability discovery and coexistence with a production Factory state machine require agreement with upstream.

## Entitlements and accounting

An allocation identifies the chain, Factory Type, Factory id, version and sequence, the membership and governance commitments, an economic registry and bound custody. A claim is keyed by `(Factory, asset, claim_id)` and records an owner verification key, recipient lock hash, total quantity `q` and settled quantity `s`, with `0 ≤ s ≤ q`. Outstanding liability for an asset is the sum of `q − s` over distinct claim ids. It may not exceed business backing in the authenticated Vault set. Reserve, State carrier and fees are separate quantities. A claim confers neither membership nor governance voting power.

The concrete witness supports one plain-CKB Vault per Factory and a bounded canonical registry. CKB's asset identity is implicit in this fixture. An integrated multi-asset registry needs a canonical mapping to the full asset Type and corresponding Vault accounting. A split transfer needs a rule for fresh claim identifiers, processed amounts, checked sums, and the backing and minimum output capacity of each resulting claim. Neither capability follows from full-record CKB exchange.

## Transitions

| Operation | Preconditions | Postconditions |
| --- | --- | --- |
| Fund and bind | Roster approval of exact funding and registry backed by the admitted manifest. Binding matches the originating State/Vault transaction. | An Open allocation with attributable live custody. Binding itself can be relayed without a signature. |
| Governance | Exact core roster update authorization and live bound Vault. | The reference advances governance root and sequence. Membership, claims, reserve and physical custody are unchanged. A prior exchange approval scoped to the previous allocation is stale. |
| Exchange | Two distinct compatible bound Open allocations. Each old registry agrees with its State. Both bound Vaults resolve as dependencies. Two approvals from the original owners of the changed records. Independent fee funding. | Both States appear in one transaction, with their sequences advanced. One unpaid record per side changes key and recipient only. Both original Vault OutPoints, manifests, amounts, reserves, unrelated records and roster commitments survive. No beneficiary output is created. |
| Withdraw | Live bound local State and Vault, current registry and manifest, verified claim and exact beneficiary signature. | Capacity goes to the committed lock. Settled quantity increases by the payment and business backing decreases by the same amount. Other claims and reserve survive. The successor can be rebound, then governed or used for another eligible operation. |
| Renew custody | Exact roster approval and the currently bound pair. | An identical allocation with recreated Vault and an unbound State. Canonical rebinding produces the new physical commitment. An older agreement remains usable only if its signed logical context still matches. |
| Retire | Bound custody, all registry liabilities settled, zero business allocation, exact full-roster approval and external fee. | Vault and State are consumed. Reserve and carrier are fully accounted for in terminal outputs. |

Every participant in a paired exchange predicate must accept the same transaction. Consuming both States makes commitment all-or-none on a given canonical chain. The exchange is not two independently publishable votes. If a competing local withdrawal or a governance update consumes a source first, the retained exchange may be stale. A failed exchange does not itself transfer or revoke rights. An owner whose unspent claim remains backed can authorize a local withdrawal. A new terminal reserve exit still needs the roster unless an exact valid exit was already authorized. There is no challenge timer for this Open-state mode.

## Application interface and offline recovery

The smallest interface has four operations. Read a canonical allocation and claim snapshot, prepare an ordered pair of owner changes and its signing digest, verify and apply approvals to a live transaction wrapper, and build a beneficiary withdrawal from a current committed claim. Returning a data record or unsigned body does not grant signing authority. Binding and governance remain core operations.

An owner agreement is a versioned transition authorization. It binds ordered Type identities, the chain and allocation headers (including sequence and economic context, excluding only the physical Vault binding field), before/after registries and manifests. The operation marker is signed. Swapping fee inputs or resolving identical code at a compatible dependency does not change those terms. A different Vault OutPoint is acceptable only when canonical, independently authorized custody has produced a compatible successor. The live verifier checks that new binding separately. A relay cannot create one from saved bytes.

Before publication, each participant should retain the full signed frame and a chain/context reference sufficient to locate both Factory Types and their current States and Vaults. Retain the canonical registry and manifest bytes, not just the commitments. Tag the file with the intended chain and operation version in an application envelope. On restore, parse the frame, check both authorizations, resolve the latest canonical pairs and required code, compare the signed terms and live allocations, select an independently authorized fee, and preflight the exact candidate. After confirmation, retain the new local registry and manifest for withdrawal. For a later withdrawal, a beneficiary needs the new live pair, updated witness data and an exact signature from the current owner. A relay can use a pre-signed withdrawal only if its exact body still applies. The original exchange approval does not authorize withdrawal.

The VM fixture synchronizes separate synthetic approval files, closes them, reopens the retained Alice copy and checks it against Bob's retained copy. The replay uses independently supplied live cells and exercises a replacement fee input. This covers a local file round-trip. The earlier exact-body package fixture separately covers restart in a fresh process. Delivery, crash-consistent journaling, reorg reconciliation, real fee-lock signing and network inclusion remain open.

## Integration roadmap

1. Start from Arthur's implementation at upstream `5c13876a`. Its `MORPHFX!` exchange already preserves Vault OutPoints in Open and Selected, requires both full rosters over the exact body, and rotates the vote-round commitment. Its journals reserve and persist signatures and reconcile canonical adoption. Confirm where that implementation should authenticate a separate economic root and live backing. Agree an equivalent isolation rule between core allocation certificates and economic transitions so an older private vote cannot overwrite a completed owner exchange and a stale approval cannot revive after further changes. [Factory exchange](https://github.com/Morph-Channel-Network/Morph/blob/5c13876a1620724b1c56d6a2d6eeb8acdb13057e/docs/factory-exchange.md) · [ADR 009](https://github.com/Morph-Channel-Network/Morph/blob/5c13876a1620724b1c56d6a2d6eeb8acdb13057e/docs/adr/009-factory-disputes-and-succession.md) · [Issue #69](https://github.com/Morph-Channel-Network/Morph/issues/69)
2. Agree the wire capability, asset and entitlement identities, and invariants every custody and governance transition must preserve. Keep the reference's owner approvals separate from the core roster-authored member-rights update.
3. Integrate the agreement envelope into the existing package and signer journals. Add confirmation, restart, reorg and competing-spend cases with independently held approval material. Keep negotiation and relay policy above Factory.
4. Qualify child materialisation, succession, selected-state compatibility, partial transfers and exact asset types separately before proposing defaults or a migration. The reference's narrowly scoped governance update does not establish those integrations.
