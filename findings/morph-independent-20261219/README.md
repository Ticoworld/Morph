# Morph independent research checkpoint 2026-12-19

## Baseline

- Upstream remote: `https://github.com/Morph-Channel-Network/Morph.git`
- Verified upstream main: `1b6f55ad5870f7560ffbfd6330a1638620f8b464`
- Toolchain declared by upstream: Rust `1.95.0`, `clippy`, `rustfmt`.
- Isolated worktree: `research-current-20261219`, branch `research/current-adversarial-20261219`.
- Historical worktrees and checkpoints were preserved. The prior detached checkout contains untracked `findings/` and was not modified.

## Focused hypothesis

**H: an external beneficiary can hold a parent-Factory financial claim that remains independently enforceable while the parent Factory remains the unchanged custody object.**

This is the strict form of the Factory question. The current implementation does not establish it.

## Source-level result

The current Factory reduced verifier authenticates exactly one of the Factory's listed members for every non-full operation. In `contracts/morph-script-common/src/factory_multi_asset/reduced.rs`, `signature_count()` returns `1` for reduced operations and `authorized_member()` selects the touched member. `verify_digest()` then verifies that signature against the member key in the `members` vector. The transition frame has no external-beneficiary authorization slot.

The same verifier requires `before.participants_commitment() == participants_commitment()` and requires the retained manifest's first lock hash to equal the source manifest's first lock hash. Reduced rights therefore update the Factory's existing sparse rights tree and preserve the Factory custody identity. They do not publish an independently authenticated right holder outside the member roster.

The only current external-recipient path is child materialisation. `validate_children()` binds child terms to the parent transition, source outpoint, transaction hash, source/retained manifests, Factory lock and participant commitment. This creates an independently governed child arrangement after materialisation, but it necessarily moves the selected value into child custody. It does not satisfy unchanged-parent-custody external ownership.

The full Factory path requires all listed members and rejects non-empty reduced-right lists. The Factory Type runtime also rejects transactions that present a reduced/materialisation frame without both the expected parent State transition and the complete authenticated Vault dependency set. These checks strengthen parent custody integrity but do not add a third authority domain.

## Architectural implication

Candidate B (independently recoverable child arrangements) is the strongest currently demonstrated mechanism. Candidate A (external authenticated rights inside the unchanged parent Factory) remains unimplemented. Adding a beneficiary key to the signed frame alone would be insufficient because the current state root, participant commitment, reduced authorization selection and Vault lock binding all assume the member roster is the governance boundary. A credible Candidate A requires a new rights domain and explicit enforcement in every custody-changing, reduced-rights, succession and closure transition.

This is a bounded negative result, not a claim that an extended-rights design is impossible. It establishes that the strict target is not a property of current Morph main and cannot be inferred from child recovery evidence or prior seeded exchange experiments.

## Reproduction

From this worktree:

```text
rust-toolchain.toml                         # Rust 1.95.0 declaration
contracts/morph-script-common/src/factory_multi_asset/reduced.rs
contracts/morph-script-common/src/factory_multi_asset_runtime.rs
contracts/morph-script-common/src/factory_multi_asset.rs
```

The focused package command was attempted:

```text
cargo test -p morph-factory-vault-lock --all-targets
```

It could not reach a test binary in this Windows environment because Cargo attempted to download uncached `base16ct v1.0.0`. No test result is presented as VM evidence. `make build-contracts` is unavailable because this host has no `make` executable.

## Ranked open questions

1. Can a third rights domain be added without allowing member-authorized custody changes to erase or strand it?
2. Can a two-Factory atomic exchange bind both state roots and both recovery authorities without requiring either Factory to trust the other's member roster?
3. Does succession preserve every outstanding right when the successor changes the member set or custody layout?
4. Can signer journals provide crash-safe, replay-safe coupling between a signed reduced transition and its required child delivery?
5. Which eventual-recovery claims remain valid when fee capacity or required Vault dependencies are unavailable?

## Next experiment

