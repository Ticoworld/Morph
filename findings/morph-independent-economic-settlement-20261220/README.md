# Independent economic settlement research

This package continues from checkpoint `52f42b1` on `research/independent-economic-settlement`. It preserves the cooperative reference `cdb684b`, the policy exchange reference `52f42b1`, their local tags, previous findings and review archives.

The selected executable architecture is bounded batched on-chain economic settlement. It extends the authenticated policy exchange so one State-consuming transaction can settle two owner-authorized claim exchanges, including unequal claim amounts. Factory governance remains responsible for policy adoption, ordinary State updates, custody, recovery and retirement.

The batch fixture completes initialization, activation, two owner-authorized trades, continued governance, four beneficiary recoveries, terminal retirement and member recovery for the two 1,400 CKB synthetic Factories.

An off-chain state-channel architecture remains a comparison direction. The current Factory recovery path has no unilateral latest-state replacement or challenge mechanism, so an off-chain model was not presented as enforceable settlement.

This is bounded local CKB-VM evidence. It is not formal verification or production qualification.
