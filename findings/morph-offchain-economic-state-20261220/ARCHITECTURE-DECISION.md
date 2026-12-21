# Architecture decision record

## Candidates

| Candidate | Strength | Unresolved requirement | Result |
| --- | --- | --- | --- |
| Dedicated bilateral economic state | Existing CKB-VM state and final recovery machinery | Latest-state replacement and stale-state challenge | Selected for boundary experiment |
| Optimistic state channel with challenge window | Can allow off-chain updates and latest-state dispute | Requires a new settlement cell, timeout semantics and challenger path | Next design |
| Partitioned ownership roots | Limits contention between domains | Each partition still needs complete recovery and backing proofs | Comparison |
| Batched on-chain settlement | Qualified two-trade reduction | Still consumes Factory State per batch | Previous checkpoint |

## Selected boundary result

The dedicated economic state uses signed bilateral state packages. Ten economic updates are signed off-chain. The live CKB State remains at the prior published header. A final transaction must first publish the latest state, then the existing finalisation path can recover funds.

This proves that Morph can carry an off-chain signed economic journal and settle it with one later State transition. It does not prove that the latest state is uniquely enforceable. Before publication, the older state can still recover, and the current State Type has no way to compare it with a newer off-chain signature set.

## Required next architecture

A complete off-chain domain needs an explicit settlement cell or Type Script that commits a sequence number, accepts a latest-state settlement proposal and opens a challenge period. A challenger must be able to present a newer valid state and supersede the proposal. Final recovery must become available after the challenge window without an operator. The challenge state must also bind the Factory Vault roots and unrelated liabilities.

The current fixture does not implement this new settlement domain. It preserves the exact requirement instead of treating signed off-chain messages as final settlement.