Implement an isolated `ExtendedRights` frame in the research branch only. Model one external claim over one asset, then attempt every current operation class (reduced rights, reduced release, reduced child, full custody, succession and closure). The acceptance criterion is a VM-negative matrix showing that unanimous member signatures cannot delete, redirect or make unrecoverable the external claim, while ordinary member withdrawals remain valid. Compare transaction size, cycles and recovery evidence against Candidate B before considering any integration.

## Executable synthetic model

`extended_rights_model.py` is a bounded host model comparing a separated claim registry with member governance. It enumerates five-step sequences involving succession, member withdrawals and beneficiary recovery.

Observed execution:

```json
{"states_checked":37,"terminal_states":15,"naive_member_update_breaks_claim_conservation":true,"synthetic_claim_frame_bytes":258,"claim_digest_bytes":32}
```

The hardened model preserved claim backing and recovery across all enumerated states. A naive member-authorized update that can delete the beneficiary record immediately breaks claim conservation. This supports a design rule: economic claims must be authenticated by a commitment carried through every Factory state transition and must not be mutable by governance signatures alone. The model is synthetic and does not establish CKB-VM enforcement.

The proposed ExtendedRights architecture therefore has two layers. A claim commitment is carried in Factory State and updated only by a transition that proves old-root to new-root continuity. Each claim has an independent owner authorization for recovery. Governance can change membership and ordinary unencumbered custody, but cannot reduce, redirect or delete a claim. Recovery consumes the claim and produces beneficiary custody. Succession carries the claim root and increments its epoch.

## Build and VM qualification

The Windows host lacked `make` and MSVC `cl.exe`. The installed Ubuntu WSL environment has Rust `1.95.0`, GCC and Make. Running the upstream-supported command there succeeded:

```text
wsl.exe -d Ubuntu -- bash -lc 'cd .../research-current-20261219 && make build-contracts'
```

This produced deterministic RISC-V ELFs under `target/riscv64imac-unknown-none-elf/release`. After contract compilation, the current CKB-VM suite completed with **117 passed, 0 failed**:

```text
cargo test -p morph-core --test contract_scripts -- --ignored --test-threads=1
```

The first attempt before building contracts failed because the expected ELFs were absent. That was an environment/setup failure, resolved by running `make build-contracts` in WSL.

## Isolated CKB-VM experiment

Added the research-only contract `contracts/morph-extended-rights-lock`. It binds a 32-byte claim root in script args and requires both the spending input and successor output data to equal that root. This enforces the first ownership-separation rule at the VM boundary: Factory governance cannot erase or replace an outstanding economic claim while retaining the claim cell.

Added two ignored CKB-VM fixtures in `crates/morph-core/tests/contract_scripts.rs`:

- `extended_rights_lock_preserves_claim_root` passed.
- `extended_rights_lock_rejects_governance_claim_erasure` passed.

The experiment is intentionally narrower than a production rights protocol. It proves root continuity and rejection of claim deletion in actual CKB-VM execution. It does not yet prove beneficiary signature recovery, partial claim consumption, capacity accounting or atomic coupling to Morph Factory transitions.

The ELF measured 12,944 bytes in the local RISC-V release build. The two fixtures completed in 0.03 seconds after compilation.

This is stronger than the synthetic model because the root-preservation rule is enforced by a real CKB-VM script. It is still not sufficient for Arthur-facing research because independent recovery and Factory coupling remain to be implemented.

## Complete bounded lifecycle

The research fixture now executes one complete opt-in lifecycle with synthetic funds:

- three member-controlled cells represent the Factory member custody set;
- an external claim cell carries a fully backed 500 CKB allocation and a 32-byte claim root;
- an ordinary continuation consumes and recreates the three member cells plus the claim cell with unchanged root;
- the beneficiary independently withdraws the 500 CKB claim by spending only the claim cell;
- a later transaction spends and recreates the three member cells without the beneficiary appearing or signing.

Fixture: `extended_rights_three_member_500_ckb_lifecycle`.

