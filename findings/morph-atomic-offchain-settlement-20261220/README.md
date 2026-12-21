# Atomic off-chain economic settlement

This package continues from `5989a4e` on `research/atomic-offchain-economic-settlement`.

The lifecycle now executes two sequential owner-authorized economic-state updates in each Factory before selection. The final selected registries are committed jointly in one CKB transaction. Both exchanged claims are recovered independently, the second claims are recovered independently, both Vault allocations are rebound and both Factories retire through the canonical reduced retirement arrangement.

The executed fixture remains bounded at 25 CKB for Factory A and 35 CKB for Factory B. It demonstrates a 60 CKB synthetic lifecycle. It does not claim the 1,400 CKB accounting scenario.

## Result

- Two sequential economic-state updates per domain: pass.
- Stale older vote rejection: pass.
- Joint settlement consuming both States and Vaults: pass.
- Independent recovery of both exchanged claims: pass.
- Independent recovery of the remaining claims: pass.
- Terminal retirement of both Factories: pass.
- Full contract regression: 134 passed, 0 failed.

One CKB equals 100,000,000 shannons. The fixture uses 25,000,000,000 and 35,000,000,000 shannons for the recorded business backing lanes.
