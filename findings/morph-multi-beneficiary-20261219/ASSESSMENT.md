# Research assessment

The registry root is a useful ownership boundary for future transferable financial rights because the beneficiary identity, claim amount, settlement progress and source Factory can be committed independently of Factory membership. A future transfer operation would need to authenticate a new beneficiary key and lock, preserve claim backing, advance a nonce and prevent replay. The current profile has no transfer operation and therefore demonstrates recovery only.

Cross-Factory exchange requires an atomic bridge that commits both Factory identifiers, both registry roots, the exact exchanged claims and the backing partition. The current Factory materialisation frame is single-Factory and N-of-N. It cannot authorize a cross-Factory exchange.

A Morph-based DEX settlement could use the registry as a claim escrow for orders or settlement legs, with each leaf binding an order nonce, asset lane, beneficiary and amount. The exchange would still need a separate authenticated matching and fill commitment, price and expiry semantics, partial-fill rules, and atomic backing across both sides. Those requirements remain design work and are not demonstrated by this experiment.
