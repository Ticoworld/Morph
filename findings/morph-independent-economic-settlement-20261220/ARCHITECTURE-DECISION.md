# Architecture comparison and decision

## Research bottleneck

A CKB Cell is immutable and consumed once. The current Factory State transition therefore consumes a live State cell whenever an exchange or recovery updates the registry. The policy checkpoint removed repeated governance signatures from an exchange, but it did not remove State consumption or the need to publish a settlement transaction.

The selected experiment batches multiple owner-authorized exchanges into one State transition. It reduces State transitions per trade and amortizes transaction structure while keeping the existing Factory custody and recovery path.

## Candidate comparison

| Candidate | Enforceable recovery | State contention | Coordination | Decision |
| --- | --- | --- | --- | --- |
| Batched on-chain policy settlement | Reuses the qualified Factory recovery and retirement paths | One State transition per batch | All batch owners coordinate before settlement | Selected |
| Independent off-chain economic state | Requires latest-state availability, dispute or replacement rules and a unilateral recovery path | Low during operation, unresolved at recovery boundary | Participants must exchange and preserve signed states | Research direction, not implemented |
| Partitioned economic ownership | Can isolate domains if each partition has a complete backing and recovery proof | Contention moves to partition cells and root allocation | Partition administrators and owners coordinate | Comparison direction |
| Independently transferable instruments | Owner transfer is clear if each instrument is separately backed | Factory State is avoided after materialisation | Additional collateral and recovery objects | Existing alternative, not selected |

## Selected design

The policy root remains the immutable `challenge_policy_commitment` in the opt-in Factory State. A batch witness carries two registry transitions, two Vault manifests, compatible policy terms and four owner signatures. The runtime verifies up to two changed records per Factory. Each changed record preserves claim identity, amount and settlement fields while changing only the owner lock and public key. The changed records are paired across Factories, and each owner signature covers the complete batch transaction and policy terms.

The legacy cooperative exchange witness and single policy witness remain unchanged. The batch path has a distinct magic, fixed layout and separate verification branch. Legacy profiles cannot use it because their State challenge-policy commitment does not match the policy terms.

## Enforceability boundary

An owner can recover after a settled batch using the existing registry recovery witness. Recovery remains dependent on a live Factory State and the signed registry evidence. The batch does not require a permanently available exchange operator after settlement.

An off-chain state would need an authenticated sequence number, latest-state signature set, a challenge window, a stale-state rejection rule and a unilateral settlement transaction that the Factory Type can verify. Those mechanisms do not exist in the current Factory profile, so the off-chain candidate remains unqualified.
