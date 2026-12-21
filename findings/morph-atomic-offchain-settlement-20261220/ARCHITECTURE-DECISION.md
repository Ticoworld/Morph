# Architecture decision record

## Decision

Use a jointly authenticated settlement commitment for the atomic cross-Factory boundary. Each Factory keeps its own governance roster, economic root and shared Vault. A joint frame is accepted only for the explicitly marked experimental profile. The two selected States must agree on the same settlement commitment. The frame carries the final registries for both domains and four economic-owner signatures.

The commit consumes both selected State cells and both Vault cells in one transaction. Independent withdrawals and canonical retirement follow from the committed registries.

## Evidence

The fixture publishes two sequential owner-authorized economic states per domain, rejects an older replay, selects the latest state after 48 blocks, executes the joint commit, recovers all claims and retires both Factories. The measured workload uses 60 CKB of business backing.

## Boundary

The selected dispute profile does not provide ordinary open-state governance continuation after selection. This remains an explicit design limitation. A future continuation operation must be specified before describing the profile as a complete governance lifecycle.

The cooperative eight-signature exchange, policy-authorized exchange, separate dispute domains and child arrangements remain preserved comparison architectures.
