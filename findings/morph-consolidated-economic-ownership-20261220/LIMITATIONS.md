# Limitations and review requirements

- The evidence is bounded CKB-VM execution, not formal verification or production qualification.
- The current transfer witness authenticates the current owner's authorization. A production policy would need an explicit recipient-acceptance rule if required by the application.
- The latest retained-Factory fixture reports the 48-block monitoring parameter but does not execute the complete challenge lifecycle. That lifecycle is qualified by earlier dispute fixtures. Timely transaction inclusion remains a recovery assumption.
- The latest fixture uses an `always_success` synthetic lock for the economic-domain cell. Standalone domain-lock security is unqualified. Participants must retain the economic registry and recovery evidence. The protocol cannot recover information that no participant submits.
- Capacity, carrier and fee measurements are fixture-specific. They do not establish network throughput or capital savings.
- The lifecycle uses one plain CKB asset and two claims. Multi-asset, concurrent-domain and cross-Factory post-dispute transfer remain future review topics.
- Independent reproduction and formal verification remain required before any deployment or external publication.
