# Off-chain economic state research

This package continues from `d3ba744` on `research/offchain-economic-state` and preserves all earlier checkpoints, tags, archives and checksums.

The executable result is a bounded optimistic economic-domain fixture using Morph's existing bilateral state-channel machinery. Ten sequential economic states are jointly signed off-chain. No CKB transaction consumes the domain State for those ten updates. One later State transition publishes the latest signed state, after which final recovery executes in CKB-VM.

The experiment also demonstrates the architectural boundary. Before the latest state is published, the live State rejects the latest unpublished header, while the older live state remains recoverable. The current machinery has no challenge or latest-state replacement rule, so stale-state rejection is absent. The domain fixture is therefore a recovery-boundary qualification, not a complete independent economic settlement layer backed by both Factory Vaults.
