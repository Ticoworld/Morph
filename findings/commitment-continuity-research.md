# Morph commitment continuity: consolidated research

**Status:** Local exploratory research, not a production protocol or a published release. This document brings together two preserved lines of work. The VM experiments use synthetic participants and CKB; their results are not native-node, legal-enforceability or security-audit findings.

## The idea

The original question was whether an economic commitment could retain its identity, agreed terms, backing and beneficiary recovery when its funding arrangement changes. A beneficiary should not have to end an agreement simply because the organization backing it changes. Potential future applications include service or payment commitments that survive a Factory restructure, and rebalancing commitments across independently funded groups.

The research began with Morph's Factory rights adjudication and nonterminal settlement, and voluntary departure through atomic succession. Those efforts provide relevant custody, authority and recovery foundations, but do not themselves solve arbitrary commitment portability. See the [adjudication decision](WO-MORPH-07/architecture-decision.md), the [succession overview](voluntary-factory-departure.md), and [current Factory rights and custody transitions](../docs/factory-multi-right.md).

## What was built

1. **Segregated collateral reference.** A host model kept an obligation and its collateral separate while changing the Factory administering it. It preserved the modeled beneficiary entitlement, but the original collateral stayed in place: administration moved, funding responsibility did not. Checkpoint `4cc56e2`.
2. **Collateral substitution and pooled rights.** Host models then replaced one Factory's backing with another's, and compared dedicated escrow with fully reserved pooled claims. The modeled transfer preserved terms, authorization, per-asset conservation and recovery under an ideal atomic ledger. Checkpoint `f054c69`.
3. **Isolated CKB-VM experiments.** A synthetic single-slot pool demonstrated creation, handoff and beneficiary settlement. A later shared pool held up to four commitments and tested transfers and independent settlement by several beneficiaries. These were actual VM executions, but used experimental custody scripts and zero-fee transactions, not Morph Factory custody. Checkpoints `3191699` and `7b45777`.
4. **Morph-primitive adapter.** An opt-in synthetic pool used Morph's actual Factory header, right and unanimous-signature parsers in the VM. Its custody cell and list commitment remained experimental; its list hash was not Morph's sparse rights root. It demonstrated two-member authorization and partitioning, but was not native Factory integration. Checkpoint `2cc043a`.
5. **Native Factory member-right experiment.** A new opt-in research program used phase-versioned Morph States, bound Vault manifests, canonical sparse rights roots and existing reduced release. It transferred one common member's entire 500 CKB ReserveClaim from one funded Factory to another, preserved the other snapshot records, and let the member recover through Morph's existing path. A previously materialised child recovered separately. Both Factories used the same three-member roster. See the [native technical report](WO-MORPH-NATIVE-PORTABLE/README.md), [VM output](WO-MORPH-NATIVE-PORTABLE/native-vm.log) and [prior succession regression](WO-MORPH-NATIVE-PORTABLE/prior-succession-vm.log). Checkpoint `b6c71cf`.

The distinction in the last result is essential. A **portable Factory member right** here is a matching aggregate ReserveClaim belonging to a member of both Factories. A **portable third-party commitment** would need its own durable identity, beneficiary, terms and recovery protections even when the beneficiary is not a Factory member. The latter has not been demonstrated in Morph. Matching a right tuple in two Factory roots does not by itself establish continuity of an independent agreement.

## What the measurements showed

In the synthetic adapter's two-obligation example, one pooled cell required 1,038 CKB of minimum initial funding, versus 1,418 CKB for two separately funded one-claim cells: a **26.8%** difference for that layout. When a second empty pool already had to exist, the compared initial requirement was 1,418 CKB in either arrangement. The earlier four-claim pool also saved occupied capacity while increasing per-settlement data and validation work. These are synthetic layout results, not a matched comparison with actual Morph child channels.

The adapter's partition transaction measured about **21.1 million cycles and 1,942 bytes**, using two-member rosters and zero fixture fees. The native member-right transfer measured **38.7 million cycles, 3,591 bytes and a 0.05 CKB fixture fee**, using three-member rosters, full sparse snapshots, real Factory Vault dependencies and an external fee cell. Their different inputs and guarantees make this an architectural comparison, not a controlled performance ratio.

The native transfer kept both Vaults in place: each Factory held a 1,000 CKB State carrier and a 9,600 CKB Vault at handoff. Its full 23-transaction fixture used 1.0502 CKB in fees and 48,000.1004 CKB of gross seeded funding liquidity; much was returned as change. Code dependencies were separate and substantial in the synthetic fixture. The [native report](WO-MORPH-NATIVE-PORTABLE/README.md) explains the full accounting and the limits of comparing it with an independently materialised child.

## What remains open

