# Atomic partial exchange of CKB rights

Local CKB-VM experiment on `research/partial-cross-factory-exchange-vm`, based on `b80663b`. The frozen whole-claim baseline is `f856173`; the abstract composable model is `49292ae`; the integration roadmap is `393086d`.

## Lifecycle and guarantees

The fixture funds and activates two opted-in Open Factories with distinct two-member rosters. The owners are external to the rosters. Alice initially holds 300 CKB in A and Carol holds 400 CKB in B. Both sign one paired agreement. A transfers 75 CKB from Alice to Carol and B transfers 125 CKB from Carol to Alice. The transaction consumes the two States and a fee input and produces the two successor States and fee change.

| Factory | Rights before | Rights after | Vault capacity throughout the exchange |
| --- | --- | --- | ---: |
| A | Alice 300, Bob 200 | Alice 225, Bob 200, Carol 75 | 900 CKB |
| B | Carol 400, David 200 | Carol 275, David 200, Alice 125 | 1,000 CKB |

The `MORPHPX1` verifier checks both legs for each Factory Type execution. The signed digest covers both ordered Type identities, both complete source headers and the terms. Those terms include the two sender and insertion indices, both before/after registry pairs and each bound Vault manifest. Each signer accepts the counterparty's full key and payout-lock assignment on both legs. The script checks the exact successor headers, each per-Factory liability total, the positive residual and the new claim, byte-for-byte preservation of unrelated records, and the current Open profile and its backing. The operation has no trading logic or price constraint. [Verifier](../../contracts/morph-script-common/src/factory_multi_asset_runtime/portable_payout.rs) · [Digest and frame](../../contracts/morph-script-common/src/factory_multi_asset/state.rs)

Both original Vault OutPoints are direct cell dependencies. The fixture checks that neither is an input and reads the live cells back by their original OutPoints after exchange, comparing their outputs and data. Header checks preserve custody commitments, State capacity and lock, and roster commitment. There is no beneficiary payout. The negative fixture uses live inputs and dependencies to reject a missing Carol approval, an omitted Factory B State input, a redirected payout lock even with both signatures, and a change to David's claim even with conserved total liability and both signatures. [Lifecycle and negative fixtures](../../crates/morph-core/tests/contract_scripts/factory_partial_exchange.rs)

On one continuation, the acquired claims are exchanged back as whole records with fresh approvals from their new owners. This continuation also preserves the original Vault OutPoints. On the main continuation, each roster signs an ordinary governance update that preserves all three claims, then each beneficiary signs their own exact withdrawal. The harness rebinds each residual Vault after withdrawal. Each full roster signs its exact retirement only after its Factory has zero liability and zero business backing. Reserve and State carrier have separate terminal outputs.

## Accounting and resources

| Component | Factory A | Factory B |
| --- | ---: | ---: |
| Business backing at activation, exchange and governance | 500 CKB | 600 CKB |
| Member reserve | 400 CKB | 400 CKB |
| State carrier | 1,000 CKB | 1,000 CKB |
| Business backing after each withdrawal, in fixture order | 425, 200, 0 CKB | 475, 200, 0 CKB |
| Terminal return | Two 200 CKB reserve outputs and 1,000 CKB carrier | Two 200 CKB reserve outputs and 1,000 CKB carrier |

The State occupies 545 CKB and the Vault occupies 138 CKB. The synthetic single-argument payout locks occupy 42 CKB per output, so the 75 CKB payout fits. Exchange and retirement each use an external 1,000.0001 CKB fee input and return 1,000 CKB as change. Main-path fees are 40,000 shannons for funding and activation, 10,000 for exchange, and 20,000 for two retirements. Governance, withdrawal and rebind transactions have zero fixture fee delta. The deliberately competing fee spend adds 10,000 shannons. The alternate reuse branch has a separate 10,000-shannon fee. Every accepted new fixture transaction checks occupied capacity and actual input minus output capacity. These are synthetic amounts and zero-fee transactions have no implied network inclusion.

| Operation or reference | Transactions | Serialized bytes | VM cycles | Fee shannons | Signed protocol frame |
| --- | ---: | ---: | ---: | ---: | ---: |
| Partial exchange, 75 for 125 CKB | 1 | 3,439 | 10,893,383 | 10,000 | 1,710 bytes |
| Frozen whole-claim exchange, 100 for 125 CKB | 1 | 3,637 | 10,386,157 | 10,000 | 1,908 bytes |
| Frozen single-Factory partial transfer, 75 CKB | 1 | 1,894 | 2,740,012 | 10,000 | 859 bytes |
| Upstream Open withdrawal/redeposit reference | 12 | 21,510 | 52,962,152 | 120,000 | Different signed operations |

