# Architecture decision record

## Selected architecture

Select an authenticated policy root embedded in the existing Factory State identity for the opt-in profile. This preserves the current State and custody model while adding an explicit owner-only exchange path. Governance authorizes the root once during initialization. Later exchange transactions carry the policy terms and require only the two economic owners.

The root is `blake2b256(FACTORY_ECONOMIC_POLICY_DOMAIN || policy_terms)`. The experimental terms contain a version, an exchange permission flag, a nonzero policy nonce, a shared transfer domain and a maximum claim amount. The two Factories in the fixture adopt compatible terms.

## Candidate comparison

| Candidate | Correctness | Coordination | Storage and evidence | Decision |
| --- | --- | --- | --- | --- |
| State-embedded policy root | Policy is bound to State identity and every transition must preserve it | One governance enrollment, then owner-only exchanges | Fixed 32-byte root and fixed witness terms | Selected |
| Dedicated economic-rights domain | Strong separation and flexible policy administration | Requires an additional domain and custody bridge | Extra State, proof and recovery dependencies | Future investigation |
| Independently transferable instruments | Clear transfer semantics and isolated owner authorization | Low exchange coordination | Moves collateral into separate child arrangements and adds recovery dependencies | Comparison only |

The selected design does not claim that a 32-byte root alone solves policy administration in general. The root is sufficient for this bounded opt-in exchange because the exact terms are carried in the witness and checked against both State roots.

## Owner-only authorization result

The policy exchange executes with two owner signatures and zero governance signatures in the exchange witness. Post-exchange governance and retirement still use the original rosters. This reduces repeated exchange coordination while preserving governance participation for Factory administration and custody lifecycle operations.

The experiment does not qualify policy rotation, partial transfers, unequal claim amounts, multiple assets or a dedicated economic-rights domain.
