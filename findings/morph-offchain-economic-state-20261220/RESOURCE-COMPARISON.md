# Resource and coordination comparison

| Workload | Off-chain domain boundary | Batched policy reference |
| --- | ---: | ---: |
| Agreed economic updates | 10 | 2 |
| Independently enforceable before publication | 0 | 2 settled in batch |
| On-chain settlement State transitions | 1 | 1 |
| Final recovery transactions | 1 | 4 beneficiary recoveries plus retirement |
| Settlement VM cycles | 4,925,416 | 19,825,564 for two-trade batch |
| Final recovery VM cycles | 608,178 | Existing recovery path per claim |
| Final exit bytes | 1,406 | Existing child/beneficiary geometry |
| Coordination | Both bilateral participants sign every update | Owners sign each batch |
| Operator dependency | None after a published state, latest-state availability required before publication | None after batch settlement |
| Stale-state protection | Absent | State consumed atomically by batch |

The off-chain domain performs no on-chain transition for the ten signed updates. Its one settlement transition is a real CKB-VM transaction. The zero independently enforceable unpublished updates and stale-state recovery result are the principal measurements.

## Research references

- [Nervos CKB Cell Model](https://docs.nervos.org/docs/basics/concepts/cell-model/) describes immutable Cells and one-time consumption.
- [CKB RFC 0002](https://nervosnetwork.github.io/rfcs/rfcs/0002-ckb/0002-ckb.html) describes Cells, atomic state transitions and transaction settlement.
- [Counterfactual: Generalized State Channels](https://www.bgp4.com/wp-content/uploads/2019/05/statechannels.pdf) describes off-chain state evolution with on-chain dispute and settlement.
- [eltoo](https://blockstream.com/eltoo.pdf) describes latest-state replacement and the need for a mechanism that invalidates older states.
- [Efficient Factories for Lightning Channels](https://raw.githubusercontent.com/JohnLaw2/ln-efficient-factories/main/efficientfactories10.pdf) analyzes amortized on-chain factory operations.
- [Perun: Virtual Payment Hubs over Cryptocurrencies](https://eprint.iacr.org/2017/635.pdf) analyzes off-chain state and recovery assumptions.
