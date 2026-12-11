# Draft PR description

**Suggested title** — Research: Voluntary Factory departure through atomic succession

## Summary

This research candidate evaluates a voluntary three-to-two Factory departure with one native-CKB Vault. A single bridge transaction retires the resolved old Factory, pays the departing member's selected claim and agreed reserve share, and moves survivor funds directly into a fresh two-member Factory. Permissionless activation then binds the successor Vault. The test fixture exercises a survivor-only rights update, an eligible single-survivor reduced withdrawal, and recovery of an already materialised child using its original authority.

This work addresses the voluntary-departure portion of issue #48 and uses the certificate adjudication flow from the issue #65 research. It depends on PR #67 at `e0457935c7cd96ef5fd7ae9fb49b36e986967ced`. Review the incremental diff from that checkpoint. [Issue #48](https://github.com/Morph-Channel-Network/Morph/issues/48) · [Issue #65](https://github.com/Morph-Channel-Network/Morph/issues/65) · [PR #67](https://github.com/Morph-Channel-Network/Morph/pull/67)

## Evidence

- **CKB-VM/TestTool** — With synthetic participants and funds, the bridge paid Alice 2,100 CKB and transferred 8,500 CKB directly into successor custody. The VM accepted alternate fee-backed activation and rejected a bridge against legacy pinned scripts. The bridge and activation measured 25,158,876 cycles, 3,853 serialized bytes and 0.10 CKB in fixture fees. They required zero fresh Factory custody capital at the handoff. The full fixture's 29,000.0502 CKB of gross seeded capacity includes initial custody funding and fee liquidity.
- **Recorded checks** — 2/2 focused VM tests passed, including a later replay against the preserved ELF. The 118/118 contract suite includes those focused tests. The WO-06 host suite passed 9/9 and the shared script library passed 13/13.
- **Host models** — The wallet replacement fallback and atomic succession each passed six tests. Interrupted delivery, rollback and replay against a competing spend, and lone-survivor recovery through fallback and maturity use modeled journals, receipts and chain observations.

## Compatibility and remaining work

The source Factory must opt in at funding with the experimental immutable `morph-factory-succession` Type and Vault Lock. The successor uses a fresh identity and binding context. The accepted scope is limited to a unanimous departure. Joins, key rotation, unavailable-member removal and general asset and obligation accounting remain open under issue #48.

Production adoption requires independent review of script-group bindings, durable signer reservations and packet delivery, restart and reorg recovery, and native-node qualification of maturity, confirmations, competing spends, fees and exit liveness. [Issue #48](https://github.com/Morph-Channel-Network/Morph/issues/48)

Implementation checkpoint `9150f6c21decaad643c02e53ba806725e668ca28`. [Acceptance review](https://github.com/Ticoworld/Morph/blob/research/morph-member-departure-03/findings/WO-MORPH-MEMBER-DEPARTURE-04/acceptance-review.md) · [Measurements and reproduction commands](https://github.com/Ticoworld/Morph/blob/research/morph-member-departure-03/findings/WO-MORPH-MEMBER-DEPARTURE-03/qualification.md)
