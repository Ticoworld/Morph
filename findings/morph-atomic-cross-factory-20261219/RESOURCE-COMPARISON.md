# Resource comparison

| Operation | Bytes | VM cycles | Evidence |
| --- | ---: | ---: | --- |
| Factory A root funding | 1,958 | 4,891,222 in recorded focused run | VM trace |
| Factory B root funding | 1,958 | 4,907,348 in recorded focused run | VM trace |
| Atomic exchange | 4,642 | 38,626,050 | Both Factory groups and both Vault locks execute |
| Factory A post-exchange governance | transaction not separately logged | 7,163,160 | Three-member roster |
| Factory B post-exchange governance | transaction not separately logged | 7,186,396 | Three-member roster |
| Bob recovery from Factory A | 2,252 | 2,762,099 | Shared registry recovery witness |
| Alice recovery from Factory B | 2,252 | 2,701,402 | Shared registry recovery witness |
| Factory A unrelated recovery | 2,252 | 2,700,669 | Original beneficiary retained |
| Factory B unrelated recovery | 2,252 | 2,696,320 | Original beneficiary retained |
| Factory A terminal retirement | measured in VM | 8,165,286 | Two-roster retirement and child exits |
| Factory B terminal retirement | measured in VM | 8,165,393 | Two-roster retirement and child exits |
| Separate claim-cell baseline | separately funded | prior retirement 8,152,908 / 8,174,898 | Independent backing comparison |

The exchange transaction adds both registry snapshots, both manifests, six governance signatures and two owner signatures. The two Vault capacities remain 650 CKB and 750 CKB of accounted business and reserve backing. State carriers use the synthetic 100,000,000,000-shannon `CELL_CAPACITY`, which is 1,000 CKB. Fee inputs are separate and add 10,000 shannons where constructed. No capital-savings claim is made from occupied-capacity geometry.

The terminal child arrangement assigns two 200 CKB member exits for each Factory. Those allocations recover the remaining 400 CKB reserve per Factory after all 600 CKB of beneficiary claims have settled.

The exchange, governance, recovery and retirement cycle figures are measured from one local focused run and may vary with the pinned VM build. Production node fee economics, chain contention and formal verification remain unmeasured.
