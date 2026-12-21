# Evidence and limits

Existing local evidence establishes the following.

- `57bdae5` demonstrates joint atomic settlement, dispute resolution, independent recovery and terminal retirement in a 60 CKB bounded fixture.
- `fc945bc` records a Selected-to-Open attempt rejected by the canonical Vault dependency check with `VaultOutPointMismatch`.
- Existing dispute fixtures show that claim recovery is currently authenticated through Factory State registry roots.

No separate economic dispute domain has been implemented in this branch. The recommended next implementation should add a distinct opt-in domain type and a dedicated Vault authority rule, then qualify one beneficiary recovery while Factory governance remains Open.
