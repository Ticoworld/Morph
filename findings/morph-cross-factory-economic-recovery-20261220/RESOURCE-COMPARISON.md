# Resource comparison

| Operation | Factory A | Factory B |
| --- | ---: | ---: |
| Root funding bytes | 1,958 | 1,958 |
| Economic State selection | Existing dispute geometry | Existing dispute geometry |
| Exchanged beneficiary recovery bytes | Existing 2,252-byte recovery profile | Existing 2,252-byte recovery profile |
| Recovery VM cycles | 2,732,291 | 2,699,469 |
| Synthetic backing | 25 CKB | 35 CKB |
| Governance signatures per economic vote | 0 | 0 |
| Owner vote signatures | 2 | 2 |
| Challenge delay | 48 relative blocks | 48 relative blocks |

The domains perform independent State transitions and recovery transactions. The measurements do not represent an atomic cross-Factory commit or production throughput.

## Research references

- [Nervos CKB Cell Model](https://docs.nervos.org/docs/basics/concepts/cell-model/)
- [Nervos RFC 0002](https://nervosnetwork.github.io/rfcs/rfcs/0002-ckb/0002-ckb.html)
- [Counterfactual: Generalized State Channels](https://www.bgp4.com/wp-content/uploads/2019/05/statechannels.pdf)
- [eltoo](https://blockstream.com/eltoo.pdf)
