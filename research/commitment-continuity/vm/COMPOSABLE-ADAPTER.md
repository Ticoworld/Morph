# Experimental Morph-primitive custody adapter

This local CKB-VM experiment extends checkpoint `7b45777`. It is an opt-in experimental lock, not the existing Morph Factory Type or Vault Lock, and does not alter them. The new adapter links the actual `morph-script-common` library and executes its `FactoryMultiAssetStateHeader`, `FactoryRight` and `FactorySignatureWitness` parsers and its unanimous Factory update-signature verifier in CKB-VM. The experimental witness feeds that verifier a domain-separated hash of the exact transaction hash; this is not an existing Morph signing or wire protocol.

## What was executed

Two separately funded synthetic pool cells each carry a 306-byte Morph header, a two-member roster commitment, and a bounded list of up to four commitment records. Each record contains a parsable native-CKB `FactoryRight` in the ReserveClaim encoding, a payout lock hash and a beneficiary key. The adapter verifies each beneficiary key against the record's participant field, checks the exact list and its full reserved sum, and retains enough capacity for the successor cell. Each beneficiary and both A members sign creation; both members of A and both members of B sign an atomic transfer. The source and destination use the actual Factory signature-witness format and the actual unanimous verification code, with distinct roster commitments. Unlike the earlier single-owner pool, each roster has two independent keys.

The fixture creates two distinct 150 CKB commitments in A, then transfers one to B, changing the arrangement from two claims in one pool to one in each. Both records' identity and terms survive; neither beneficiary signs the pre-agreed portable transfer. It verifies an alternate transaction that would recombine the two into A; that alternate is **not applied** to the fixture ledger and competes with the settlement path. The fixture instead settles the unmoved claim from A and the moved claim from B without roster signatures, paying their exact beneficiary locks. After both claims are gone, each pool's complete roster signs closure of the empty pool to an owner-controlled lock. The VM rejects closure with a live claim and a wrong closure roster.

Additional VM negatives reject wrong creation or destination roster signatures, a fully re-signed transfer changing the unrelated right, insufficient destination backing and a redirected beneficiary payout. A separate host-side live-cell ledger checks exact live input use, output occupied capacity and CKB conservation after each accepted transaction. Its initial 4,000 CKB custody ends as two 150 CKB beneficiary payouts and two 1,850 CKB roster-authorized closure outputs. The custody capital includes the beneficiary backing; it must not be counted a second time. Script execution does not itself establish node acceptance or ledger finality.

## Measurements

The following deterministic fixture uses synthetic native CKB, Rust 1.95.0 and zero-fee transactions. Output occupied capacities are in CKB; bytes include witnesses.

| Operation | Cycles | Bytes | Output occupied capacity |
| --- | ---: | ---: | --- |
| Create first commitment | 7,506,229 | 1,093 | 559 |
| Create second commitment | 7,906,912 | 1,272 | 738 |
| Partition one claim A to B | 21,143,085 | 1,942 | 559, 559 |
| Recombine alternative, verified only | 21,013,735 | 1,942 | 380, 738 |
| Settle one single-claim pool | 356,893 | 710 | 380, 74 |
| Close empty A / B | 4,853,170 / 4,794,295 | 544 each | 74 each |

The applied path of two creations, partition, two settlements and two closures totals **46,917,477 cycles and 6,815 bytes**, excluding the competing recombination. All fees are zero; the fixed transaction shapes cannot add fee inputs. No real fee-market or node-liveness claim follows.

For two 150 CKB obligations, a separately seeded adapter benchmark finds a single two-claim cell occupies **738 CKB** and needs at least **1,038 CKB** including the 300 CKB backing. A one-claim cell occupies **559 CKB** and needs **709 CKB** including its 150 CKB claim. Two such independent cells therefore require **1,118 CKB occupied and 1,418 CKB funded**, calculated by doubling the measured one-cell result; the benchmark does not execute a two-cell funding ceremony. A pre-existing empty second pool occupies 380 CKB, so the two-pool partition scenario's minimum initial occupied capacity is also 1,118 CKB and its minimum funded capacity is 1,418 CKB. The actual lifecycle deliberately seeds **2,000 CKB per pool**, or 4,000 CKB total, not these minima. With an existing second pool, partitioning shifts 179 CKB of record data between cells without removing a header or reducing the total occupied capacity.

