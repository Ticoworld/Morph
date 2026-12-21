# Atomic cross-Factory research checkpoint

This directory records the jointly authorized ownership-only exchange experiment from `0db1a74`, completed through terminal retirement on the local branch `research/owner-authorized-cross-factory`.

- Specification: `SPEC.md`
- Lifecycle and accounting: `LIFECYCLE.md`
- Architecture decision: `ARCHITECTURE-DECISION.md`
- Resource comparison: `RESOURCE-COMPARISON.md`
- DEX assessment: `ASSESSMENT.md`
- Reproduction: `REPRODUCE.md`
- Arthur update draft: `ARTHUR-UPDATE-2.md`
- VM fixture: `crates/morph-core/tests/contract_scripts/factory_multi_asset.rs`

The executed fixture covers atomic exchange, post-exchange governance for both rosters, four independent beneficiary recoveries, terminal retirement for both Factories and independent member exits from both child arrangements. The full contract regression suite passes 129 tests.

The owner-authorized policy path remains an architectural assessment. The current State has no policy commitment that would make owner-only transfers safe across governance, recovery, materialisation, succession, dispute and retirement. No owner-only VM result is claimed.
