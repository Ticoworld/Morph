# Resource comparison

| Operation | Cooperative reference | Policy profile | Observation |
| --- | ---: | ---: | --- |
| Atomic exchange bytes | 4,642 | 4,642 | Fixed witness geometry is retained for bounded comparison |
| Exchange governance signatures | 6 | 0 | Policy profile uses owner authorization after enrollment |
| Exchange owner signatures | 2 | 2 | Both current owners sign the exact transition |
| Exchange VM cycles | 38,626,050 | 10,539,434 | Measured focused runs |
| Beneficiary recovery bytes | 2,252 | 2,252 | Existing recovery path reused |
| Terminal retirement | 8,165,286 / 8,165,393 | 8,144,968 / 8,162,058 | Factory A / Factory B focused runs |
| Economic backing | 1,400 CKB | 1,400 CKB | No capital moved between Vaults |
| State carrier floor | 1,000 CKB synthetic capacity | 1,000 CKB synthetic capacity | Separate from economic backing |

The policy frame retains fixed padding so the initial experiment compares authorization and VM work without changing the wire-size envelope. A compact production encoding could reduce bytes, but that is not measured here. Occupied capacity and fee inputs remain separate from economic backing. No capital-savings claim is made from the exchange.

The policy profile adds an authenticated 64-byte policy-term image to the witness and requires the 32-byte policy commitment in each State. It removes six repeated governance signatures from the exchange authorization. Governance is still required for initialization, ordinary State updates, policy administration and retirement.
