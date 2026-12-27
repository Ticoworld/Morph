# Qualification and reproduction

The baseline was rebuilt independently at the start of this branch. `b36b437` passed its focused test and all 148 contract tests. The original test checks the actual live-cell map at both original Vault OutPoints, with the same contents and unchanged State binding. The follow-up rebuild passed both lifecycle tests and all 149 contract tests. It adds roster updates, extends each exchange to terminal retirement and includes a distinct unequal-CKB case.

| Capability | Qualification |
| --- | --- |
| Independent owners and ordinary governance | VM. Each of two Factories funds two external claims. The existing exact roster State-update path advances the governance root before exchange and after an independent withdrawal. Membership and claim commitments are preserved. |
| Same-Vault atomic exchange | VM. Both State inputs are consumed in one transaction. Both original Vaults remain live and the same bindings, backing and unrelated records survive. Missing signature and missing leg fail. |
| Reuse or withdraw | VM. The new holders re-exchange in a separate continuation. Main lifecycle withdraws both traded claims independently, rebinds, updates governance, then pays both unrelated claims. |
| Retirement | VM. Zero business/liability and roster-signed exact exits. Earlier tests reject premature, unsigned, wrong-roster and redirected exits. |
| Unequal amount | Separate VM case. A transfers 100 CKB and B transfers 125 CKB. B begins with 375 CKB backing in that case. Both leg amounts and backing are conserved locally. No pricing or equal-value rule is applied. |
| Partial ownership transfer and multiple asset identities | Proposed only. The reference transfers the entire unpaid record and requires one plain CKB Vault per Factory. A partial beneficiary withdrawal is a distinct operation. |
| Portable exchange and data retention | VM and synthetic disk round-trip of both approval files, then exchange with a replacement fee input. No owner key is needed at submission. Existing-profile restart and exact-body dependency failure have separate fixtures. |
| Renewal, delivery and reorgs | The portable payout fixture exercises prior roster-authorized renewal. No proof of arbitrary replacement, current-branch network relay, crash-safe delivery, or cross-journal reorg re-adoption. |
| Core compatibility | Legacy tests run alongside the opt-in profile. Integration with upstream's current FX, off-chain certificate journal, child materialisation or succession is open. |

## Accounting and measurements

In both cases A starts with 250 CKB business backing, of which 100 goes to Bob and 150 to the unrelated beneficiary. B starts with 350 CKB or 375 CKB. Alice withdraws 100 or 125 CKB and the unrelated beneficiary withdraws 250 CKB. Each Factory has 400 CKB reserve and a 1,000 CKB State carrier. Those balances survive exchange, both withdrawals and rebinding. The terminal body returns 200 CKB to each of two approved reserve destinations and returns the carrier separately. Synthetic funding and activation cost 40,000 shannons total, the primary exchange costs 10,000, and each terminal exit costs 10,000. The alternate continuation costs another 10,000 on its own branch. Governance, rebinding and withdrawal have zero fee delta in the fixture.

| Primary exchange | Serialized transaction bytes | CKB-VM cycles | Fee in shannons |
| --- | ---: | ---: | ---: |
| 100 for 100 CKB | 3,637 | 10,472,735 | 10,000 |
| 100 for 125 CKB | 3,637 | 10,386,157 | 10,000 |

These are one synthetic run's serialized sizes and measured cycles. They exclude funding, later exits and network confirmation costs. Transaction hashes and cycle counts can vary with fixture inputs. They should not be treated as directly comparable to upstream's committed block measurements.

## Run from the review branch

```bash
CARGO_NET_OFFLINE=true bash scripts/build-contracts.sh
cargo test --locked --offline -p morph-core --test contract_scripts \
  factory_state_only_exchange -- --ignored --test-threads=1 --nocapture
cargo test --locked --offline -p morph-core --test contract_scripts \
  -- --ignored --test-threads=1
```

Use Linux or WSL with the pinned Rust toolchain and RISC-V target. The offline command assumes dependencies are cached. The suite uses only local synthetic keys and cells and does not contact a node. The two focused fixture names are `factory_state_only_exchange_keeps_vault_outpoints_and_rights_usable` and `factory_state_only_exchange_unequal_ckb_and_terminal_lifecycle`.
