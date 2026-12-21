# Correctness specification

## Ownership

An economic owner is the current lock hash and public key recorded in a claim registry record. Factory membership is a separate participant commitment. A batch may change owner fields only for claims admitted by the policy root.

## Authorization

Factory governance authorizes the policy root at initialization. Each batch owner signs the exact transaction, registry images, Vault manifests and policy terms. No Factory member signature is accepted in the batch exchange frame. Ordinary Factory updates still use the existing member authorization.

## Conservation and backing

The old and new registry aggregates must match. Claim identifiers, amounts and settled amounts remain unchanged for every changed record. The Factory economic root, Vault manifest, Vault lock, capacity and unrelated records remain unchanged. Each beneficiary recovery reduces the exact business lane and registry liability.

## Settlement finality

A batch is final on-chain when its State and Vault inputs are consumed and its outputs pass the Factory Type and Vault lock checks. Before that point, owner signatures are an agreed settlement proposal. The fixture does not provide a separate off-chain finality guarantee.

## Data availability

After batch settlement, the State and registry evidence are on-chain. Independent recovery requires the current State, registry transition evidence, beneficiary key and a valid payout destination. An off-chain state would require every participant to retain the latest signed state and a recovery witness format.

## Governance continuity and retirement

The original rosters remain unchanged. Both Factories execute ordinary governance updates after the batch, settle all claims and retire through the canonical child arrangement. Remaining reserve exits remain independently recoverable by members.

## Assumptions

The fixture assumes valid owner signatures, available recovery evidence, a live Factory State and network progress for on-chain settlement. CKB-VM execution bounds these cases but does not prove liveness, cryptographic security or production safety.
