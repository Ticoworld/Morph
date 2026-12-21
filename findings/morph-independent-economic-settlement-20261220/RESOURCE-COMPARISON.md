# Resource comparison

| Metric | Single policy exchange | Two-trade batch | Normalized observation |
| --- | ---: | ---: | --- |
| Completed trades | 1 | 2 | Batch carries two unequal claim exchanges |
| Exchange State transactions | 1 | 1 | Two trades share one State transition |
| Exchange bytes | 4,642 | 4,962 | Batch is 53.4% of two single envelopes |
| Exchange VM cycles | 10,504,716 | 19,825,564 | Batch is 94.4% of two single focused runs |
| Exchange owner signatures | 2 | 4 | Two signatures per trade |
| Exchange governance signatures | 0 | 0 | Policy authorization remains owner-only |
| Post-exchange governance signatures | 6 | 6 | Factory administration remains unchanged |
| Beneficiary recovery bytes | 2,252 each | 2,252 each | Existing recovery path reused |
| Economic backing | 1,400 CKB | 1,400 CKB | No Vault capital moved |
| State carrier floor | 1,000 CKB per synthetic carrier | 1,000 CKB per synthetic carrier | Separate from economic backing |

The batch saves one State transition for two trades and amortizes the fixed transaction envelope. It does not remove owner coordination, reduce recovery evidence, or create an off-chain finality guarantee. Occupied capacity is checked by the VM. A production fee market and network throughput were not measured.

## Research references

- CKB Cell Model and one-consumption state updates are described in the [official Cell Model documentation](https://docs.nervos.org/docs/basics/concepts/cell-model/) and [CKB RFC 0002](https://nervosnetwork.github.io/rfcs/rfcs/0002-ckb/0002-ckb.html).
- Channel factories amortize on-chain setup and closure across multiple channels in [Efficient Factories for Lightning Channels](https://raw.githubusercontent.com/JohnLaw2/ln-efficient-factories/main/efficientfactories10.pdf).
- Generalized state channels describe off-chain state evolution backed by on-chain dispute and settlement in [Counterfactual: Generalized State Channels](https://www.bgp4.com/wp-content/uploads/2019/05/statechannels.pdf).
- Latest-state replacement and dispute assumptions are discussed by [eltoo: A Simplified Update Mechanism for Lightning](https://blockstream.com/eltoo.pdf).
- Multi-party off-chain payment networks and recovery assumptions are treated in [Perun: Virtual Payment Hubs over Cryptocurrencies](https://eprint.iacr.org/2017/635.pdf).
