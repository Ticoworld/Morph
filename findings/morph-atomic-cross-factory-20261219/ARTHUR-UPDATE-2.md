# Draft research update for Arthur Zhang

**Status**

The cooperative shared-custody exchange experiment is complete within its tested scope. Checkpoint `cdb684be8a7c4d29c2601a1d111865e1bdda098e` is frozen locally as the cooperative exchange reference. This draft is for review and has not been sent or published.

| Milestone | Result |
| --- | --- |
| Independent financial ownership | Demonstrated |
| Multiple beneficiaries | Demonstrated |
| Atomic cross-Factory exchange | Demonstrated |
| Post-exchange governance | Demonstrated for both three-member rosters |
| Independent beneficiary recovery | Demonstrated for exchanged and unrelated beneficiaries |
| Terminal retirement | Demonstrated for both Factories |
| Owner-authorized trading | New research objective |
| Formal verification | Pending |

**Executed lifecycle**

Two independently governed Factories carried 1,400 CKB of synthetic economic backing. Factory A held 400 CKB of reserve plus Alice's 100 CKB claim and an unrelated 150 CKB claim. Factory B held 400 CKB of reserve plus Bob's 100 CKB claim and an unrelated 250 CKB claim.

A single CKB-VM transaction exchanged Alice's and Bob's claim ownership without changing Factory membership or moving the underlying Vault backing. Both Factories then reactivated, completed ordinary governance updates, settled the exchanged claims independently, settled their unrelated claims independently and retired through canonical child arrangements. Each remaining 400 CKB reserve was released as two independently recoverable 200 CKB member exits.

The recorded focused execution measured 4,642 bytes and 38,626,050 VM cycles for the exchange. Beneficiary recovery transactions were 2,252 bytes each. Terminal retirement measured 8,165,286 cycles for Factory A and 8,165,393 cycles for Factory B. The full local contract regression passed 129 tests.

**Architectural conclusion**

The experiment separates economic ownership from Factory membership while preserving shared custody, exact claim backing, independent recovery and cooperative retirement. The qualified exchange requires both Factory rosters and both current claim owners to authorize the exact transition.

Owner-authorized trading is a separate architectural question. The current State commits a claim registry but has no policy root that binds transferable claim classes, nonce and expiry rules, counterparty domains or policy continuity across governance, recovery, materialisation, succession, dispute and retirement. Replacing the eight governance signatures with two owner signatures therefore remains unqualified. The next branch will investigate an opt-in policy commitment and test whether it can reduce coordination without weakening recovery or custody guarantees.

**Evidence and limits**

The implementation, fixture, accounting and measurements are preserved in the local source archive `Morph-OwnerAuthorized-cdb684b-review.tar.gz` with checksum `4ad2d109add1f5d7fcdd592634897336d06550d9cf426c96a6a7fc73dfb6d6ee`. Reproduction uses `scripts/build-contracts.sh` followed by the focused fixture and `make contract-tests`.

The evidence is bounded local CKB-VM execution with synthetic keys and assets. It is not a formal proof, production qualification or independent reproduction. No upstream publication, deployment or real funds are involved.
