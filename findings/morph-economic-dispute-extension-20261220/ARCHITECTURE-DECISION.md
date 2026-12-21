# Architecture decision record

## Selected extension

Extend the existing Factory dispute profile with an economic vote branch. The Factory State remains the settlement anchor. An opt-in economic profile commits the owner authorization set in the immutable `non_interference_digest`. Owner vote signatures use the existing Factory signature witness format, but the runtime requires their computed participant commitment to match that economic authorization commitment.

The economic vote carries a new State header with the latest economic registry root and State root. The Factory Type verifies the owner signatures against the new State's dispute digest, preserves custody and Vault roots, and permits the vote to advance while the State is Challenging. Existing Factory member dispute votes and all legacy profiles remain unchanged.

The existing selection transition then waits for the configured challenge delay. A stale vote cannot replay after a newer vote because the State update number must advance monotonically from the live State.

## Why this direction

Morph already has State phases, owner-independent Vault dependencies, challenge delays and stale-vote rejection. Reusing those mechanisms gives the economic domain an on-chain latest-state authority without inventing a second adjudication engine.

## Remaining boundary

The current fixture stops after selected-state proof. The next step must prove that the selected economic registry root feeds the existing claim recovery witness and that unrelated claims remain backed during recovery. The complete two-Factory shared-Vault settlement path remains unqualified in this branch.
