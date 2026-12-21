# Atomic cross-Factory ownership exchange specification

## Scope

This experiment starts from the bounded three-claim registry profile at `0db1a74` and runs on a separate local branch. It creates two disjoint three-signer Factories. Factory A carries a 400 CKB member reserve, a 100 CKB Alice claim and a 150 CKB unrelated claim. Factory B carries a 400 CKB member reserve, a 100 CKB Bob claim and a 250 CKB unrelated claim. Each Vault therefore carries 650 CKB of economic value and the pair carries 1,400 CKB. State carriers, occupied capacity and fee cells are separate geometry.

The exchange changes only the beneficiary identity in the 100 CKB record on each Factory. Alice's record in Factory A becomes Bob-owned and Bob's record in Factory B becomes Alice-owned. Both Vault manifests, capacities, economic roots, member commitments, claim amounts and unrelated records remain unchanged.

## Correctness properties

- The transaction consumes exactly two Factory State cells and two Factory Vault cells and produces both States and both Vaults.
- Each Factory State changes its registry root while preserving its economic root, member commitment, manifest commitment, Vault outpoint commitment, reserve and claim amounts.
- Exactly one 100 CKB record changes in each registry. Every unrelated record remains byte-identical.
- Alice and Bob each sign the exact transaction hash as the current owner of the record they relinquish.
- Both complete three-member governance rosters sign the same exchange body in separate Factory domains.
- No Factory participant is added, removed or substituted. Alice and Bob remain beneficiaries only.
- Both Vaults remain fully backed throughout the transaction. No Vault value moves between Factories.
- The exchange either produces both updated State/Vault pairs or is rejected. Separate publication of one Factory's state is not part of this transition.
- Beneficiary recovery after the exchange uses the updated registry owner and the original Factory Vault backing.
- The unrelated 150 CKB and 250 CKB records remain recoverable by their original beneficiaries.
- Normal governance continuation and terminal retirement remain available after the exchange.

## Architectural comparison

### Jointly authorized exchange

Both Factory rosters and both current claim owners sign one transaction. This is the clearest correctness argument in the current codebase. It adds coordination between the two governance groups and the two owners, but it preserves existing Factory custody checks and makes atomic completion directly enforceable by the two Factory Type scripts.

### Owner-authorized exchange under pre-established rules

Owners could sign an exchange under a precommitted policy without fresh Factory signatures. This reduces coordination after policy enrollment, but the policy would need to be authenticated by every Factory operation that can mutate the registry or consume the Vault. The current profile has no such policy root and cannot safely qualify this path in the core experiment.

### Independently recoverable child arrangement

A child can place a selected claim under an independent lock and make a transfer practical. It changes custody and moves collateral into the child arrangement. It is a comparison path and does not satisfy the primary no-Vault-movement objective.

## Decision

Implement the jointly authorized exchange as an explicit experimental witness. The exchange frame carries the old and new canonical registry images for both Factories, three-member governance signatures for both rosters and Alice and Bob owner signatures. The runtime verifies the entire cross-Factory body from either Factory Type invocation. The Vault locks require the same exchange frame and validate their own unchanged economic root and State pairing.

## Lifecycle obligations

1. Create and activate both Factory State/Vault pairs.
2. Establish the Alice, Bob and unrelated claim records in the two State registries.
3. Execute the jointly signed exchange with both Vaults retained at their original capacities.
4. Recover Alice from Factory B and Bob from Factory A independently.
5. Continue ordinary governance on both Factories.
6. Recover the unrelated 150 CKB and 250 CKB claims.
7. Retire both Factories and recover all remaining member reserves.

The fixture also tests swapped owner signatures, changed unrelated records, changed Vault capacity, changed Factory membership, missing second Factory State and a one-sided vote candidate.

## Evidence boundary

The implementation can qualify one plain-CKB, equal-value, full-record ownership exchange between two separate Factory registries. It does not qualify unequal amounts, partial transfers, multiple asset Types, more than one exchanged record per Factory, owner-only exchange policy, reorg/finality behavior, production occupied-capacity economics or formal verification.
