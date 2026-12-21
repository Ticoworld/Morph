# Post-dispute Factory continuation

This branch preserves `57bdae5` and investigates whether a dispute-selected Factory State can return to ordinary open-state governance.

The existing dispute profile admits selected States as exact sources for recovery and retirement. Its ordinary update path requires an Open source State. A local opt-in reopen prototype was constructed with an authenticated two-member roster signature and unchanged economic registry, custody, Vault outpoint and claim backing.

The attempted CKB-VM transition was rejected by the canonical Vault dependency check with `VaultOutPointMismatch` before ordinary governance could execute. The experiment therefore does not claim reusable post-dispute operation.

The precise unresolved requirement is a canonical continuation witness and dependency arrangement that reopens a selected State while preserving the authenticated Vault outpoint set. Any future implementation must also prove that settled claims remain immutable and that outstanding claims retain independent recovery.

The 1,400 CKB reconstruction was not attempted on this branch. The 60 CKB lifecycle at `57bdae5` remains the bounded reference.

No production authority rules, upstream branches or real funds were modified.