The native profile requires two resolved, bound, single-CKB-Vault Factories with three members; the source claim must be nonzero, the destination matching claim zero, and the claimant must have the same key in both. Different rosters, partial transfers, third-party beneficiaries, independently named agreements, multiple assets and membership changes remain untested. The new program must be opted into at funding; it cannot authorize a legacy Factory input.

General commitment continuity would require an authenticated obligation identity and agreed beneficiary policy, plus protection through every ordinary State update, Vault transition, child materialisation, adjudication and terminal path. Recovery must remain executable with appropriate data, keys, fees and payout geometry, including when a roster is unavailable. Reorgs, data delivery, signer reservations, denial-of-service bounds, native-node behavior and independent security review remain open. The present results should not be described as production-ready or as proof that all member or beneficiary exits are live.

## Possible applications

The demonstrated member-right transfer could inform opt-in reallocation between separately funded Factories that share a member and can obtain both rosters' consent. The broader, unproven direction could support restructuring a payment or service arrangement without replacing the beneficiary's agreement, or splitting and merging organizations while retaining defined commitments. Those applications require the missing obligation, authorization and recovery work above; they are research opportunities, not current Morph capabilities.

## Branches, evidence and reproduction

Both branches are local and unpublished. A collaborator needs a repository copy containing both refs; an upstream-only clone will not contain these experiments.

| Local branch | Preserved code checkpoint | Location |
| --- | --- | --- |
| `research/commitment-continuity` | `2cc043a` | Frozen adapter and earlier experiments; not currently checked out in a worktree. |
| `research/native-commitment-continuity` | `b6c71cf` | Native experiment; checked out in the attached `commitment-continuity/Morph` worktree. This overview is a later documentation-only commit on the same branch. |
| `research/morph-member-departure-03` | `d7a44b7` | Earlier succession research; separate existing worktree. |

On the research machine, the common Git repository is `C:/Users/timot/Desktop/2026/CKB/QuotaCell-Research/Morph/.git`. The native worktree is `C:/Users/timot/.codex-plus/worktrees/commitment-continuity/Morph`, and the earlier succession worktree is `C:/Users/timot/.codex/worktrees/morph-member-departure/Morph`. The adapter checkpoint is `2cc043abe336bf404e052c999bb1d7014b7c777c`; the native code checkpoint is `b6c71cfecfc69ffae00bec83dcfa1b6a691a583a`.

The six adapter-line checkpoints `4cc56e2`, `f054c69`, `952494b`, `3191699`, `7b45777` and `2cc043a` are ancestors of the first branch. The native branch descends from `d7a44b7` and contains `b6c71cf`; the branches diverge from upstream base `312439a` and must both be preserved. To see their current local tips, run `git rev-parse refs/heads/research/commitment-continuity refs/heads/research/native-commitment-continuity`.

The adapter reports are on the other, unpublished branch, so public URLs for them are not available. Read the preserved originals directly without switching branches:

```sh
git show 2cc043a:research/commitment-continuity/README.md
git show 2cc043a:research/commitment-continuity/SECOND-EXPERIMENT.md
git show 2cc043a:research/commitment-continuity/vm/README.md
git show 2cc043a:research/commitment-continuity/vm/MULTI-POOL.md
git show 2cc043a:research/commitment-continuity/vm/COMPOSABLE-ADAPTER.md
```

Those reports contain the adapter's source paths, deterministic test commands and VM measurements. The [native report's reproduction section](WO-MORPH-NATIVE-PORTABLE/README.md#reproduction) records the required Rust toolchain, focused contract build, ELF placement and VM test commands. It also distinguishes recorded evidence from unrun checks. Reproduce the adapter tests from a clean checkout of its branch, and native tests from a clean checkout of the native branch; do not assume either branch contains the other's files.

## Local preservation inventory

On 12 December 2026, both branch tips and 18 identified historical checkpoints were verified reachable; `git fsck --connectivity-only --no-reflogs` reported dangling objects but no missing-object errors. The current repository's `origin/main` reference was `312439a`. This is a local-reference check, not a fresh remote fetch. No objects were pruned.

The attached worktree's `target` held about **1.28 MiB** of contract binaries. Nine baseline binaries, totaling **1,045,720 bytes**, were hash-identical to copies in the earlier succession worktree; they are rebuildable duplicates, but this worktree's test harness currently expects its local copies. The prior succession worktree's target held about **720 MiB**. The shared WSL Cargo target at `/home/timot/ayrvo-wo02d-fiber-target` occupied **3.7 GiB** and also serves other work; it must not be treated as disposable solely for this research. Two old contract-test executables there total about **12.7 MiB** and are rebuildable candidates for later review. An ignored Python `__pycache__` held **15,494 bytes** of regenerable bytecode. Windows C: had approximately **41.03 GiB free**; the WSL filesystem reported approximately **922 GiB available**. Sizes are a point-in-time inventory and can change. Nothing was deleted.
