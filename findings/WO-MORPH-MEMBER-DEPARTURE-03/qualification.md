# WO-MORPH-MEMBER-DEPARTURE-03 — Atomic Factory succession in CKB-VM

## Result

The local TestTool fixture completed a voluntary three-to-two member succession with synthetic CKB and real script signature verification. It funded and activated the old Factory, opened an epoch, published a certificate, corrected it with a higher certificate, selected the matured allocation, and materialised an independent child before departure. The old Factory then consumed its exact bound State and Vault in one bridge transaction. Alice received **2,100 CKB** under her wallet lock, comprising her **2,000 CKB** selected claim and an agreed **100 CKB** reserve share. The successor received **8,500 CKB** in shared custody, including its **1,000 CKB** State carrier. The bridge consumed **10,600 CKB** of old shared custody and a separate **1,000 CKB** fee input. It returned **999.95 CKB** as fee change.

The bridge verified three old-roster signatures and two survivor signatures over the exact raw transaction hash and frame terms, using distinct retirement and successor-recovery domains. The survivor rights root preserves the two surviving ReserveClaim records. A separate local ledger checked live inputs, exact fees, occupied capacity, immutable code dependencies, and duplicate spends throughout the accepted sequence. The bridge verifier restricts the custody and payout to untyped CKB.

The first successor activation bound the exact bridge-produced Vault without member signatures. The fixture also verified an alternate activation from the same unbound State with a different external fee input. Bob and Charlie then jointly updated rights, Bob alone authorized a **300 CKB** reduced withdrawal, and a permissionless rebind restored the active Vault binding. The previously materialised Bob–Dana child independently activated, published and recovered using its existing bilateral context.

The VM rejected Alice's underpayment, an incorrect recovery signature domain, an unauthenticated rights snapshot, activation against the old Vault, and a successor update signed with the wrong roster. The local ledger rejected a second application of the already consumed bridge. A separate control reproduced the old lifecycle under the legacy pinned Type and Vault Lock, then verified that those inputs rejected the attempted bridge. The experimental Factory must be created with the distinct `morph-factory-succession` code pin from funding. The legacy Type and Vault Lock entrypoints and their validation implementations remain as in the baseline.

## Measurements

The table records the accepted lifecycle. Fees, gross inputs and occupied output capacities are in CKB. Occupied capacities are listed in transaction output order. Serialized bytes include witnesses. The cycle budget passed to TestTool for these transactions was 70 million cycles per transaction.

| Transaction | VM cycles | Bytes | Fee | Gross input | Occupied output capacities |
| --- | ---: | ---: | ---: | ---: | --- |
| `root` | 8,774,064 | 1,799 | 0.05 | 13000.0001 | 456, 105, 61, 61 |
| `activation` | 1,969,613 | 1,256 | 0.0001 | 2000.0001 | 456, 61 |
| `open` | 14,494,243 | 2,065 | 0.05 | 2000 | 529, 61 |
| `publish` | 20,089,702 | 2,065 | 0.05 | 2000 | 529, 61 |
| `correct` | 20,171,441 | 2,065 | 0.05 | 2000 | 529, 61 |
| `mature` | 7,513,801 | 1,674 | 0.05 | 2000 | 529, 61 |
| `existing_child` | 10,035,934 | 5,760 | 0.05 | 13100.05 | 529, 105, 496, 157, 61 |
| `old_rebind` | 1,961,016 | 1,329 | 0.05 | 2000 | 529, 61 |
| `succession` | 23,210,421 | 2,597 | 0.05 | 11600 | 456, 105, 61, 61 |
| `successor_activate` | 1,948,455 | 1,256 | 0.05 | 2000 | 456, 61 |
| `survivor_update` | 6,576,154 | 1,518 | 0.05 | 2000 | 456, 61 |
| `bob_withdrawal` | 9,001,528 | 3,013 | 0.05 | 9500 | 456, 105, 61, 61 |
| `successor_rebind` | 1,955,570 | 1,256 | 0.05 | 2000 | 456, 61 |
| `child_activation` | 1,984,807 | 2,008 | 0.05 | 2000 | 496, 61 |
| `child_publication` | 6,607,419 | 2,173 | 0.05 | 2000 | 496, 61 |
| `child_recovery` | 2,308,061 | 1,782 | 0.05 | 2500 | 42, 42, 42, 61 |
| **Total** | **138,602,229** | **33,616** | **0.7501** | **13,100.05 peak** | |