All three experimental State-only operations preserve their State carriers and Vault reserves and create no payout cells. The partial exchange frame comprises 1,582 bytes of terms, including the operation marker, and 128 bytes of signatures. The smaller frame uses one manifest per leg. Its size excludes source headers and the live-cell, transaction and code-resolution data the submitter needs. The upstream withdrawal/redeposit row is a different workload with 500 CKB per Factory, a roster-driven lifecycle, and a different fee path. It spends and recreates custody, needs intermediate custody and fee cells, and provides no equivalent retained two-owner frame. The experimental profile has no matched public redeposit fixture, so there is no like-for-like capacity or cost ratio. [Whole-claim results](QUALIFICATION.md) · [Single-Factory partial results](PARTIAL-TRANSFER-VM.md) · [Upstream benchmark](https://github.com/Morph-Channel-Network/Morph/blob/5c13876a1620724b1c56d6a2d6eeb8acdb13057e/docs/factory-exchange.md)

Later withdrawals measure 2,253 bytes each and 2,794,223–2,860,603 cycles. Rebinds measure 1,025 bytes and 271,395 cycles each. Governance updates measure 1,287 bytes and 4,866,158 / 4,904,512 cycles. Retirement measures 1,449 bytes per Factory and 4,879,724 / 4,978,143 cycles.

## Agreement retention and recovery

The fixture creates both owner signatures before replacing a spent fee input. It submits byte-identical witnesses with the replacement and a different transaction hash. No roster signature is needed for exchange. A submitter needs the approved frame, chain and Type locators, both source headers, live State and bound Vault OutPoints, the necessary script dependencies and authorized fee funding. The fixture simulates this in a live-cell harness with a synthetic fee lock. It does not test delivery, separate-process restoration, real fee signatures, relay, mempool policy, reorg handling or network inclusion.

The source headers include the physical Vault bindings. An agreement becomes stale if either source header or Vault binding changes. Fee replacement is the portability demonstrated here. If one input is unavailable, the exchange cannot partially execute. Each party can still exercise its existing backed claim from a compatible live State and Vault with the registry, manifest and its own withdrawal authorization. The paired approval grants no authority to create a replacement Vault, withdraw for another owner, or exit a member reserve. This VM lifecycle uses one plain-CKB Vault per Factory and a bounded three-slot registry. Additional slot growth, merging, Selected/dispute integration and xUDT are outside this run.

## Provisional integration proposal

The core should expose the canonical Factory identity and phase, roster and lifecycle commitments, authenticated custody and business backing, the current economic root, and the transition context used for replay protection. The extension verifies owner intent and defines the permitted root transition. The core authenticates custody, membership, and every lifecycle path that can affect backing. Applications arrange negotiation, exchange material, fees, submission and monitoring.

| Design | Ordinary governance and owner updates | Recovery and compatibility | Cost of integration |
| --- | --- | --- | --- |
| Shared transition round | Each canonical update advances one signed epoch. A pre-update roster certificate or owner frame scoped to that epoch can become stale when the other operation wins. Each operation still has its own authority. | One epoch to retain and reconcile. Pending approvals may need renewal after unrelated transitions. | Smaller coordination surface. Every relevant core route must consume the epoch and preserve the live economic root as required. |
| Separate economic round | Disjoint updates could retain unrelated pending approvals if governance cannot restore an old root and the economic update preserves all required core context. Custody and lifecycle changes need explicit cross-round invalidation or coordinated updates. | Both rounds and their compatibility rules are needed for journal restoration and reorgs. Two independent counters alone do not prevent stale writes. | More transition cases and a larger review surface across governance, dispute, custody and recovery. |

Use a shared round for the first adapter so both journals have one canonical invalidation boundary. Reconsider a separate economic round after specifying safe interleavings and measuring unnecessary invalidation. Arthur's upstream FX advances its non-interference round for an exact roster-authorized member exchange. This experimental verifier instead binds complete headers and checks state sequence and live registry roots. The inherited partial-transfer fixtures reject stale roster writes under the experimental rules, and this milestone exercises compatible governance after the paired update. Neither is an integration test of upstream journals. [Integration roadmap](INTEGRATION-ROADMAP.md) · [Upstream FX design](https://github.com/Morph-Channel-Network/Morph/blob/5c13876a1620724b1c56d6a2d6eeb8acdb13057e/docs/factory-exchange.md)

Agree with Arthur where the economic root is committed, which core certificates bind it and which epoch invalidates pending approvals, and how signer journals reconcile confirmation and rollback. Specify which custody successors and lifecycle phases keep owner approvals valid before broadening the signed context. The next adapter fixture should test both orderings of a pending core certificate and a paired owner exchange against that agreed boundary.

## Reproduce

```bash
export RUSTUP_TOOLCHAIN=1.95.0
CARGO_NET_OFFLINE=true bash scripts/build-contracts.sh
cargo test --locked --offline -p morph-core --test contract_scripts \
  factory_partial_exchange -- --ignored --test-threads=1 --nocapture
cargo test --locked --offline -p morph-core --test contract_scripts \
  -- --ignored --test-threads=1
```

The fresh RISC-V build passed, along with both focused cases and all 153 contract-script regressions. Focused tests are `factory_partial_exchange_rejects_incomplete_or_incompatible_legs` and `factory_partial_exchange_reuses_rights_and_retires_without_spending_vaults_at_exchange`. The results are local, synthetic CKB-VM evidence.