Observed CKB-VM result: **passed**. The claim-root continuity and governance-erasure negative fixtures also pass.

### Comparison with child materialisation

Child materialisation gives an external recipient independent custody by moving value into a new child State/Vault arrangement. The opt-in claim cell keeps the parent Factory member custody model separate from the beneficiary claim. It preserves the claim identity across ordinary parent continuation and lets the beneficiary recover without consuming the member cells. This is a stronger ownership/governance separation for the tested case, but it introduces an additional claim cell, a claim-root commitment and an independent recovery lock.

### Remaining assumptions

- The fixture authenticates the beneficiary through a lock-hash route. It does not yet verify a secp256k1 beneficiary signature inside the experimental lock.
- The fixture uses one claim and one asset lane. Partial withdrawals, multiple claims and token lanes remain unimplemented.
- The three member cells are synthetic custody representatives. The Factory Type and Vault partition verifier are not yet coupled to the claim root.
- Capacity conservation is tested by the 500 CKB output amount, but occupied-capacity and fee budgeting are not yet measured as a production transaction.
- Recovery assumes the beneficiary lock remains available and the transaction can pay its fee and occupied capacity.

This is the first complete lifecycle evidence for the new architecture, but it is not yet an integration proposal for Morph.

## Hardening and combined VM evidence

The initial fixture exposed two security gaps. A same-root continuation could change the claim lock, and the recovery branch did not authenticate a beneficiary at all. The research lock was tightened in the working tree:

- the claim script now has 65-byte args containing the 32-byte claim root and a compressed beneficiary key;
- a continuation requires the output claim lock to equal the input claim lock and preserves the root;
- a recovery with no same-lock output requires a 97-byte witness containing the beneficiary key and a secp256k1 prehash signature over the transaction hash;
- a wrong-lock continuation is rejected in CKB-VM.

The RISC-V ELF grew from 12,944 bytes to 86,296 bytes after linking `k256`. This is a material cost of putting beneficiary authentication in the experimental lock and should be compared with a standard CKB secp lock or a child arrangement in later work.

The combined fixture `factory_external_claim_coexists_and_settles_independently` runs a real three-member Morph Factory root, activation and one-child materialisation, then runs an independently locked 50,000,000,000-shannon claim continuation and beneficiary recovery in the same CKB-VM context. It reports these local measurements:

```text
Factory root 1497 bytes / 7,178,679 cycles
Factory activation 1107 bytes / 226,681 cycles
Factory materialisation 3514 bytes / 8,177,770 cycles
Claim continuation 335 bytes / 33,852 cycles
Beneficiary recovery 364 bytes / 2,366,147 cycles
Claim occupied capacity 50,000,000,000 shannons
```

The full ignored contract suite was re-run after hardening with 122 passing tests. The focused claim set includes root preservation, governance erasure rejection, lock-redirection rejection, real beneficiary signature recovery, and three-member member recovery.

This combined result demonstrates coexistence with an actual Morph Factory and independent settlement. It does not demonstrate an atomic Factory transaction that carries the claim through every Factory operation. The current `e292776` opt-in Vault gate also reuses the 32-byte `challenge_policy_commitment` field at State bytes 204..236 as its claim-root carrier. That is an experimental binding point, not a new dedicated claim-root field, and it must not be treated as a qualified architecture until reduced release, full custody, succession, closure and occupied-capacity paths all exercise it with negative VM cases.

The remaining architectural conclusion is therefore bounded. An independently locked, fully backed claim can survive a real Factory lifecycle beside shared custody and can settle without member participation. The strict guarantee against unanimous-member override inside the same Factory custody transaction still requires a dedicated claim registry commitment and enforcement at every Factory state transition. Child materialisation remains the lower-cost demonstrated alternative when moving the selected value into independent custody is acceptable.

## Shared-custody extension checkpoint

The next experiment removes the dispute-policy reuse. Baseline 306-byte Factory State remains unchanged. The opt-in shared-custody profile appends a 40-byte extension to produce a 346-byte State record:

```text
MORPHER! || economic_root[32]
```

