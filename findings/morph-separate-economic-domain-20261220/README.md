# Separate economic dispute domain implementation

This branch continues from `0b25f9b` and preserves `57bdae5`. The frozen implementation snapshot is `29a5043`.

The opt-in economic-domain recovery path uses a domain cell carrying the Factory economic root, authenticated registry commitment and domain sequence. Recovery publishes the advanced claim-registry commitment and reduced manifest in an unbound Factory State, then uses the canonical Vault rebinding transition before ordinary governance resumes.

The preserved pre-fix construction left the State's old registry commitment and Vault outpoint root unchanged after changing the registry and Vault. The next governance transition was rejected with `FactoryMultiAssetPartitionMismatch`. The corrected fixture now keeps the Factory Open, rebinds the recovered Vault, executes subsequent governance, transfers the remaining claim to a new owner, settles that claim and retires the Factory.

The economic-domain cell in the latest fixture uses an always_success synthetic lock. The 48-block challenge lifecycle is evidence from earlier dispute fixtures and is not re-executed by this continuation fixture.