The matched earlier **single-owner** two-to-empty-pool VM handoff measured **11,234,030 cycles and 790 bytes**, with 181 CKB occupied in each resulting pool; the adapter's two-member-per-pool handoff measured 21,143,085 cycles, 1,942 bytes and 559 CKB in each. The difference includes two extra signatures, the 306-byte headers and larger records, plus verifier and layout differences. It is not a clean isolated estimate of signature cost. At two claims the old single-owner pool's minimum funding was 586 CKB; an additional empty pool requires another 76 CKB of occupied capacity, yielding 662 CKB for two existing pools. These synthetic locks have materially different authority and data layouts.

The TestTool-created code-dependency cells for this run occupied **347,466 CKB** for the 347,360-byte adapter ELF and **308,946 CKB** for the 308,840-byte beneficiary-wallet ELF, or **656,412 CKB** shared code-cell capacity. Together with the 4,000 CKB custody cells, these synthetic seeded cells account for **660,412 CKB**, excluding unmodeled funding inputs, transaction fees and deployment transactions. These are TestTool's synthetic Type-ID code cells, not evidence that those cells were deployed or that their default output locks form a practical deployment. Code capacity is shared across obligations and may differ for a real deployment; neither source-code length nor VM cycles determines a network fee. The adapter ELF SHA-256 is `e34149299fe619d61d2fb8e1cfbd2f90ec98ac226d9f9a52978f269defe91d90`.

The earlier succession research at `d7a44b7` measured a different independent Morph child: materialisation used 10,035,934 cycles / 5,760 bytes, and activation, publication and recovery used 1,984,807 / 6,607,419 / 2,308,061 cycles and 2,008 / 2,173 / 1,782 bytes. Its child held 1,500 CKB including its State carrier, and those four fixture transactions each charged 0.05 CKB. These historical figures include a parent operation and use different scripts, parties, funding geometry and lifecycle; they are context, **not** a matched cost comparison or fresh child-VM execution for this adapter.

## The integration boundary

The reusable code is real; the state represented around it is not an authenticated existing Factory. The adapter deliberately puts a custom `RESEARCH_COMMITMENT_LIST_V1` hash in the header's `state_root`, not Morph's sparse rights root. Its `content_root` and `outpoint_root` are synthetic constants rather than a verified manifest and live Vault set; State and custody are combined in one experimental cell. The record's beneficiary-derived participant value is accepted by the `FactoryRight` parser but is not proved to be a member's valid Morph ReserveClaim. A real Factory must enforce participant ownership, authenticated rights proofs and all existing custody partitions and signature domains. The fixture seeds the initial cells, roots, identities and roster commitments directly; it does not execute Morph root funding or activation.

Neither the adapter nor this result authorizes spending a current Morph Factory input. Integration needs a new opt-in authority or an existing authorized exit, exact real State and Vault authentication, sparse before/after proofs, preservation of all unrelated Factory and member rights, externally funded fees, and enforcement across every update, custody, materialisation, adjudication and terminal route. Real Factory authorization may contain 2–16 members, whereas this adapter is fixed at two. Multi-asset lanes, signer journals, canonical origin, data delivery, reorgs, challenge periods, actual-node maturity, concurrent conflict/retry, and legacy deployment compatibility remain untested. Settlement uses current publicly available cell data and can be submitted by anyone to the fixed payout, but other settlements contend for the same pool outpoint. Empty closure requires both owners; if they disappear, the remaining uncommitted capital has no demonstrated unilateral recovery. Beneficiary recovery requires a live observed outpoint, a constructible payout and fees that this fixture cannot provide.

No production readiness is implied. The source-level observation in `../VM-BOUNDARY.md` still applies: two unmodified Factory States each require global input zero, so this adapter is not an implementation of a direct legacy-to-legacy transaction.

## Reproduce

From this directory in WSL/Linux with Rust 1.95.0 and `riscv64imac-unknown-none-elf`, reuse an existing Cargo target directory:

```sh
export CARGO_TARGET_DIR=/path/to/existing/cargo-target
cargo +1.95.0 build --locked --offline --release --target riscv64imac-unknown-none-elf -p research-pool-lock -p research-multi-pool-lock -p research-morph-adapter
export POOL_LOCK_BIN="$CARGO_TARGET_DIR/riscv64imac-unknown-none-elf/release/research-pool-lock"
export MULTI_POOL_LOCK_BIN="$CARGO_TARGET_DIR/riscv64imac-unknown-none-elf/release/research-multi-pool-lock"
export MORPH_ADAPTER_BIN="$CARGO_TARGET_DIR/riscv64imac-unknown-none-elf/release/research-morph-adapter"
cargo +1.95.0 test --locked --offline --release -p research-pool-fixture -- --nocapture --test-threads=1
```

All six VM fixture tests passed, including the preserved earlier experiments, and all 14 prior Python host tests passed separately. No native CKB node or production deployment was used.
