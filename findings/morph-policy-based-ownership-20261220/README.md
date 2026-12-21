# Policy-based financial ownership research

This package continues from `892c8a5` on `research/policy-based-financial-ownership` and preserves the cooperative reference at `cdb684b` with tag `morph-cooperative-exchange-cdb684b`.

The opt-in profile embeds an authenticated economic policy root in the existing immutable `challenge_policy_commitment` field. The policy root is the hash of fixed terms containing a version, exchange permission, nonce, shared transfer domain and maximum claim amount. Governance adopts the root during Factory initialization. Existing profiles do not carry this root and retain their existing authorization rules.

The new policy exchange witness carries both registry transitions, both Vault manifests, both policy-term images and two owner signatures. Factory Type verifies the terms against both old and new State roots, requires compatible transfer domains and limits, preserves Vault custody and authorizes the changed records with the current owners. No governance signatures are present in the policy exchange frame.

The focused fixture completes initialization, activation, owner-only exchange, ordinary post-exchange governance, four beneficiary recoveries, terminal retirement and member recovery for the two 1,400 CKB synthetic Factories.

This is bounded local CKB-VM evidence. It is not formal verification or production qualification.
