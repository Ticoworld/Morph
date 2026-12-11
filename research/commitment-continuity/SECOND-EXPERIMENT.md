# Replacing backing and pooling Factory rights

This extends the segregated-collateral reference at `4cc56e2`; the reference files are unchanged. `substitution.py` contains two idealized single-ledger models with the same agreement and two independent Factory rosters. `test_substitution.py` exercises both. They are semantic prototypes, not consensus-enforced Morph capabilities, scripts, transaction builders, or a security proof.

## Result

Both models preserve the exact identity, beneficiary, payout, asset, amount, maturity and pre-agreed allowed Factory set. A starts with 100 TKN and B with 70. A establishes Bea's 40 TKN entitlement after modeled beneficiary consent and unanimous A authorization. A and B then authorize the same modeled atomic transition. Afterward A has 100 TKN free and B has 30 free with 40 committed to Bea. Bea can claim exactly 40 at maturity without either Factory's cooperation. Recovery and transfer compete for the same current version, so at most one can win under the ideal ledger's atomicity. A separate 30 TKN liability and two synthetic asset types exercise shared backing and conservation.

* **Collateral substitution:** A's 40 is released to A, B contributes 40 to the dedicated obligation escrow, and the right moves to B in one state transition. Fungible units are accounted for by distinct debits and credits, not tracked as identifiable coins; an actual transaction must bind the consumed and recreated cells. The escrow remains segregated throughout each committed ledger state, but its funding source changes.
* **Pooled rights:** the two Factories retain their physical pool balances, while A's 40 reservation is removed and B's 40 reservation is created atomically. Thus the backing changes without a dedicated collateral cell per obligation. Every live right is fully reserved against its Factory and exact asset; spendable balance excludes all outstanding rights. Beneficiary recovery reduces both pooled holdings and that liability. The abstract right dictionary represents a complete, trusted liability registry; it does not demonstrate an implementable root proof or enforcement of non-omission.

The model checks all transfer conditions before mutation and conserves each asset across Factory holdings, escrow and payouts. Both modes reject underfunding, altered terms or asset, missing roster authorization, stale Factory revisions, stale right versions, disallowed counterparties and replay. Both also check recovery races and repeated handoffs. Pooled tests exercise two claims recovering in either order, and prevent Factory members from spending reserved funds. All signatures, atomicity, complete liability data, unique identity, canonical time and live-state lookup are ideal primitives. Python assertions are model guards; run normally, never with `-O`.

## Consent and accounting

The beneficiary explicitly agrees to the immutable terms at establishment in the model. Those terms include the allowed Factory set. A funding change requires both Factory rosters, but does not require a fresh beneficiary signature when the destination was already allowed. A destination outside that set is rejected; an agreement requiring fresh approval would need an additional explicit authorization mechanism, not silently altered terms. The model does not implement signatures, evidence of informed consent or counterparty credit-risk rules.

`measure.py` executes a two-obligation scenario of 40 and 30 TKN, both moved A to B. Both models report 170 total TKN, A free 100, B free 0, and B committed 70. The escrow model has two dedicated escrow records; the pool model has zero and two rights records. Both reserve 100% of liabilities: **pooling here reduces the number of collateral containers, not the 70 TKN funding requirement**. Both require B to have 70 available before the relevant transitions, with A's backing released atomically. There is no claim that partial reserves or overcommitment preserve the same unconditional recovery guarantee.

The record counts are model counts, not measured CKB cells. For a hypothetical mapping with one extra dedicated obligation vault per liability and an incremental occupied-capacity cost `c`, two obligations cost `2c` more than an already-existing pooled vault, ignoring common State, proof data, fees and any additional capacity or cells needed by the pool. Neither `c` nor the actual output shape is measured: CKB occupied capacity depends on concrete scripts and data, and an independent child may need both State and vault outputs. Do not treat this formula as a chain fee or deployment estimate. Real capital efficiency must include occupied capacity, reserve and carrier floors, external fee liquidity, proof size and the amount that remains recoverable after all possible exit orders.

## Comparison

| Design | Where the backing sits after change | Coordination and recovery | Trade-off |
| --- | --- | --- | --- |
| Reference at `4cc56e2` | Original segregated 40; B administers it | Both rosters to change controller; beneficiary recovers from independent object | Simple isolation; no funding substitution |
| Atomic substitution | B supplies equivalent 40 to independent escrow; A's 40 is released | Both rosters and a single atomic transaction; beneficiary recovery on the new live object | Funding responsibility moves; dedicated custody and live-object discovery remain |
| Pooled rights | 40 reserved in B's shared custody; A's reservation released | Both rosters to move; beneficiary must obtain a current proof and executable unilateral pooled exit | No dedicated collateral container per right; harder solvency, availability and exit guarantees |
| Independent child materialisation | Funds in the child's own custody, governed by child authority | Parent authorizes materialisation; child parties need existing recovery data and activation | Child can survive parent changes, but materialisation alone neither moves its funding to B nor proves continuity of an arbitrary pre-existing agreement |

The reference's pooled-versus-dedicated records are conceptual accounting. B's live economic responsibility differs from the reference: its previously free capital is now encumbered and pays Bea on recovery. This distinction is observable in free balances and is not merely a controller label.

## Implementation boundary and extensions

For a CKB design, both Factories' existing input scripts must explicitly permit the shared exact transaction; a new output cannot authorize a legacy input. Signatures must bind network, operation domain, current State and vault outpoints, exact outputs, terms, asset Type, amounts, fees and both Factory revisions. A unique obligation origin and single live successor are needed to prevent replay and duplicate issuance. The substitution path must verify B's actual funding, A's exact release, full token and capacity conservation, occupied floors and an executable beneficiary-only recovery path. A fungible-token balance in this model is not a substitute for actual cell and script verification.

The pooled alternative additionally needs an authenticated complete liability root, non-duplication and per-asset sum proofs, safe root updates, proof refresh and data availability. Aggregate solvency alone is insufficient: every allowed sequence of unilateral exits must remain constructible under actual occupied-capacity floors, asset-specific rules and transaction bounds. Recovery proof delivery, fees, State contention, adjudication interaction and stale snapshots require real protocols. Root replacement cannot depend on an unavailable roster delivering the only recovery data. The current model assumes these problems away and does not prove that Morph's existing reduced rights predicates support this cross-Factory move or third-party recovery.

Reorgs, finality, timed transaction races, real cryptography, token behavior, fee exhaustion, capacity, concurrent execution, private data delivery and cross-chain atomicity remain untested. A and B can refuse a new transfer; maturity recovery is the modeled fallback, not transfer liveness. Splits and merges could atomically reassign sets of distinct fully backed rights if all affected Factories accept and all individual exits remain valid; batching, indivisible-right splitting and bounded transaction size are not modeled. A practical next experiment should implement one bounded script and real CKB-VM transaction pair, with adversarial proof and capacity cases, before asserting consensus enforceability.

## Reproduction

Run from repository root:

```
python -B -m unittest discover -s research/commitment-continuity -v
python -B research/commitment-continuity/measure.py
```

On Python 3.13.14, all 14 tests passed: six preserved reference tests and eight substitution/pool tests. The measurements above are the emitted synthetic accounting, not VM cycle, byte, occupied-capacity or fee measurements.
