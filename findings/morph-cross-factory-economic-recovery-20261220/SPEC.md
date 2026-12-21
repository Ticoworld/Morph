# Correctness and assumptions

## Demonstrated

- Both Factories retain independent governance rosters.
- Each domain rejects a stale economic vote after a newer vote is live.
- Each domain enforces its own challenge delay and selected State.
- The exchanged ownership mapping is inverse and consistent across the two selected registries.
- Each exchanged beneficiary recovers the correct claim independently.
- Unrelated records remain in both registries during the tested recoveries.

## Assumptions

The two domains are constructed with compatible owner mappings by the test fixture. A participant or monitor must submit the newest signed state before each challenge delay closes. The two selections are separate transactions. Network progress and state evidence availability are required.

## Unresolved atomicity

No cross-Factory witness currently proves that both domains selected the same exchange terms in one atomic settlement. A future design needs a shared exchange commitment or two-domain settlement witness that prevents one side from finalizing incompatible terms.
