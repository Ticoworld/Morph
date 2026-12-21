# Correctness specification

A dispute-domain state is authoritative only when its sequence number increases, its challenge policy is fixed by the opt-in profile, its authenticated registry root and outstanding aggregate match the registry witness, and its custody binding names the Factory identity, Vault type hash and complete Vault outpoint set.

The Factory State remains Open and continues ordinary governance. A domain settlement cannot alter Factory membership, Factory content roots or unrelated domain roots.

A beneficiary recovery must prove the selected domain state, the settled registry transition, the matching Factory/Vault identity and the exact Vault input. The Vault authority must enforce that the output backing equals the old backing minus the settled amount and that no other asset or reserve lane changes.

A domain retirement requires all domain claims settled or an authenticated successor domain that carries the remaining registry and backing. Factory retirement and domain retirement are separate operations.

Monitoring, evidence availability, transaction inclusion and fee availability remain assumptions. The design requires formal verification of domain/Factory authority separation, replay resistance, conservation and successor handoff.
