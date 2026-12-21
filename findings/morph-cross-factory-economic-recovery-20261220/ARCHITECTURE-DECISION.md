# Architecture decision record

## Cross-Factory consistency rule

Factory A and Factory B publish independent economic State votes. The exchanged-owner mapping is consistent only when both selected registries contain the inverse owner records for the same claim identities. Each Factory authenticates its own State, policy, owner signatures, Vault dependencies and challenge delay. The cross-Factory equality is an application-level invariant checked by the fixture's matched registry construction.

## Recovery rule

Bob recovers the exchanged claim from Factory A's selected registry. Alice recovers the exchanged claim from Factory B's selected registry. Each recovery consumes only its own selected State and Vault. Unrelated registry records remain unchanged in both transactions.

## Limitation

The Factory Type verifies each domain independently. It does not yet carry a cross-Factory atomicity proof that forces both domains to select or settle together. If one Factory selects or settles while the other stalls, the current mechanism provides independent recovery but no single atomic cross-domain commit.

The 1,400 CKB two-Factory lifecycle, terminal retirement and broader economic accounting remain required before claiming complete cross-Factory settlement.