`challenge_policy_commitment` remains reserved for the dispute policy. `state_root` remains the governance rights root. The economic root has its own parser accessor and is included in State identity comparisons. Voluntary succession also requires the old and new economic roots to match.

Factory Vault args may now be 96 bytes in the opt-in profile. The final 32 bytes carry the economic root, while the existing factory and type hashes remain in their original positions. The Vault lock parses both State input and State output and requires the dedicated economic root to match. Factory runtime checks accept the extended Vault shape without weakening the legacy 64-byte profile.

Fixture `factory_extended_economic_root_binds_shared_vault_materialisation` passed in actual CKB-VM for three members and one plain CKB Vault. It exercised:

1. extended Factory root creation;
2. extended State activation;
3. retained shared-Vault materialisation;
4. retained Factory reactivation from the materialised State and Vault dependency;
5. a negative reauthorised State-root mutation, rejected by VM.

Observed local measurements were 1,569 bytes and 7,177,795 cycles for root creation, 1,147 bytes and 228,037 cycles for activation, 4,306 bytes and 8,296,953 cycles for materialisation, and 976 bytes and 216,493 cycles for reactivation. The full ignored VM suite passed with 123 tests.

This checkpoint establishes dedicated economic-root separation through shared Vault materialisation and reactivation. At the time of this checkpoint, independent beneficiary recovery against the shared Vault remained open. The follow-on recovery checkpoint below qualifies that operation for one plain-CKB Vault.

## Beneficiary-only shared-Vault recovery checkpoint

The beneficiary-only operation is now implemented for the single plain-CKB profile as the research-only `MORPHCR!` witness. Its fixed 383-byte frame carries the beneficiary lock hash, compressed key, signature, economic root, amount, old one-Vault manifest, and new one-Vault manifest. Factory State verifies the signature and exact transaction shape. The Factory Vault lock verifies the same economic-root extension on both State cells.

The VM fixture reduces the shared Vault business allocation by 100 CKB, pays exactly 100 CKB to the beneficiary, and leaves the reserve unchanged. It rejects a one-byte signature mutation. The successor State is intentionally unbound for this transition, then a permissionless activation rebinds the reduced Vault outpoint and continues the Factory with the same economic root. No Factory-member signatures appear in the claim-recovery witness.

Observed local measurements from the passing run were 1,517 bytes and 2,614,944 cycles for beneficiary recovery, followed by 976 bytes and 221,642 cycles for resumed Factory activation. The complete ignored CKB-VM suite passed with 123 tests.

The enforced single-beneficiary conservation conditions are exact input/output cardinality, unchanged State carrier, one CKB Vault, old/new manifest commitments, reserve equality, business reduction equal to the payout, occupied-capacity checks, beneficiary lock equality, empty payout data, and cryptographic beneficiary authorization. Multiple assets, multiple beneficiaries, fees, closure after the resumed state, and long-lived claim registries remain outside this checkpoint.

## Consolidated lifecycle assessment from `2256f79`

The reproducible shared-custody VM path currently demonstrated is:

```text
Factory root
  -> State activation
  -> retained shared-Vault materialisation
  -> retained Factory reactivation
  -> beneficiary-only shared-Vault recovery
  -> permissionless activation of the reduced Vault
```

The measured single-beneficiary profile is:

| step | serialized transaction bytes | cycles |
| --- | ---: | ---: |
| extended root | 1,569 | 7,113,279 to 7,177,795 |
| activation | 1,147 | 228,037 to 233,331 |
| retained materialisation | 4,306 | 8,278,703 to 8,346,806 |
| retained reactivation | 976 | 221,642 |
| beneficiary recovery | 1,517 | 2,614,944 |
| resumed activation | 976 | 221,642 |
| ordinary governance update | 1,330 | 7,236,062 |

The range reflects repeated local runs under the same fixture and VM toolchain. The full ignored contract suite passed with 123 tests after the recovery implementation.