The alternate activation used **1,945,441 cycles**, outside the accepted-path totals. The two-transaction handoff (succession and successor activation) used **25,158,876 cycles**, **3,853 bytes**, and **0.1 CKB** in fees. Each handoff transaction spent a separate **1,000 CKB** gross fee cell in the fixture.

The accepted sequence consumed **17 external funding cells** totaling **29,000.0502 CKB** in gross seeded capacity. This measurement includes initial custody funding and excludes unused attack and alternate-activation inputs, reused lifecycle outputs, and code dependencies.

The rebuilt succession ELF was **280,544 bytes** with SHA-256 `a420e6487b5bbe705036636fce119d6bb76f5d9189eae50f6efaa48f104e0199`. The reused worktree `target/` occupied **697.4 MiB** after qualification. Windows volume use rose **149.2 MiB** between snapshots and **60.0 GiB** remained free. Volume-wide usage includes concurrent activity. The Ubuntu VHDX file length stayed at **36,048,994,304 bytes**.

## Scope and unresolved properties

- The executable profile is one native-CKB Vault, three ReserveClaims, three unanimous retiring members and two accepting survivors. The bridge enforces the agreed shared-lane distribution through signatures over the exact body. The fixture uses Alice's SighashAll wallet. The frame relies on old signers to review the payout lock and shared capital split. It has no independent mapping from a Factory key to an owner's selected wallet script.
- Alternate activation demonstrates recovery when a holder has the exact unbound State and Vault context, the activation evidence and a fee cell. Before bridge confirmation, coordination still needs the old roster and delivery of the signed transaction. Production packet delivery, fair exchange, durable signer reservations, safe replacement, and recovery from withheld or lost bytes remain open.
- The local ledger checks sequential consumption and the script executes the adjudication and recovery witness paths. Real block maturity, canonical-chain observers, orphaned bridge and activation handling, and competing old-State spends across reorgs remain unqualified in CKB-VM. The inherited host model covers abstract rollback and replay. Unavailable-member removal remains outside the voluntary mechanism.
- Production work still includes consensus and security review of the experimental dispatcher and script bindings, an adversarial matrix across witness and transaction shapes, deployment identity and signer integration, and actual-node acceptance. Fixture fees and occupied capacities are measurements of local transactions. Code-cell deployment funding and real fee-market conditions are outside the lifecycle figures.

## Reproduction

Run from the repository root in Ubuntu WSL with the existing offline Cargo cache and the repository's pinned Rust 1.95.0 toolchain and RISC-V target. Use the default workspace `target/` directory, which the test harness reads directly.

```bash
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
cargo build --locked --offline --release --target riscv64imac-unknown-none-elf \
  -p morph-factory-succession -p morph-batch-lock -p morph-devnet-xudt -p morph-sponsor-lock \
  -p morph-factory-type -p morph-factory-vault-lock -p morph-state-type -p morph-state-lock -p morph-vault-lock
cargo test --locked --offline -p morph-core --test contract_scripts factory_succession_vm \
  -- --ignored --nocapture --test-threads=1
cargo test --locked --offline -p morph-core --test contract_scripts -- --ignored --test-threads=1
cargo test --locked --offline -p morph-core --test wo_morph_06_model
cargo test --locked --offline -p morph-script-common --lib
```

The focused suite passed **2/2**, the ignored contract suite passed **118/118** including the focused tests, the WO-06 host model passed **9/9**, and the shared script library passed **13/13**. The integrated Rust test target emitted four inherited dead-code warnings for `produce_wo_morph_08c`.

[VM fixture](../../crates/morph-core/tests/contract_scripts/factory_succession.rs), [research verifier](../../contracts/morph-script-common/src/factory_multi_asset_runtime/succession.rs), [atomic host model](../WO-MORPH-MEMBER-DEPARTURE-02/decision.md), [wallet fallback](../WO-MORPH-MEMBER-DEPARTURE/decision.md).
