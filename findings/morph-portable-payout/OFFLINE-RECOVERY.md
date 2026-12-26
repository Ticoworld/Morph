# Recovery with an owner and both Factory rosters offline

The portable profile at `2924a8a` already authorizes an atomic payout against compatible live pairs using the two stored owner approvals. Canonical rebinding requires no signature. Unrelated beneficiaries can withdraw using their own keys. Terminal release of member reserves was the missing lifecycle step.

## Offline cases

| Starting point | Who authorizes the path |
| --- | --- |
| The original bound pairs are live and the planned fee cell was spent | Alice and Bob authorize the agreement while online. After Bob and both Factory rosters go offline, Alice supplies a different fee input and relays the same agreement. |
| B's State, Vault and planned fee input are spent by a compatible renewal | B's full roster signed the exact renewal while available. Alice relays that prior authorization after the outage. The renewal consumes the bound pair and preserves the allocation, registry, sequence, reserve, Vault lock and amounts. Unsigned activation checks the same-transaction Vault, manifest, script identity and new physical binding. The owner agreement still matches. |
| A required State or Vault is absent and there is no compatible live pair | Input resolution stops before VM verification. The agreement cannot create a successor. The renewal path needs the full roster's exact approval, obtained in advance or once the roster is available. An arbitrary lookalike Vault cannot satisfy the live binding. |

Each successful offline run pays Bob from A and Alice from B atomically, with no further signature from either trading owner or either roster. The two unrelated beneficiaries each sign their own local withdrawal. A retained governance signature in the second case is a prior authorization. A roster that never approved a replacement contributes no such authority.

## Terminal reserve exit

The new retirement witness is accepted only by the opt-in profile. It consumes the bound State and Vault and an external fee input. The verifier checks the canonical registry against its State commitment and requires zero outstanding claims and zero business capacity. It requires the full committed roster's signatures over the exact exit transaction in a dedicated domain. Terminal outputs are plain CKB and account for the entire reserve and State carrier separately from fee change. The roster selects the exact recipient locks and amounts in the signed body.

The new witness is implemented in the new contract build. A cell pinned to an older immutable contract does not gain the new exit path. This work includes no migration.

The fixture rejects an attempted exit with outstanding claims even with the full roster's approval. It rejects a missing approval while the rosters are offline, approval from the other roster and changed payout outputs. After both rosters return, exact approved exits succeed without Bob's signature. An already signed exact exit could be relayed by anyone while its inputs remain live. The fixture demonstrates eventual reauthorization, with no claim that future exits can be pre-signed across arbitrary input changes.

An unsigned reserve release would require a different design, such as a payout policy irreversibly committed during funding. Here the existing governance choice of recipients is retained and no unsigned release is enabled.

## Accounting and assumptions

| Factory | Business allocation | Trading payout | Unrelated withdrawal | Member reserve exit |
| --- | ---: | ---: | ---: | ---: |
| A | 25,000,000,000 shannons | 10,000,000,000 to Bob | 15,000,000,000 | 40,000,000,000 split equally |
| B | 35,000,000,000 shannons | 10,000,000,000 to Alice | 25,000,000,000 | 40,000,000,000 split equally |

Each exit separately returns the 100,000,000,000-shannon synthetic State carrier to a roster-approved lock. Each fixture branch uses 40,000 shannons for funding and initial activation. The independent fee spend or B renewal uses 10,000 shannons. Atomic payout uses another 10,000 and the two exits use 20,000. Rebindings and unrelated withdrawals have zero fee delta. No fee reduces backing, reserve or State carrier.

The relay must retain the full owner agreement, any prior renewal it intends to relay and the required registry and manifest bytes. It must resolve canonical cells and code dependencies and obtain independently authorized fees. There is no challenge timer in this Open-state profile. Monitoring needs to detect competing spends and ensure inclusion. These VM fixtures use synthetic keys, cells and locks. They do not qualify wallet relay, reorg handling or production availability.

## Reproduce

```bash
CARGO_NET_OFFLINE=true bash scripts/build-contracts.sh
cargo test --locked --offline -p morph-core --test contract_scripts \
  factory_portable_ -- --ignored --test-threads=1 --nocapture
cargo test --locked --offline -p morph-core --test contract_scripts \
  -- --ignored --test-threads=1
```
