# Consolidated Morph economic-rights research package

This local package consolidates the shared-Vault ownership and dispute-domain experiments from `db92202` through `29a5043`. It is an internal review artifact. No deployment, publication or real funds are involved.

## Current reference

- Branch `research/separate-economic-dispute-domain`
- Frozen implementation checkpoint `29a5043`
- Prior continuation checkpoint `0b25f9b`
- Cooperative exchange reference `cdb684b`
- Policy-authorized exchange reference `52f42b1`
- Joint settlement and retirement reference `57bdae5`

The full CKB-VM contract suite passes 135 fixtures in the fresh reproduction. The historical 134-test baseline remains represented by the earlier checkpoints, with the separate-domain lifecycle as the added fixture. Fresh output is recorded in `EXECUTION-FOCUSED.log` and `EXECUTION-FULL.log`.

## Current result

A Factory can remain Open after a shared-Vault economic recovery. The corrected recovery publishes the new authenticated claim registry and reduced manifest in an unbound State. Canonical Vault rebinding then restores ordinary governance.

The retained Factory subsequently performs an owner-authorized claim transfer. The original 150 CKB claim moves to Carol while Vault capacity and business backing stay unchanged. Carol recovers independently, and the Factory retires after all claims settle.

## Review material

- `MILESTONES.md` records the major checkpoints.
- `LIFECYCLE.md` records the executed stages and accounting.
- `ARCHITECTURE-DECISION.md` states the opt-in transfer and recovery model.
- `REPRODUCE.md` gives relative-path local commands.
- `LIMITATIONS.md` records assumptions and verification work.

## Qualification disclosures

The latest fixture uses an always_success synthetic lock for the economic-domain cell. This demonstrates fixture wiring and commitment validation, not standalone domain-lock security. The 48-block challenge and monitoring lifecycle is qualified by earlier dispute fixtures referenced in MILESTONES.md; the latest retained-Factory fixture reports the parameter but does not execute that complete challenge sequence.
