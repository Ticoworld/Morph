# Experimental ownership model

Checkpoint `7269e15` is extended locally with a separate ownership ledger and an independent claim-cell VM fixture. The ownership ledger is separate from Factory governance. Factory members authorize Factory State and Vault transitions. Beneficiaries authorize only their claim cells.

## Model

Each claim has an identity, beneficiary lock hash, total amount, settled amount and remaining backing. The ledger exposes two independent totals.

- Outstanding entitlement is the sum of `amount - settled`.
- Settled entitlement is the sum of `settled`.

The ledger accepts governance continuation only when the claim records are copied unchanged. It accepts cooperative retirement only when every outstanding amount has at least equal claim backing. A beneficiary recovery decreases that claim's outstanding amount and backing atomically. A second recovery is rejected. Factory unencumbered backing is tracked separately and cannot be used to satisfy a claim shortfall.

Implementation is in [experimental_ownership.rs](../crates/morph-core/src/experimental_ownership.rs). Its unit tests cover immutable governance continuation, single-use recovery and under-backed retirement rejection.

## CKB claim cell

The existing research `morph-extended-rights-lock` now supports a 97-byte ownership profile. Its arguments bind the claim root, the beneficiary destination lock hash and the beneficiary public key. Continuation preserves the claim root and lock. Recovery requires the beneficiary signature over the transaction hash and requires an output using the bound beneficiary lock. The prior 65-byte profile remains available for its earlier fixtures.

The claim cell is backed by 50,000,000,000 shannons in both sequences. It is not a Factory input, so Factory materialisation cannot consume or rewrite it. Its independent backing is therefore preserved across retirement.

## Beneficiary-first VM sequence

1. Build a three-member Factory with one plain CKB Vault and one independently backed claim cell.
2. Recover the claim cell with the beneficiary signature.
3. Retire the Factory through the `MORPHRT!` terminal materialisation marker.
4. Finalise the child and recover both members.

The claim settles to 50,000,000,000 shannons before retirement. The Factory retirement consumes only the Factory State and Vault. Final Factory member recovery remains independently governed by the child exits.

## Member-first VM sequence

1. Build the same Factory and independent claim cell.
2. Retire the Factory and finalise both member child exits.
3. Recover the untouched claim cell with the beneficiary signature.

The claim remains outstanding while retirement executes. The beneficiary then spends only the claim cell and settles the full 50,000,000,000 shannons. Factory member signatures never authorize that recovery.

Both sequences passed in the isolated local CKB-VM fixture `factory_independent_claim_survives_beneficiary_first_and_member_first_retirement`.

## Accounting

| Sequence | Factory member settlement | Beneficiary settlement | Claim after final step |
| --- | ---: | ---: | --- |
| Beneficiary-first | 20,000,000,000 reserve each | 50,000,000,000 | settled 50,000,000,000, outstanding 0 |
| Member-first | 20,000,000,000 reserve each | 50,000,000,000 | settled 50,000,000,000, outstanding 0 |

The Factory Vault and independent claim cell are separate backing domains. The combined synthetic value is 100,000,000,000 shannons before settlement. Factory carrier, child carrier and the external retirement fee remain governed by the existing materialisation checks.

## Supported guarantee and boundary

The supported guarantee is independent recoverability for claims represented by a separate authenticated claim cell whose backing remains outside the Factory retirement transaction. Cooperative retirement cannot delete, redirect or consume that claim cell. Governance continuation leaves its root and lock unchanged.

The model does not yet couple arbitrary claim records into the Factory State economic root. A claim represented only by off-chain metadata or by an amount that is not held in an independent claim cell remains unsupported. Such a claim could still be omitted from a member-approved Factory materialisation. Production integration would require a committed claim registry root in Factory State, atomic claim-root updates during recovery, and retirement proof that every nonzero claim is either settled or carried into an independently recoverable claim cell.

## Shared-Vault ownership extension

The next experimental profile adds a 32-byte ownership root to the economic Factory State extension. Ordinary State activation and governance preserve this root. The ownership claim-recovery frame carries the old and new roots and only permits the transition from a nonzero root to the empty root after the beneficiary payout and reduced Vault manifest are authenticated. The claim recovery keeps the economic root unchanged and preserves the Factory Vault lock identity.

The terminal retirement marker carries both the economic root and the ownership root. The Factory Type rejects terminal retirement while the source State carries a nonzero ownership root. After beneficiary recovery produces the empty ownership root, the same Factory can retire through the existing N-of-N materialisation partition and the members can recover the remaining reserve through the child exits.

The shared-Vault fixture `factory_shared_vault_ownership_root_preserves_claim_through_recovery_and_retirement` passed in local CKB-VM. It first rejects member-first retirement while the claim root is outstanding, then accepts beneficiary-first recovery, resumed activation and terminal retirement after the root is empty. Separately funded claim cells remain the independent comparison baseline in `factory_independent_claim_survives_beneficiary_first_and_member_first_retirement`.

## Member recovery while the shared claim remains outstanding

The retained shared-Vault fixture `factory_retained_shared_vault_allows_member_recovery_while_claim_remains_outstanding` exercises the stronger ordering.

1. The 50,000,000,000-shannon Factory Vault is split into a 20,000,000,000-shannon retained reserve plus the 10,000,000,000-shannon outstanding beneficiary business entitlement, and a 20,000,000,000-shannon child reserve.
2. The child recovers 10,000,000,000 shannons independently for each member while the ownership root remains nonzero and the beneficiary claim remains outstanding in the retained Factory.
3. The beneficiary recovery advances the ownership root to zero and pays 10,000,000,000 shannons from the retained Factory Vault.
4. The remaining 20,000,000,000-shannon retained reserve retires into a final child and is recovered as 10,000,000,000 shannons per member.

The members therefore recover their full 20,000,000,000-shannon reserve entitlements without beneficiary participation. The beneficiary retains an enforceable shared-Vault claim until its own authenticated recovery. If the beneficiary is unavailable, the retained Factory remains claim-backed and cannot retire, while the members' already materialised child exits remain independently usable.

The retained materialisation measured 3,622 bytes and approximately 8.2 million cycles. The ownership recovery witness measured 1,621 bytes. The final retained-floor retirement used approximately 8.2 million cycles. The existing ordinary child materialisation baseline is 3,514 bytes and approximately 8.18 million cycles. The retained ownership path adds a State-root transition, one ownership recovery and a final retained-floor retirement. It keeps the beneficiary's recovery dependency on the retained Factory State and Vault, while member recovery depends only on their child exits and the child Vault dependencies.
