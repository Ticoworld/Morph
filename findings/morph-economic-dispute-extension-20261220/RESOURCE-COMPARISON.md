# Resource comparison

| Operation | Existing Factory dispute | Economic dispute extension |
| --- | --- | --- |
| Vote authorization | Factory participant signatures | Economic owner signatures |
| State contention | One live State consumed per vote | One live State consumed per vote |
| Stale vote handling | Existing monotonic update rules | Existing rules with economic owner branch |
| Challenge delay | Existing relative delay | Existing relative delay |
| Shared Vault backing | Authenticated Vault dependencies | Same authenticated Vault dependencies |
| Selected-state recovery | Existing Factory paths | Registry bridge pending |

The extension changes authorization for the economic vote branch and reuses the existing dispute geometry. It does not reduce the number of on-chain vote State transitions. Its purpose is latest-state authority and stale-state rejection.

## Research references

- [Nervos CKB Cell Model](https://docs.nervos.org/docs/basics/concepts/cell-model/)
- [Nervos RFC 0002](https://nervosnetwork.github.io/rfcs/rfcs/0002-ckb/0002-ckb.html)
- [Counterfactual: Generalized State Channels](https://www.bgp4.com/wp-content/uploads/2019/05/statechannels.pdf)
- [eltoo](https://blockstream.com/eltoo.pdf)
- [Efficient Factories for Lightning Channels](https://raw.githubusercontent.com/JohnLaw2/ln-efficient-factories/main/efficientfactories10.pdf)
