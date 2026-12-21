# Lifecycle evidence

The fixture runs two dispute-enabled Factories with disjoint synthetic rosters.

1. Both Factories are funded, activated and published.
2. Each domain publishes an older state, an intermediate state and a latest state. The latest state is selected after the 48-block delay. Replaying the older state is rejected.
3. The two selected registries are committed in one joint transaction with four owner signatures and no fresh governance signatures.
4. Bob and Alice independently recover the exchanged claims from the joint outputs.
5. The remaining claims are recovered independently from each domain.
6. Both Vaults are rebound with zero remaining business allocation.
7. Canonical retirement arrangements consume each final selected State and Vault and pass local CKB-VM validation.

The final execution line records the measured cycles and all pass markers. The lifecycle intentionally uses the 25/35 CKB bounded fixture. The 1,400 CKB cooperative scenario remains a separate reference and still requires a matched dispute-backed reconstruction.
