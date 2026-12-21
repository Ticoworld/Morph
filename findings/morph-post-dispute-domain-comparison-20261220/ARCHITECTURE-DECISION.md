# Post-dispute continuation architecture comparison

This package continues from `fc945bc` and preserves the completed bounded lifecycle at `57bdae5`.

The `VaultOutPointMismatch` result is treated as a concrete validation failure in the attempted Selected-to-Open prototype. It does not establish that continuation is impossible.

## Direction comparison

| Direction | Custody impact | Claim recovery | Factory operation | Main unresolved requirement |
| --- | --- | --- | --- | --- |
| Reopen | Same Vault and State | Existing recovery path | Direct continuation | Canonical selected-to-open transition and Vault dependency proof |
| Successor | Retire old State and create successor custody | Transfer registry and backing atomically | New Factory identity | Successor handoff must preserve every outstanding entitlement |
| Separate dispute domain | Factory State remains operational | Economic domain authorizes recovery against shared custody | Ordinary Factory operations continue | Vault authority must recognize the domain without weakening custody |

## Decision

Prioritize a separate opt-in economic dispute domain. The current Factory State couples economic dispute selection to Factory lifecycle phase. A dedicated domain can keep the governance State Open while selecting economic registry states independently.

The domain must be bound to the Factory identity, Vault type hash, authenticated claim registry root, outstanding aggregate and Vault outpoint set. Recovery must consume the domain state and the corresponding Vault together, with conservation checked by the Vault authority. A Factory member must opt in at creation. Existing Factory profiles remain unchanged.

This direction is a new architecture. It is not demonstrated by the existing selected-State fixtures and must not be presented as implemented.
