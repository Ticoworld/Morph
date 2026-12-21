# Architecture decision

The selected profile keeps Factory governance, Vault custody and economic ownership distinct.

Factory members still authorize the opt-in profile and retain ordinary governance authority. The economic domain cell commits to the Factory economic root, claim-registry commitment and sequence. A recovery or transfer witness must authenticate the old and new registries, preserve aggregate liabilities, preserve unrelated records, preserve the Vault lock and capacity rules, and advance the domain sequence.

Recovery publishes an unbound State because the old Vault outpoint is consumed. Canonical rebinding authenticates the new Vault outpoint before ordinary governance continues. This is the construction that resolves the earlier `VaultOutPointMismatch` boundary without weakening custody validation.

The transfer transition requires the current claim owner's signature. It changes the selected record's beneficiary lock and public key while preserving claim identity, amount and settled balance. The transfer State is rebound before the new owner recovers. Existing Factory profiles and ordinary governance paths remain unchanged because the transfer magic is opt-in to the economic-domain profile.

Atomicity in this profile means authenticated ownership-state transition and continuous backing. Recovery withdrawals occur afterward and may be independent. The profile does not claim simultaneous withdrawal or a formal security proof.
