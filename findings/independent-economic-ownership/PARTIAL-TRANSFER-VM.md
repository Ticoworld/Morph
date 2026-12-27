# Partial transfer of externally owned CKB in CKB-VM

Baseline `49292ae` on the composable reference branch, with the published whole-claim VM checkpoint `f856173` and roadmap `393086d` preserved. This branch adds `MORPHPT1` to the existing opt-in portable Factory profile. It admits one CKB debit and one fresh claim in one bound Open Factory. The legacy Factory profiles retain their previous dispatch rules.

[Script verifier](../../contracts/morph-script-common/src/factory_multi_asset_runtime/portable_payout.rs) · [VM lifecycle and rejection fixtures](../../crates/morph-core/tests/contract_scripts/factory_partial_transfer.rs) · [Rust model](../../crates/morph-core/examples/composable_rights/model.rs)

## Verified lifecycle and invariants

The root binds 500 CKB business backing to external claims of 300 CKB for Alice and 200 CKB for Bob. Alice signs the Factory Type identity, the complete source State header including its physical Vault commitment, and the witness terms. Those terms include both registry images, the sender and new-recipient indices and the manifest. There is a dedicated operation marker and signing domain. The signature does not cover the fee wrapper. The fixture uses a separate synthetic fee lock.

The Type script recomputes the old and new registry commitments and checks total outstanding liability. The sender's original key, lock, ID and prior settled counter are preserved. The retained face amount plus the new claim equals the old face amount, and the sender retains a positive outstanding amount. Exactly one fresh claim ID is inserted, with a valid new beneficiary key, committed payout lock and zero settled quantity. All other records survive byte-for-byte. The State output must match the expected header exactly, with just the update number and registry fields advanced. Membership, State lock, carrier and custody commitments are preserved. The manifest must match the actual bound, plain CKB Vault dependency. Neither a Vault spend nor a beneficiary payout is part of this transaction.

The live-cell test checks the actual original Vault OutPoint after transfer and again after governance. Both operations leave it live with identical data, lock and capacity. After the exact roster-authorized governance update, Carol independently withdraws 75 CKB, Alice 225 CKB and Bob 200 CKB. Each beneficiary signs their exact withdrawal. The residual Vault is rebound after each withdrawal, and the existing portable reserve exit retires the Factory after both the outstanding liability and business backing reach zero. Retirement uses the full roster's exact authorization.

Negative candidates reach the VM with live inputs. Missing Alice approval and a Bob-only signature fail. An overdraw and a modified unrelated claim fail even with the original aggregate conserved and Alice's signature present. Inflated liability, a substituted backing manifest and a stale source registry also fail. The original approved roster update references a consumed State once the transfer wins. Rewrapping its stale output against the new live State fails. A freshly roster-signed, higher-numbered update that tries to restore the old registry also fails.

## Role of the roster certificate

The local protection is a **script rule**. The opt-in profile checks the registry and custody on exact roster updates and does not admit portable roster vote publication. A stale roster certificate over the old allocation is rejected in the VM even when the signed target sequence is higher. This does not demonstrate a vote-round rotation or journal integration. The fixture uses a live-cell set and only models the ordering in which the owner transfer has won. A compatible prior exact update can win first, in which case its State change makes the earlier owner approval stale.

Upstream `5c13876a` implements exact, roster-authorized FX for member claims. Its script rotates the non-interference round on exchange and checks the round on later vote publication. Its journal reserves the current proposal before signing and governs canonical adoption. Those safeguards apply to Arthur's existing core exchange. This research profile neither invokes that exchange nor adds owner-transfer semantics to its journals. [Core FX design and signer flow](https://github.com/Morph-Channel-Network/Morph/blob/5c13876a1620724b1c56d6a2d6eeb8acdb13057e/docs/factory-exchange.md) · [Factory allocation ADR](https://github.com/Morph-Channel-Network/Morph/blob/5c13876a1620724b1c56d6a2d6eeb8acdb13057e/docs/adr/009-factory-disputes-and-succession.md)

**Integration question for Arthur.** Where should a core certificate commit the current economic root, and should an owner update rotate the same vote round or advance a separately checked economic round? The chosen boundary must make a pre-transfer roster certificate unusable against a confirmed owner successor and specify what each journal does with pending approvals and rollback. The next step is a joint transition matrix for both orderings and reorg restoration, followed by an adapter fixture using the agreed round and commitment rules.

## Accounting and reference comparison

| Stage | Business backing | Native reserve | State carrier |
| --- | ---: | ---: | ---: |
| Funding, transfer and governance | 500 CKB | 400 CKB | 1,000 CKB |
| After Carol, Alice and Bob withdraw, respectively | 425, 200, 0 CKB | 400 CKB | 1,000 CKB |
| Retirement | Zero | Two 200 CKB outputs | Separate 1,000 CKB return |

The 1,000 CKB carrier is pre-existing fixture geometry, funded independently of the 500 CKB business balance and 400 CKB reserve. The test checks CKB occupied capacity for all lifecycle outputs. The State occupies 545 CKB, the Vault 138 CKB and each payout 42 CKB with its short synthetic lock. In particular, Carol's 75 CKB fits this lock. No extra business backing or carrier top-up was needed. The funding, activation, transfer and terminal exit use 10,000 shannons each from separate synthetic funding or fee inputs. Governance, withdrawals and rebinding have zero fee delta. This fixture does not qualify zero-fee network inclusion or a production payout lock's minimum capacity.

| Measured operation | Serialized transaction bytes | VM cycles | Fee shannons |
| --- | ---: | ---: | ---: |
| Partial transfer | 1,894 | 2,740,012 | 10,000 |
| Carol withdrawal | 2,253 | 2,805,840 | 0 |
| Alice withdrawal | 2,253 | 2,778,367 | 0 |
| Bob withdrawal | 2,253 | 2,794,514 | 0 |
| Terminal retirement | 1,449 | 4,918,566 | 10,000 |

These counts are from one focused run. The Rust reference reaches the same 225/200/75 allocation but uses fungible owner/asset buckets, supports merging and multi-asset abstractions, and has no CKB VM or occupied-capacity requirement. The VM implementation keeps explicit claim IDs and a three-slot registry. It inserts a single fresh record and does not merge claims. Actual xUDT, non-Open phases, durable owner-package delivery, node relay and reorg behavior remain unqualified.

## Reproduce

```bash
CARGO_NET_OFFLINE=true bash scripts/build-contracts.sh
cargo test --locked --offline -p morph-core --test contract_scripts \
  factory_partial_transfer -- --ignored --test-threads=1 --nocapture
cargo test --locked --offline -p morph-core --test contract_scripts \
  -- --ignored --test-threads=1
```

The fresh build used pinned Rust 1.95.0 and the RISC-V target. Both focused fixtures passed and the full contract suite passed all 151 tests. The focused fixtures are `factory_partial_transfer_preserves_bound_vault_and_recovers_all_claims` and `factory_partial_transfer_rejects_unauthorized_or_nonconserving_updates`. This is local, synthetic CKB-VM evidence.
