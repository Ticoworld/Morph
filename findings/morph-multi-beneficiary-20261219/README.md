# Multi-beneficiary checkpoint

This directory records the bounded three-beneficiary shared-Vault experiment on branch `research/multi-beneficiary-shared-vault`.

- Specification: `SPEC.md`
- Accounting: `LIFECYCLE-ACCOUNTING.md`
- Resource comparison: `RESOURCE-COMPARISON.md`
- Architecture decision: `ARCHITECTURE-DECISION.md`
- Future-rights assessment: `ASSESSMENT.md`
- VM fixture: `crates/morph-core/tests/contract_scripts/factory_multi_asset.rs`

The fixture `factory_three_beneficiary_registry_preserves_claims_through_recovery_and_governance` passed with the full ignored contract suite at 128 passed and 0 failed. The prior checkpoint baseline was 127 passed. The branch remains local and no deployment or publication was performed.
