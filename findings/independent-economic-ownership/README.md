# Independent Economic Ownership Extension

TicoWorld · 27 December 2026 · Local research branch

Factory custody can back a claim owned by someone outside its roster. In the reference experiment, a single CKB transaction transfers two such rights and updates both Factory States while leaving both original Vaults live at their original OutPoints. The new owners can authorize a further exchange or withdraw independently later. Each Factory retains its own roster and custody authority.

- [Extension specification, lifecycle and integration roadmap](SPECIFICATION.md)
- [Qualification matrix and reproduction](QUALIFICATION.md)
- [Research-paper contribution draft](PAPER-DRAFT.md)
- [Composable-rights milestone, host model and qualification](COMPOSABLE-RIGHTS.md)
- [Partial CKB transfer VM lifecycle and integration boundary](PARTIAL-TRANSFER-VM.md)
- [Atomic partial cross-Factory exchange, accounting and round proposal](PARTIAL-EXCHANGE-VM.md)
- [Provisional native adapter, upstream assessment and acceptance criteria](INTEGRATION-READINESS.md)
- [Reference verifier](../../contracts/morph-script-common/src/factory_multi_asset_runtime/portable_payout.rs) and [VM fixtures](../../crates/morph-core/tests/contract_scripts/factory_portable_payout.rs)

The branch extends the public [cross-Factory review checkpoint](https://github.com/Ticoworld/Morph/tree/research/cross-factory-recovery-review) through local checkpoint `b36b437`. The existing portable payout pays both parties and changes the Vault OutPoints. The state-only operation keeps both claims outstanding under new ownership. It uses a separate signing frame and leaves the payout path available as a comparison. Earlier exact-transaction restart fixtures remain in the branch. This research does not modify or replace upstream [issue #69](https://github.com/Morph-Channel-Network/Morph/issues/69).
