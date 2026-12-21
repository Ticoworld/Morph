# Correctness specification and recovery assumptions

## Latest-state enforcement

A vote must advance the live State update number, preserve Factory identity, custody, policy commitment and Vault roots, and carry owner signatures matching the immutable economic authorization commitment. A newer vote consumes the previous State. Replaying the older vote against the newer State is rejected.

## Challenge timing

The fixture uses the existing relative challenge delay of 48 blocks. Selection before the delay is rejected by the existing Factory dispute machinery. A monitor or any participant holding a newer signed state must publish it before selection. If no newer state is available to the chain before selection, the selected state is the newest state that was actually published.

## Data availability

Each beneficiary needs the latest signed economic state, the owner signature evidence, the live Factory State outpoint and the recovery witness data. After selection, either beneficiary can submit the recovery transaction. Recovery does not require a permanently available trading operator. Network progress and availability of the signed state remain assumptions.

## Recovery

The selected registry root is consumed by the existing claim-registry recovery path. The first recovery reduces the exact business lane and rebinds the State to the remaining Vault. The second recovery consumes the rebound State and remaining Vault, reducing the final liability to zero. Both beneficiary lock and public-key records are authenticated by the selected registry.

## Remaining integration

This qualification uses one Factory. A complete two-Factory exchange must prove that both Factory dispute domains select compatible economic states, preserve unrelated claims in both Vaults and recover both exchanged owners across both selected registries. That lifecycle remains open.
