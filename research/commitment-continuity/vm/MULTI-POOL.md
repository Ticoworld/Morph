# Bounded multi-beneficiary pooled custody: CKB-VM evidence

This extends checkpoint `3191699` with a separate `research-multi-pool-lock` experiment. The previous single-slot lock and its VM test remain available. No production Morph script or admission policy changes. The new lock keeps zero to four sorted, unique records in one native-CKB custody cell; each record contains an identity, payout lock hash, amount and beneficiary public key. The pool is valid only when its capacity covers the sum of all claims plus its occupied capacity. Records are public, immediately payable and portable to any compatible pool; there are no expiries or counterparty restrictions.

## Executed lifecycle

Two independent synthetic pools A and B start at 2,000 CKB each, with different owner keys. A's owner and four distinct beneficiaries separately sign four creation transactions; B's owner and a fifth beneficiary sign a fifth. A and B sign one exact transaction transferring A's second commitment to B. The lock verifies both full before/after lists and both signatures, preserving the transferred record byte-for-byte and every unrelated record. The VM rejects a wrong owner signature, a re-signed handoff that alters an unrelated record, a destination whose capacity cannot cover both claims, an attempted fifth record, and settlement that would erase another beneficiary's claim.

Without either pool owner's signature, the fixture settles B's original claim, the transferred claim, and all three remaining A claims. The transferred beneficiary then spends their payout using their own signature; a different beneficiary's signature fails. The separate fixture ledger checks that each consumed input is live and unique, every accepted output meets its occupied capacity, and each transaction conserves CKB. After all five settlements the 4,000 CKB consists of A's 1,550, B's 1,700 and five 150 CKB payouts (one subsequently spent to the synthetic sink). These are sequential VM transactions with a host-side live-cell ledger, not native-node execution or a reorg test. All transactions in this fixture have **zero fees**.

The pooled lock verifies the full records and checked sum at every step. No dedicated collateral cell is created for a commitment: each right shares the pool's one custody cell with the other claims and uncommitted funds. The fixture's concrete beneficiaries have distinct keys and payout locks. Creation requires the pool owner and that beneficiary to sign; transfer requires both pool owners under the portability policy accepted at creation. Settlement is permissionless but pays only the committed lock.

## Measured scaling and comparison

The comparison seeds one to four equivalent 150 CKB commitments in either one pooled cell or one independently funded, single-claim cell per commitment, all using the same experimental lock. The independent cells are separate funding containers, not existing Morph bilateral children; the figures do not include a child's State, private exits, activation, setup, or deployment. Each comparison cell is funded at its exact initial occupied capacity plus its claims, with no fees or external subsidy. The scaling fixture executes settlement from the pool at each size and then executes every remaining settlement in order; it separately executes every single-claim-cell settlement. It seeds the benchmark states for measurement rather than executing their creation ceremonies. Occupied amounts refer to the **initial custody cells**, not payout outputs. Transaction bytes include witnesses.

| Claims | Pooled occupied | Independent occupied | Pooled minimum initial funding | Independent minimum initial funding | One pooled settlement cycles / bytes | One independent settlement cycles / bytes |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 181 CKB | 181 CKB | 331 CKB | 331 CKB | 307,377 / 406 | 307,377 / 406 |
| 2 | 286 CKB | 362 CKB | 586 CKB | 662 CKB | 676,284 / 511 | 307,377 / 406 |
| 3 | 391 CKB | 543 CKB | 841 CKB | 993 CKB | 1,046,134 / 616 | 307,377 / 406 |
| 4 | 496 CKB | 724 CKB | 1,096 CKB | 1,324 CKB | 1,415,334 / 721 | 307,377 / 406 |

For four claims, pooling saves 228 CKB of initial occupied capacity in this particular layout; both approaches reserve the same 600 CKB for liabilities. Each added record increases pooled occupied capacity and the measured first-settlement transaction by 105 CKB and 105 bytes respectively. Pool settlement validates every record, so its cost increases with pool size; separately funded cells retain constant per-cell settlement cost but require more cells and distinct transactions. After settlement, released storage capacity remains in the successor pool in this fixture and is not automatically paid out. These are script-specific local measurements, not general Morph or network fee estimates.

In the five-beneficiary lifecycle, creation of A's first through fourth records measured 5,053,124 / 5,415,162 / 5,835,750 / 6,162,087 cycles and 517 / 622 / 727 / 832 bytes. The four-to-one handoff measured **13,380,774 cycles, 1,105 bytes**, with successor occupied capacities of **391 and 286 CKB**. Settlements in the actual lifecycle measured 307,377 to 1,046,134 cycles depending on list size and selected position. The transferred beneficiary's subsequent signed spend measured 2,418,822 cycles and 311 bytes. ELF SHA-256: `0ee9f4920c80f819a9a5aa57592fd1a622fadaccbc391e3c58b725397d50caf3`.

## Recovery and integration boundary

Anyone with the current pool outpoint, its public full records, a suitable payout output and a valid transaction can trigger payment of any live claim. The fixture confirms all claims can be paid sequentially, including from exactly funded benchmark pools. Competing settlements spend the same pool cell, so only one can win; others must discover the new outpoint and rebuild. Durable tracking, reorgs, denial of service, real chain maturity and fee funding remain untested. The strict experimental transaction shape admits no extra fee input, so zero-fee VM validity is not evidence of relay or recovery liveness on a real network. The creation path does not prove that an arbitrary agreed payout lock will fit in the claim amount; this fixture's 74 CKB wallet output is valid.

Only one synthetic owner signs for each pool. There is no Morph Factory State, participant roster, rights root/proof, existing custody verifier, child materialisation, token Type, chain identity, canonical unique origin, global duplicate prevention, or proof of compatibility with ordinary Factory operations. Initial pools and their outpoints are trusted and authenticated by the fixture. The complete sorted liability list is available in cell data, but no privacy, scalable authenticated data structure, cross-chain replay defense or production-grade recovery service is provided. A real integration must enforce encumbrances across **every** Factory custody and metadata transition and preserve other members' rights; the current experiment cannot establish that. Refer to `../VM-BOUNDARY.md` for the existing-script limitation. No production readiness or security review is implied.

## Reproduce

From this directory in WSL/Linux with Rust 1.95.0 and the RISC-V target, choose an existing Cargo target cache:

```sh
export CARGO_TARGET_DIR=/path/to/existing/cargo-target
cargo +1.95.0 build --locked --offline --release --target riscv64imac-unknown-none-elf -p research-pool-lock -p research-multi-pool-lock
export POOL_LOCK_BIN="$CARGO_TARGET_DIR/riscv64imac-unknown-none-elf/release/research-pool-lock"
export MULTI_POOL_LOCK_BIN="$CARGO_TARGET_DIR/riscv64imac-unknown-none-elf/release/research-multi-pool-lock"
cargo +1.95.0 test --locked --offline --release -p research-pool-fixture pooled_commitment_lifecycle_vm -- --nocapture
cargo +1.95.0 test --locked --offline --release -p research-pool-fixture pooled_and_independent_scaling_vm -- --nocapture
cargo +1.95.0 test --locked --offline --release -p research-pool-fixture shared_pool_create_handoff_and_independent_recovery -- --nocapture
```

The focused suite passed 3/3, including the preserved single-slot lifecycle; all 14 prior Python host tests passed separately. Measurements come from this checked fixture, not native-node or deployed-chain evidence.