The existing child-channel VM path demonstrates parent materialisation, independent child activation, publication, and finalisation. The prior combined profile measured 3,514 bytes and approximately 8.18 million cycles for the parent materialisation. Child arrangements require a new bilateral child State/Vault custody set and both parties' private exit evidence before the child can activate and recover. The independent shared-Vault path adds a 346-byte parent State extension and a 383-byte recovery witness, but it releases only the beneficiary amount and leaves the remaining Factory Vault under shared custody.

Per-step child activation, publication, finalisation, and occupied-capacity logging was attempted in the existing helper. Rust 1.95.0 repeatedly hit an internal compiler error while borrow-checking that instrumented test function. This is an instrumentation blocker, not a failed VM assertion. The child path remains VM-qualified by its existing regression test, but its normalized per-step cycle table and exact occupied-capacity comparison remain pending.

The economic ownership guarantee is demonstrated through the supported shared-custody operations exercised here. Dispute policy remains separate, the ordinary governance update changes only the governance `state_root`, the economic root is preserved, the beneficiary signature is independently checked, and Vault capacity reduction equals the payout.

## Post-recovery terminal-materialisation experiment

The fresh continuation experiment was extended from the resumed State. It rebuilt a child State/Vault with canonical builders, reduced the child settlement to the remaining 40 CKB reserve split 20/20 between the two members, and constructed a terminal `MORPHFM!` frame over the resumed State and reduced Factory Vault. CKB-VM rejected the exact body with `Inputs[1].Lock` error code 14 (`StateCellMissing`). The Factory Vault has the 96-byte economic-root extension and therefore requires an authentic Factory State cell on both transaction sides. A terminal materialisation has no Factory State output, so the rejection preserves the custody guarantee instead of weakening the root binding.

The same experiment passes ordinary Factory governance continuation after beneficiary recovery. Existing bilateral fixtures pass independent child activation, publication, finalisation and cooperative close for ordinary custody. Those alternatives do not provide a terminal release of this economic-root-bound Factory reserve. The remaining-member reserve therefore remains under the shared Factory authority until a Factory-specific cooperative retirement or a materialisation profile that retains an authenticated Factory State is implemented.

Measured continuation evidence from the passing VM run is recorded in `post-recovery-materialisation.log`.

## Safe cooperative retirement qualification

The economic-rights profile now has an explicit terminal-retirement marker. The marker binds the economic root in the 96-byte Factory Vault arguments and is accepted only for a canonical Factory materialisation frame with the complete N-of-N Factory signature set. Independent beneficiary recovery remains the separate `MORPHCR!` path and never supplies retirement authority.

Two isolated synthetic sequences pass in CKB-VM.

- Beneficiary-first recovery reduces the shared business lane, reactivates the exact reduced Vault, and then retires the remaining 40 CKB reserve into a child with 20 CKB per member. Child activation, publication and finalisation recover the entire remainder. An altered recovery body is rejected after retirement, so the settled claim cannot be repriced or replayed.
- Member-first retirement consumes the original Factory State and Vault into the bilateral child. The child retains both members' independent private exits. An altered retirement body is rejected because the all-member signatures bind the exact transaction body.

Cooperative retirement requires the live bound Factory State, the complete current Vault set, an exact economic-root retirement marker, a canonical materialisation partition, complete child recovery signatures, and all Factory member signatures over the exact body. Independent recovery requires its beneficiary signature and exact current State/Vault transition, and cannot authorize retirement. Every sequence accounts for the Factory carrier, Vault reserve and business lanes, child carrier, payout values and external fee/change cells.

Detailed before-and-after accounting and the outstanding-claim limitation are in [RETIREMENT-ACCOUNTING.md](RETIREMENT-ACCOUNTING.md).

The separate claim-cell ownership model and beneficiary-first/member-first VM evidence are in [OWNERSHIP-MODEL.md](OWNERSHIP-MODEL.md).

The shared-Vault ownership-root extension and its recovery-before-retirement VM qualification are documented in [OWNERSHIP-MODEL.md](OWNERSHIP-MODEL.md).
