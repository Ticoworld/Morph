# Correctness specification

A financial claim is the authenticated registry record consisting of claim identifier, beneficiary lock, beneficiary public key, amount and settled amount. Factory governance authenticates custody and State continuity. Economic owners authenticate permitted ownership and settlement evidence.

A joint settlement is enforceable when both selected States are present as transaction inputs, both corresponding Vaults are present as inputs, the frame is marked with the joint flag, both selected State roots are equal, each domain preserves its registry root and outstanding aggregate, both State update numbers increment by one, and all owner signatures verify over the transaction hash and shared terms.

The verifier preserves conservation by requiring unchanged Vault capacities, locks and empty data. It preserves unrelated claims by requiring each registry to remain unchanged in this commit. Recovery consumes one selected State and its corresponding Vault, authenticates the registry record and marks only the settled claim.

Atomicity means the two Factory State/Vault transitions are one CKB transaction. It does not mean the two beneficiary withdrawal transactions are simultaneous.

The 48-relative-block challenge period remains a monitoring assumption for publishing the latest economic state before selection. Recovery still depends on at least one participant possessing and submitting valid evidence and on transaction inclusion with sufficient fees.

The bounded CKB-VM fixture is executable evidence, not a formal proof. Formal verification remains required for registry conservation, cross-domain commitment uniqueness, replay resistance, liveness under withheld evidence and retirement interaction.
