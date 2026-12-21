# Correctness specification and recovery assessment

## State and ownership

Each economic state contains a monotonic sequence number, settlement allocation and bilateral signatures. The signed package is an agreed economic proposal. The on-chain State cell remains the enforceability anchor.

## Enforceability classes

- An agreed off-chain update has valid bilateral signatures and passes host validation.
- An independently enforceable update must be accepted by CKB-VM without a fresh Factory transition for that update.
- A final settlement is enforceable when the live State header, published economic state and settlement outputs agree.

The fixture produces ten agreed updates, zero independently enforceable unpublished updates and one enforceable final settlement after a single on-chain publication transition.

## Recovery evidence

A participant must retain the latest signed state, both participant signatures, the settlement descriptor and the live State outpoint. The current finalisation path does not require an operator after the latest state is published. Before publication, recovery of an older state remains possible because no challenge protocol compares sequence numbers across signed packages.

The guarantee therefore depends on bilateral signature availability for every off-chain state and on network progress for the final publication. Factory members and unrelated beneficiaries are outside this dedicated domain fixture. Binding those rights requires a new authenticated settlement-domain proof.

## Conservation and backing

The existing state-channel verifier preserves the channel's manifest, settlement descriptor, vault set and payout conservation. The fixture uses a synthetic one-domain reserve and does not yet bind two Factory Vault roots or the 1,400 CKB cross-Factory backing scenario.

## Formal requirements

A future challenge-domain design requires proofs for sequence monotonicity, stale-state rejection, timeout finality, unilateral recovery, Vault-root conservation, unrelated-claim preservation and replay resistance. Bounded VM execution cannot establish those properties formally.
