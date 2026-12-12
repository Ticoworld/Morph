# Experimental pooled commitment in CKB-VM

This is an isolated proof of feasibility, not a Morph Factory implementation or deployment candidate. It does not modify or wrap Morph's existing authority scripts. The experiment uses one native-CKB custody cell per synthetic pool, one owner key per pool, and at most one obligation slot per pool. Both pools use the experimental lock but have distinct lock arguments and owners. The commitment consists of an identity, payout lock hash, amount and beneficiary public key; it is immediately payable and the agreed portability policy permits any compatible destination pool. The beneficiary signs creation and does not sign a subsequent handoff. There is no maturity or counterparty allowlist.

## Executed lifecycle

The fixture seeds independently controlled A and B with 1,000 CKB each. A's owner and the beneficiary sign creation of an immediately payable 150 CKB commitment in A's pool. Both pool owners sign the same exact handoff transaction. Its outputs retain 1,000 CKB in each pool, remove the complete commitment from A and reproduce the identical bytes in B. A's 150 CKB reserve is thereby released and B's is reserved. The lock enforces that B retains the commitment amount plus its occupied capacity. Anyone can then settle from B without either owner signing; the payout must be exactly 150 CKB to the beneficiary's agreed lock. The fixture spends that payout with the beneficiary's signature and rejects a wrong key.

Both pool lock groups execute the handoff verifier. It checks fixed transaction shape, the exact successor locks and full commitment bytes, equal input/output capacity for each pool and both ECDSA signatures over the domain-separated raw transaction hash. Creation requires the pool owner's and beneficiary's signatures; settlement enforces the fixed payout and decreases B by exactly the payout. The test's separate in-memory live-output ledger checks each accepted input is live and used once, verifies equal total input/output capacity, and checks every output's occupied-capacity floor. The fixture also checks rejection of a wrong creation signer, wrong handoff signer, re-signed altered identity, underfunded destination, redirected payout and wrong beneficiary wallet signer. These negative cases are VM script checks; the live-output ledger is host-side and is not a substitute for node consensus.

## Measurements

Two consecutive deterministic runs produced the following identical results, using Rust 1.95.0, the CKB RISC-V target and the checked lockfile. Bytes include witnesses. Occupied capacity lists outputs in order; 1 CKB = 100,000,000 shannons.

| Transaction | VM cycles | Bytes | Output occupied capacity |
| --- | ---: | ---: | --- |
| Create commitment | 4,848,520 | 515 | 181 CKB |
| Handoff A to B | 10,038,382 | 788 | 181, 181 CKB |
| Settle to beneficiary | 195,348 | 509 | 181, 74 CKB |
| Beneficiary spends payout | 2,435,180 | 311 | 41 CKB |

Creation, handoff and settlement total 15,082,250 cycles and 1,812 bytes. Including the beneficiary's subsequent spend totals 17,517,430 cycles and 2,123 bytes. The two initial custody cells contain 2,000 CKB; after settlement A retains 1,000, B retains 850 and the beneficiary output contains 150. Every accepted fixture transaction has a **zero fee**, so settlement costs here are execution cycles and output capacity only. A deployable transaction would need fee inputs and an explicitly verified way to pay fees; this restricted lock currently rejects extra inputs and outputs. Code deployment capacity, node relay, fees and funding transactions are not measured. ELF SHA-256: `a7bca7c8cb3ffd0fe7fa59649b43211caf22c575f7d85428b21decd97ecbb365`.

## Limits

The synthetic pools have a single liability each, so this demonstrates a right sharing custody with a pool's free CKB, not a scalable multi-obligation rights tree. There is no general Factory roster, sparse proof, adjudication, independent child integration, token Type, network identity, replay across chains, authenticated unique pool/commitment origin, production witness encoding, or persisted recovery packet. Seeded cells and their canonical outpoints are trusted by the fixture; anyone can create a lookalike cell, so consumers must authenticate lineage in a real design. The test follows fixed outpoints and assumes chain finality. Script-level verification does not establish node acceptance, reorg handling, data availability or fee liveness. Creation validates the pool's occupied floor but cannot guarantee that every arbitrary agreed payout lock can be funded at settlement; the fixture's payout is explicitly measured and valid. The final beneficiary-spend output uses an always-success lock only as a synthetic sink after the beneficiary signature has been checked.

The separately funded obligation is a native-CKB claim; no token conservation or real assets are tested. Immediate payout and unrestricted portability are the entire policy tested. This capability has not been security reviewed, and the strict fixed transaction shapes intentionally exclude ordinary Factory operations. The earlier `4cc56e2` and `f054c69` host models remain comparative references, not VM evidence for this experimental lock.

## Reproduce

From this directory in Linux/WSL with Rust 1.95.0 and `riscv64imac-unknown-none-elf` installed, choose an existing Cargo target cache and run:

```sh
export CARGO_TARGET_DIR=/path/to/existing/cargo-target
cargo +1.95.0 build --locked --offline --release --target riscv64imac-unknown-none-elf -p research-pool-lock
export POOL_LOCK_BIN="$CARGO_TARGET_DIR/riscv64imac-unknown-none-elf/release/research-pool-lock"
cargo +1.95.0 test --locked --offline --release -p research-pool-fixture pooled_commitment_lifecycle_vm -- --nocapture
```

The original 14 Python host tests also passed using `python -B -m unittest discover -s research/commitment-continuity -v` from the repository root. Neither this experiment nor those tests require a native CKB node.
