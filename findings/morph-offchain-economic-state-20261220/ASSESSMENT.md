# Assessment for Morph and Brant

The experiment establishes a useful economic-domain primitive. Multiple signed economic updates can remain off-chain and one later State transaction can publish the final state. CKB-VM enforces the final recovery and preserves the channel's conservation rules.

The experiment also shows why this is not yet independently enforceable trading. Before final publication, a stale signed state can recover because the current State Type has no challenge window or latest-state replacement rule. Both participants must sign each update, and the latest signed state must be available to the participant who submits settlement.

A Brant integration would require a dedicated settlement-domain cell that binds order receipts, sequence numbers, Factory Vault roots, claim liabilities and a challenge timeout. Brant could then agree trades off-chain and submit one final settlement or a challenge. The current domain fixture does not implement that integration or bind the two-Factory 1,400 CKB backing.

The remaining architectural boundary is precise. Morph's current State-channel machinery supports signed off-chain journals and one later settlement transition. It lacks independently enforceable latest-state replacement, stale-state rejection and an authenticated bridge from the economic domain to shared Factory custody.
