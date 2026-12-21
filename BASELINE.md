# Baseline and publishable history

The experimental implementation is based on upstream baseline commit `1b6f55ad5870f7560ffbfd6330a1638620f8b464`, the merge base used by the local research branch before the experimental Factory ownership changes.

The frozen implementation snapshot is `29a5043`. The corrected review documentation is `3fcc179`, with `RESEARCH.md` added for GitHub review.

This publishable branch preserves the source tree and research milestones while rewriting its branch history to remove `docs/evidence/private-records-2026-11-10` from every reachable commit. Existing local branches, tags and archives remain untouched in the source workspace.

The branch contains no credentials, private configuration or build output. A path audit over the branch's reachable objects returns no private-records entries.
