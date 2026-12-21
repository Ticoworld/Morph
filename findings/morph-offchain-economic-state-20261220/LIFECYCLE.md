# Executed boundary evidence

Fixture: `multi_asset_offchain_economic_state_ten_signed_updates_requires_single_onchain_settlement_and_lacks_stale_rejection`

1. Create and activate a synthetic bilateral economic domain.
2. Produce ten sequential settlement states, numbered 3 through 12, with both participant signatures and changing economic allocations.
3. Verify that the current live State rejects final recovery using the unpublished state 12.
4. Verify that the older live state remains recoverable before state 12 is published.
5. Publish state 12 with one on-chain State transition.
6. Recover the final allocation through the existing CKB-VM finalisation path.

Recorded output:

```text
offchain_economic_states agreed_updates=10
enforceable_before_publish=0
stale_state_recovery=PASS
onchain_settlement_transactions=1
settlement_cycles=4925416
final_recovery_cycles=608178
final_exit_bytes=1406
```

This is the strongest demonstrated result for off-chain economic state. It reduces ten signed economic updates to one later State publication transaction. It does not reject a stale signed state before a newer state is published.
