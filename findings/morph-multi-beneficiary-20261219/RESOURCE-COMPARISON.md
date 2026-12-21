# Normalized resource comparison

All measurements are local CKB-VM verification measurements from synthetic fixtures. A blank cycle value means the fixture did not emit a cycle count for that transaction.

| Profile or operation | Transaction bytes | VM cycles | Notes |
| --- | ---: | ---: | --- |
| Three-claim root funding | 1,958 | 4,928,817 | Includes one plain CKB Vault and three registry records |
| Three-claim activation | not emitted by lifecycle log | 276,297 | State activation |
| Three-claim child publication | not emitted by lifecycle log | 4,815,322 | Child publication in the builder trace |
| Three-claim beneficiary recovery, each of three recoveries | 2,252 | not emitted | Full bounded old/new registry images are carried in each witness |
| Three-claim retained materialisation | 4,355 | not emitted | Retained Factory plus reserve child |
| Three-claim final retirement | not emitted | 8,203,955 | Fully settled registry and 200 CKB retained reserve |
| Single shared-Vault recovery at `db92202` | 1,621 | not emitted | Single ownership-root transition |
| Single shared-Vault terminal retirement at `db92202` | not emitted | 8,239,425 | Existing shared-root fixture |
| Retained single-claim final retirement at `db92202` | not emitted | 8,216,986 | Existing retained-floor fixture |
| Ordinary child materialisation baseline | 3,514 | 8,177,770 | Prior child-materialisation finding |
| Independent claim-cell Factory retirement, beneficiary first | not emitted | 8,152,908 | Separate 500 CKB claim cell |
| Independent claim-cell Factory retirement, member first | not emitted | 8,174,898 | Separate 500 CKB claim cell |

The three-claim recovery is 631 bytes larger than the single-claim registry-root recovery in the recorded fixtures. This is a measurement of the bounded witness encoding. It is not a claim that three claims reduce capital or occupied capacity.

## Beneficiary count behavior

| Beneficiary count | Evidence status | Resource conclusion |
| ---: | --- | --- |
| 1 | Demonstrated by the single shared-root fixture | 1,621-byte recovery witness in the prior checkpoint |
| 2 | Not separately measured | The bounded registry code supports up to three records, but no two-record VM row is claimed |
| 3 | Demonstrated here | 2,252-byte recovery witness and 4,355-byte retained materialisation |
| More than 3 | Unsupported by this profile | Requires a new bound or sparse Merkle representation |

## Capacity and funding

The economic total is 900 CKB. The State carrier floor is 1,000 CKB per State cell under the synthetic `CELL_CAPACITY` constant. Child carrier contributions and fee cells are additional transaction geometry. Occupied capacity is checked by the scripts for each payout and Vault output, but this experiment does not measure a production node's occupied-capacity minimum or fee market cost. No capital-saving claim is made from the registry representation.

