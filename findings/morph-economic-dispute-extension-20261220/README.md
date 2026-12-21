# Economic dispute extension research

This package continues from `c104aba` on `research/offchain-economic-state` and qualifies selected-state recovery for two exchanged beneficiaries under actual shared-Vault custody.

The explicitly opted-in economic dispute profile accepts owner-authorized latest State votes, rejects stale replay, waits through the existing challenge delay, selects the latest state and recovers both beneficiaries' claims independently from the selected registry.

The fixture is single-Factory and uses 25 CKB of synthetic business backing. Complete two-Factory exchange integration remains the next boundary.
