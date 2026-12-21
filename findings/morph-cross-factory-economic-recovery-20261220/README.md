# Cross-Factory economic recovery

This package continues from `d23b156` on `research/economic-dispute-recovery`.

The executable fixture runs two independently governed dispute-enabled Factories in one local CKB-VM context. Each Factory publishes an older and newer owner-authorized economic vote, rejects stale replay, selects the newer state after the 48-block challenge delay and recovers the exchanged beneficiary claim from its selected registry. The unrelated claim remains in each registry and the two Vault backings remain authenticated.

The fixture uses synthetic backing lanes of 25 CKB and 35 CKB. It proves cross-Factory consistency of selected ownership mappings and recovery. The earlier 1,400 CKB scenario and terminal retirement are preserved references, while this branch isolates the dispute/recovery boundary.
