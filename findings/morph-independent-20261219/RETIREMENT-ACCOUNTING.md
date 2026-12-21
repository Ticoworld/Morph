# Economic-rights Factory retirement accounting

Checkpoint `627416d` contains two isolated CKB-VM fixtures. Both use one plain CKB Vault, three Factory members, one bilateral child, synthetic keys and synthetic capacities. No token assets, cross-Factory exchange or real funds are involved.

## Common starting profile

| Item | Amount |
| --- | ---: |
| Factory members | 3 |
| Factory State carrier | 100,000,000 shannons |
| Factory Vault reserve | 40,000,000,000 shannons |
| Factory Vault business lane | 10,000,000,000 shannons |
| Factory Vault total | 50,000,000,000 shannons |
| External materialisation fee input | 200,010,000 shannons |
| External change after carrier funding | 100,000,000 shannons |

The original bilateral settlement assigns the business lane as 6,000,000,000 shannons to member A and 4,000,000,000 shannons to member B. Reserve is assigned as 20,000,000,000 shannons to each member.

## Beneficiary-first sequence

### Before recovery

| Holder or lane | Entitlement or backing |
| --- | ---: |
| External beneficiary | 0 shannons settled |
| Member A | 20,000,000,000 reserve + 6,000,000,000 business |
| Member B | 20,000,000,000 reserve + 4,000,000,000 business |
| Factory Vault | 40,000,000,000 reserve + 10,000,000,000 business |
| Factory State carrier | 100,000,000 |

### Beneficiary recovery

The `MORPHCR!` transaction consumes the reactivated Factory State and the 50,000,000,000-shannon Factory Vault. It produces the unchanged 100,000,000-shannon State carrier, a 40,000,000,000-shannon Factory Vault and a 10,000,000,000-shannon beneficiary output.

| Result | Amount |
| --- | ---: |
| External beneficiary settled | 10,000,000,000 business |
| Remaining Factory reserve | 40,000,000,000 |
| Remaining Factory business | 0 |
| Factory State carrier | 100,000,000 |
| Conservation | 50,000,000,000 input Vault = 40,000,000,000 remaining Vault + 10,000,000,000 beneficiary |

The beneficiary signature, lock hash, exact amount and old/new manifest commitments are checked. A changed signature and an altered-body replay are rejected.

### Cooperative retirement and final settlement

The terminal `MORPHRT!` marker binds the economic root to the 96-byte Factory Vault arguments. The `MORPHFM!` frame consumes the reduced Factory State and reduced Vault under complete Factory authorization.

| Transaction output | Amount |
| --- | ---: |
| Factory carrier refund | 100,000,000 |
| Child State carrier | 100,000,000 |
| Child Vault reserve | 40,000,000,000 |
| External change | 100,000,000 |
| External fee | 10,000 shannons |

The child settlement allocates 20,000,000,000 shannons of reserve to each member. The child finalisation produces member A's 20,000,000,000-shannon payout, member B's 20,000,000,000-shannon payout and the 100,000,000-shannon child carrier refund.

Final settled value is 10,000,000,000 shannons to the external beneficiary and 20,000,000,000 shannons to each member. No Factory reserve or business lane remains.

Measured CKB-VM evidence includes 3,590 bytes and approximately 8.1 million cycles for retirement, 1,688 bytes and 276,409 cycles for child activation, 1,853 bytes and approximately 4.9 million cycles for child publication, and 1,438 bytes and 608,459 cycles for child finalisation.

## Member-first sequence

### Before retirement

| Holder or lane | Entitlement or backing |
| --- | ---: |
| External beneficiary | 0 shannons |
| Member A | 20,000,000,000 reserve + 6,000,000,000 business |
| Member B | 20,000,000,000 reserve + 4,000,000,000 business |
| Factory Vault | 40,000,000,000 reserve + 10,000,000,000 business |
| Factory State carrier | 100,000,000 |

### Cooperative retirement

The terminal materialisation consumes the complete original Factory State and Vault. The output partition is the same carrier and fee geometry as above, with a 50,000,000,000-shannon child Vault.

| Child settlement output | Amount |
| --- | ---: |
| Member A reserve | 20,000,000,000 |
| Member A business | 6,000,000,000 |
| Member A total | 26,000,000,000 |
| Member B reserve | 20,000,000,000 |
| Member B business | 4,000,000,000 |
| Member B total | 24,000,000,000 |
| Child carrier refund | 100,000,000 |

Final settlement is 26,000,000,000 shannons to member A and 24,000,000,000 shannons to member B. The external beneficiary receives 0 because no independent claim was settled before retirement. Both members retain the bilateral private exit package and recover independently through child finalisation. An altered retirement body and altered economic-root marker are rejected.

## Outstanding beneficiary rights

The demonstrated guarantee covers a beneficiary claim that has already been settled. It does not establish independent enforceability for an outstanding claim during cooperative retirement.

`MORPHCR!` authenticates a beneficiary against the current Factory State, current Vault manifest, economic root, old/new manifest commitments and exact payout. The terminal retirement frame authenticates the current Factory manifest, the materialisation partition and all Factory member signatures. It does not carry a committed registry of beneficiary claims that are still outstanding.

A beneficiary entitlement that exists outside the current manifest could therefore be omitted from a member-approved child settlement. Once the Factory State and Vault are consumed, that beneficiary can no longer submit `MORPHCR!` against the spent Factory source. This is the precise unsupported case. The passing beneficiary-first fixture retires only after its single beneficiary claim has been paid and the reduced manifest is the retirement source.

A sound production design needs one of these enforced conditions.

- Require the retirement frame to prove that the committed outstanding-claims root is empty.
- Commit every claim leaf in Factory State. Each leaf should bind the beneficiary lock, beneficiary key, asset, amount, source Factory, nonce and settlement status. Retirement must carry a complete registry snapshot and route every nonzero leaf either to the beneficiary payout or to an independently claimable escrow cell.
- Advance the claim root atomically when a beneficiary recovers. Retirement must sign the latest claim root and reject any source whose registry is stale or incomplete.

Until that registry or an equivalent escrow path exists, cooperative retirement is safe only after all outstanding beneficiary claims have been settled and the current manifest contains the complete remaining backing.
