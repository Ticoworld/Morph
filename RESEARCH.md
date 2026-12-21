# Morph economic ownership and settlement research

This note records the local research branch based on frozen implementation checkpoint `29a5043` and corrected review checkpoint `3fcc179`. The work investigates whether Morph can separate Factory governance from independently enforceable financial ownership while preserving shared Vault custody, recovery and retirement.

## Research question

Arthur Zhang's original question concerned whether a Morph Factory could support economic rights that survive member changes and can be recovered by external beneficiaries. The experiments extend that question to ownership exchange, dispute recovery and continued Factory operation.

The original Factory model binds operational authority, membership and custody transitions to the Factory State and its governance roster. The experimental profile separates those roles. Factory members authorize the opt-in profile and continue to govern the Factory. An authenticated economic registry records external claims. A shared Vault remains the backing source. Economic owners authorize the financial operations admitted by the profile.

## Contributions demonstrated

- Shared-Vault economic ownership. External beneficiary claims are authenticated outside the membership roster and recover directly from Factory custody.
- Multiple beneficiaries. Independent claim records remain backed by one Vault and unrelated records survive settlement.
- Cooperative cross-Factory exchange. Disjoint governance rosters can authorize an atomic ownership exchange while Vault backing stays in place.
- Owner-authorized exchange. A pre-authorized policy admits owner signatures without fresh Factory signatures for each cooperative exchange fixture.
- Batched settlement. Multiple unequal claim changes can be committed in one authenticated settlement path.
- Economic dispute recovery. Newer economic state can be selected and stale state rejected under the bounded dispute profile.
- Joint atomic settlement. Two dispute domains can establish a consistent bounded outcome before independent beneficiary withdrawals.
- Continued governance. After shared-Vault recovery, canonical Vault rebinding restores ordinary governance under the original roster.
- Subsequent ownership transfer. The retained Factory transfers the remaining 150 CKB claim to Carol, rebinds the State and lets Carol recover independently before retirement.

These results separate governance authority, custody, economic ownership and settlement state. They show how financial rights can remain externally owned while Factory members retain control of Factory operations and unencumbered reserves.

## Evidence and implementation

The primary fixture is `crates/morph-core/tests/contract_scripts/factory_multi_asset.rs`, function `factory_separate_economic_domain_settles_while_factory_remains_open`.

The economic-domain transfer verifier is in `contracts/morph-script-common/src/factory_multi_asset_runtime.rs` at `verify_economic_domain_transfer`. Its opt-in witness magic is defined in `contracts/morph-script-common/src/factory_multi_asset/state.rs`.

The local package records the lifecycle and accounting in `findings/morph-consolidated-economic-ownership-20261220/LIFECYCLE.md` and the architecture in `findings/morph-consolidated-economic-ownership-20261220/ARCHITECTURE-DECISION.md`.

Fresh clean execution output is included in `findings/morph-consolidated-economic-ownership-20261220/EXECUTION-BUILD.log`, `EXECUTION-FOCUSED.log` and `EXECUTION-FULL.log`. The full contract suite completed with 135 passed tests and zero failures.

## Accounting

The fixture uses exact shannon accounting with 1 CKB equal to 100,000,000 shannons.

- Shared business backing is 25,000,000,000 shannons, or 250 CKB.
- Beneficiary claims are 10,000,000,000 and 15,000,000,000 shannons, or 100 CKB and 150 CKB, totaling 250 CKB. Claims are liabilities against the business backing.
- Retirement reserves are 20,000,000,000 shannons per payout slot, or 200 CKB each, with 400 CKB across the two payout slots.
- Synthetic carrier capacity is 100,000,000,000 shannons, or 1,000 CKB per carrier.
- The fixture's 10,000-shannon fee delta is 0.0001 CKB.

## Reproduction

From the repository root in Ubuntu WSL with the pinned toolchain

```bash
scripts/build-contracts.sh
cargo test -p morph-core --test contract_scripts \
  factory_separate_economic_domain_settles_while_factory_remains_open \
  -- --ignored --nocapture
cargo test -p morph-core --test contract_scripts -- --ignored
```

All keys, assets, Vaults, carriers and fees are synthetic. Build artifacts remain under `target/` and are excluded from the review branch.

## Historical references

The branch preserves the major local milestones from `db92202` through `3fcc179`, including `0db1a74`, `cdb684b`, `52f42b1`, `d3ba744`, `c104aba`, `48a533d`, `d23b156`, `a4f6e6b`, `5989a4e`, `57bdae5`, `fc945bc`, `0b25f9b` and `29a5043`.

## Qualification boundaries

- The economic-domain cell uses an `always_success` synthetic lock. Standalone domain-lock security is unqualified.
- The latest retained-Factory fixture reports a 48-block monitoring parameter. The complete challenge lifecycle is evidence from earlier dispute fixtures and is not re-executed by this continuation fixture.
- Recovery assumes participants retain the authenticated registry and submit evidence within the monitoring window. Data unavailable to every participant cannot be recovered.
- The post-dispute transfer demonstrates one-sided ownership transfer and new-owner recovery. It does not establish a complete two-sided trade after dispute recovery.
- CKB-VM fixtures are bounded experimental evidence. They are not formal verification, production security qualification or a deployment recommendation.

## Review links

After publication, the branch is intended to be reviewed at `https://github.com/Ticoworld/Morph/tree/research/economic-ownership-and-settlement`, with this note at `https://github.com/Ticoworld/Morph/blob/research/economic-ownership-and-settlement/RESEARCH.md` and a baseline comparison at `https://github.com/Ticoworld/Morph/compare/main...research/economic-ownership-and-settlement`.
