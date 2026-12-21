# Architecture decision record

## Decision

Use a bounded authenticated claim registry for the three-beneficiary shared-Vault experiment.

Factory State adds a registry root, aggregate outstanding liability and record count. The registry is a canonical sorted collection of up to three records. Each record binds a claim identifier, beneficiary lock hash, beneficiary public key, total amount and settled amount. A recovery witness carries the complete old and new registry images. CKB-VM recomputes both commitments, checks the aggregate, proves exactly one record's settled amount increased by the payout and requires every unrelated record to remain byte-identical.

## Alternatives

Direct claim slots make the local proof simple but grow State linearly and require profile-specific layouts. A sparse Merkle registry keeps State compact and gives logarithmic recovery witnesses, but it adds key-space, empty-subtree, proof-direction and aggregate-root logic that is not yet qualified in this codebase. The bounded registry gives the shortest correctness argument for three claims and was selected for executable evidence.

## Preserved guarantees

- Factory members still authorize ordinary State updates and materialisation.
- Beneficiaries authorize only their own recovery transaction.
- The economic root remains bound to the shared Vault.
- Unrelated claims survive governance, recovery and retained member materialisation.
- The Vault business lane decreases exactly by the settled claim amount.
- A terminal retirement requires zero aggregate outstanding liability.
- Member child exits remain independently usable while claims stay in the retained Factory.

## Demonstrated boundary

The profile demonstrates three independent shared-Vault recoveries in different order, continued Factory operation after the first recovery, member recovery from a reserve child while two claims remain backed and final retirement after the registry aggregate reaches zero. It does not qualify partial withdrawals in VM, sparse Merkle proofs, multiple assets, cross-Factory exchanges, reorg/finality behavior, production occupied-capacity budgeting or formal verification.
