# Architecture decision

## Selected qualified model

Use a jointly authorized ownership-only exchange. Both Factory governance rosters and both current claim owners sign one exact transaction. The transaction changes registry identities while preserving both Vaults and all economic amounts.

The exchange is independent of Factory membership. Alice and Bob sign as current claim owners. They are not inserted into either participant commitment. Factory members authorize the State transition and preserve the existing custody boundary.

## Completed lifecycle

The selected model now has executed evidence for atomic exchange, both post-exchange governance updates, four independent beneficiary recoveries, terminal retirement for both Factories and independent member exits from each terminal child arrangement. The two-roster retirement builder binds each Factory's own identity, Factory Type, package, roster commitment and shared VM context.

## Alternatives

An owner-authorized exchange under pre-established rules would reduce fresh governance coordination. The current State and registry profile has no policy root enforced across every Factory operation, so that path remains unqualified. A child arrangement can provide practical transferability by moving selected collateral, but it changes custody and fails the no-Vault-movement objective.

## Demonstrated properties

- Atomic two-Factory State and Vault transition
- Disjoint governance rosters
- Unchanged Vault capacities and economic roots
- Exact owner authorization
- Preservation of unrelated claims
- Independent recovery by both exchanged owners
- Independent recovery by both unrelated beneficiaries
- Ordinary post-exchange governance under both rosters
- Terminal retirement under both rosters
- Independent member recovery from both terminal child arrangements
- Unchanged Factory membership

## Owner-authorized policy assessment

An owner-only exchange under pre-established rules remains unimplemented. The current Factory State carries a registry root but no policy root that binds transferable claim classes, allowed counterparties, nonces, expiry or transfer domains. Adding owner-only authorization would require a new opt-in State extension and enforcement at governance, recovery, materialisation, succession, dispute and terminal paths. Without that cross-operation policy commitment, owner signatures alone could authorize a registry change that later custody paths do not preserve.

A sound opt-in design would enroll a policy root through a normal Factory governance update. The root would commit a policy version, permitted transfer classes, nonce domain, expiry rules, counterparty domain and any partial-transfer constraints. Every later State transition would copy and authenticate that root. An owner-only exchange would require both owner signatures, both current policy roots, a fresh nonce and an exact transaction binding. Recovery and retirement would reject stale or absent policy evidence. This design is a proposal, not an implemented result.

## Outstanding requirements

- Owner-only policy exchange VM prototype
- Unequal and partial transfers
- Multiple assets and multiple exchanged records
- Reorg/finality analysis and formal verification

