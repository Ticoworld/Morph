# Authority model and correctness specification

## Authorities

- Factory governance establishes the opt-in economic policy at initialization and retains authority over ordinary State updates, policy continuity, custody changes, retirement and disputes.
- Economic owners control only the claim records admitted by the policy. They cannot change Factory membership, Vault locks, economic roots, unrelated records or policy terms.
- Shared Vault custody remains under the Factory Type and Vault lock. The owner-only exchange changes registry ownership fields while preserving Vault outpoints, capacities and manifests.
- Claim settlement remains independently authorized by the current claim owner and must reduce the exact registry liability and business lane.
- Policy administration remains a governance operation. The selected profile makes the policy root immutable through State identity checks. A future profile may allow a new policy only for future claims, but that is not implemented here.

## Required properties

- Conservation. The exchange preserves registry aggregate, reserve, business backing, Vault capacity and unrelated records.
- Continuous backing. Each policy exchange checks both old and new registry aggregates against the State headers and preserves the Vault manifest and economic root.
- Owner authorization. Both current owners sign a digest covering the exact transaction, registry images, manifests and policy terms.
- Policy consistency. The policy terms hash to both old and new State challenge-policy commitments, and both policies share the transfer domain and maximum claim limit.
- Governance continuity. The original participant commitments remain unchanged. Ordinary governance updates still require all three members per Factory.
- Independent recovery. The exchanged owner and unrelated beneficiaries recover through the existing claim-registry path.
- Retirement. All claims settle before terminal materialisation. Remaining reserve exits through the existing child arrangement and member recovery path.
- Legacy isolation. The existing cooperative exchange magic still requires six governance signatures and two owners. The policy magic is a separate opt-in path and cannot match a legacy State without the policy commitment.

## Immutable and mutable decisions

The policy version, exchange flag, transfer domain and maximum claim amount are immutable after initialization in this profile. Registry ownership and settlement fields are mutable within the policy and owner authorization. Factory membership, Vault identity, economic root, unrelated claims and policy commitment are immutable for an exchange.
