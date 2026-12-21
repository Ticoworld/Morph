# Assessment for Brant and independent recovery

The dispute extension now demonstrates the required single-Factory recovery boundary. Two beneficiaries trade economic ownership through owner-authorized State votes, stale replay is rejected, the challenge delay is enforced and both recover their correct claims from the selected registry using shared Vault custody.

The mechanism still requires a participant or monitor to publish the newer vote before selection. The protocol guarantees latest-state ordering among published votes. It does not detect a newer signed state that nobody submits before the challenge closes.

The next integration must run this mechanism independently for two Factories and settle the exchanged claims across both selected registries. Brant would need order sequence commitments, monitoring rules, challenge receipts and a cross-Factory recovery witness.

The evidence is bounded local CKB-VM execution and requires formal verification before production use.
