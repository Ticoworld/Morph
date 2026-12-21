# Executed lifecycle evidence

Fixture: `factory_economic_dispute_selects_latest_owner_state_with_shared_vault_backing`

1. Initialize a dispute-enabled Factory with an economic owner authorization commitment and two external claims.
2. Root and activate the Factory in local CKB-VM.
3. Publish an older economic State vote signed by the economic owners.
4. Publish a newer vote with a changed economic registry root and State root.
5. Attempt to replay the older vote against the newer live State. VM rejects it.
6. Select the newer vote after the configured relative challenge delay.
7. Recover the first exchanged beneficiary claim from the selected registry and rebind the State.
8. Recover the second beneficiary claim from the rebound State and the remaining shared Vault.

Recorded output:

```text
economic_dispute latest_vote=PASS stale_vote=REJECT selected=PASS
first_recovery=PASS first_recovery_cycles=2688487
second_recovery=PASS second_recovery_cycles=2748440
shared_vault_backing=25_CKB
```

The two beneficiaries recover the correct 10 CKB and 15 CKB entitlements from the selected economic registry. The Factory Vault remains the backing source throughout the State and recovery transitions.
