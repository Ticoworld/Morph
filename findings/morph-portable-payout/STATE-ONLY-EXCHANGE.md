# Atomic rights exchange with unchanged Factory Vault OutPoints

The original cooperative exchange recreates both Vault cells, even though their balances stay the same. The published portable payout spends both Vaults and settles both claims immediately. This follow-up uses a separate witness under the experimental opt-in profile. It spends and recreates only the two Factory States and a fee cell. Both original Vaults are read as cell dependencies. They retain their exact OutPoints, locks and capacity.

Each Factory checks the same transaction and both owner approvals. The approvals commit to the ordered Factory identities, the economic and governance context, the allocation sequence, both before/after registries and both backing manifests. The transaction must match the current live Vault bindings. The sole permitted change per registry is the owner key and payout lock of one unpaid claim, with both destinations matching the other current owner. Claim identities, amounts, settled counters, balances, reserves and unrelated records stay fixed. Each output State advances its sequence. The upper layer can negotiate the exchange and collect and retain the two approvals. The Factory only validates and applies the agreed paired state transition.

The fixture starts with 250 CKB and 350 CKB of business backing and 400 CKB of reserve in each Vault. The exchange transfers two outstanding 100 CKB claims without a beneficiary payout. Both remaining claims of 150 CKB and 250 CKB remain backed. The exchange fee is 10,000 shannons from its own synthetic cell. A second exchange can use new approvals from the new owners. In the alternate continuation, Bob and Alice each independently sign a withdrawal from their newly owned local claim. Those later withdrawals spend the respective Vault and leave the unrelated backing and reserve intact.

The first exchange uses both retained approvals after replacing the planned fee input. It requires no further signature from the absent owner or Factory roster. A changed allocation, a missing custody pair, or missing authorization can prevent completion. After the exchange a beneficiary must sign their own later exact withdrawal. Relay while that beneficiary remains offline requires a usable pre-signed withdrawal or a separately qualified withdrawal authorization. Neither the older half-published path nor cells pinned to the old immutable contract gain this witness.

The test uses synthetic keys and fees and a local live-cell CKB-VM harness. It does not exercise durable approval delivery, network inclusion, reorgs or negotiation tooling. Its plain-CKB two-Factory shape is deliberately bounded.

```bash
CARGO_NET_OFFLINE=true bash scripts/build-contracts.sh
cargo test --locked --offline -p morph-core --test contract_scripts \
  factory_state_only_exchange -- --ignored --nocapture
cargo test --locked --offline -p morph-core --test contract_scripts \
  -- --ignored --test-threads=1
```
