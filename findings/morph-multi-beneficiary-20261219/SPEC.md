# Multi-beneficiary shared-Vault specification

## Scope

This experiment extends the `db92202` shared-Vault ownership profile. It remains local, synthetic and research-only. The Factory has three governance signers and three external beneficiaries. The beneficiary records are part of Factory State ownership accounting. Beneficiaries are not Factory members and do not sign ordinary governance updates or terminal materialisation frames.

The target plain-CKB Vault carries 400 CKB of member reserve and 500 CKB of beneficiary claim backing. The three outstanding claims are 100 CKB, 150 CKB and 250 CKB. The Vault total is therefore 900 CKB. State carriers, occupied capacity and fees are tracked as separate transaction geometry and are not included in the 900 CKB economic total.

One CKB is 100,000,000 shannons. The synthetic claim amounts are 10,000,000,000, 15,000,000,000 and 25,000,000,000 shannons. The reserve is 40,000,000,000 shannons and the Vault business lane is 50,000,000,000 shannons.

## Correctness properties

A valid Factory State owns a canonical registry with these rules.

- Every record has a nonzero unique claim identifier, beneficiary lock hash, beneficiary public key, total amount and settled amount.
- Settled amount is never greater than total amount.
- Records are sorted by claim identifier and the registry count is bounded by the experimental profile.
- Outstanding liability is the sum of `total - settled` across records.
- The registry commitment and aggregate liability are carried in State and are included in ordinary State identity.
- A recovery may change exactly one record. It must increase that record's settled amount by exactly the payout, preserve every other field and record, preserve the economic root and reduce the Vault business lane by exactly the payout.
- The beneficiary signature covers the exact recovery transaction hash and the beneficiary output lock is the record's lock hash.
- A recovered record cannot be recovered again for the same amount. A fully settled record has no remaining independently recoverable amount.
- Ordinary governance continuation copies the registry commitment, aggregate liability and record count unchanged.
- Member materialisation may move only unencumbered reserve. The retained Factory State and Vault continue to carry every outstanding claim and sufficient claim backing.
- Terminal retirement requires zero aggregate outstanding liability. It also requires the existing complete Factory governance authorization and exact materialisation partition.

## Representation comparison

### Direct bounded claim slots

Direct slots make each claim visible in State and avoid a registry witness. They grow State linearly with the number of beneficiaries, duplicate lock and key material in every State and require a new State layout for every supported maximum. They give a simple local proof but poor growth and large ordinary governance transactions.

### Sparse Merkle registry

A sparse Merkle root keeps State compact and gives logarithmic recovery witnesses. It requires a fixed key space, canonical leaf encoding, proof direction rules, empty-subtree domains, root recomputation and a separate aggregate-liability commitment. A recovery proof can authenticate one leaf without carrying unrelated records, but the proof implementation and negative-case surface are substantially larger than the current experiment can qualify in one bounded lifecycle.

### Bounded authenticated registry

The bounded registry commits a canonical sorted collection and carries the aggregate liability beside the root. A recovery witness includes the complete old and new collection images. The runtime checks exact one-record mutation, sorted uniqueness, aggregate recomputation and Vault conservation. The witness is larger than a Merkle proof at three claims, but the correctness argument is direct and the State representation remains constant-size for the experimental bound.

### Decision

Use the bounded authenticated registry for the three-beneficiary experiment. It preserves the shared-Vault properties already demonstrated, makes unrelated-claim preservation directly checkable in CKB-VM and keeps the construction diagnostics tractable. Sparse Merkle migration remains the next representation study after this lifecycle passes.

## Lifecycle obligations

1. Root funding and activation create a State with all three records, a 900 CKB Vault and the aggregate liability of 500 CKB.
2. A normal governance update changes unrelated Factory metadata while the registry root, aggregate and count remain identical.
3. Beneficiary one recovers 100 CKB. The registry settles only its record and aggregate liability becomes 400 CKB.
4. The reduced Factory reactivates and remains operational with beneficiaries two and three outstanding.
5. A cooperative materialisation moves 200 CKB of unencumbered reserve into a child arrangement. Members recover 100 CKB each from that child while the retained Factory still backs 400 CKB of claims and 200 CKB of reserve.
6. Beneficiary three recovers 250 CKB. The registry preserves beneficiary two and aggregate liability becomes 150 CKB.
7. Beneficiary two recovers 150 CKB. The aggregate becomes zero and the retained Factory has only the remaining 200 CKB reserve.
8. The Factory retires cooperatively. The final child recovers 100 CKB for each member.

The beneficiary settlement order is deliberately different from the claim declaration order. The fixture also includes negative attempts for a changed unrelated record, stale aggregate, wrong beneficiary signature, wrong payout, duplicate recovery and terminal retirement with nonzero liability.

## Evidence boundary

The implementation can demonstrate exact registry transitions, beneficiary authorization, conservation and member recovery while claims remain outstanding in the bounded three-claim profile. It does not establish sparse-Merkle scalability, more than the experimental registry bound, multiple assets, cross-Factory exchange, reorg/finality behavior, occupied-capacity economics for production deployment or formal verification. Those remain explicit follow-up requirements.
