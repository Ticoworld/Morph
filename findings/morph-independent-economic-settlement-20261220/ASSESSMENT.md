# Independent economic settlement assessment

The selected batch architecture gives Morph a measured improvement over settling every owner trade in a separate Factory transaction. Two unequal claim exchanges share one State transition and one transaction envelope. Factory members do not participate in the exchange, while the existing recovery and retirement paths remain intact.

This result is economically meaningful for cooperative batches or order settlement rounds. It does not provide instantaneous off-chain trading. Owners still coordinate signatures before batch settlement, and a batch must consume the live Factory State. A failed or delayed batch leaves the prior state live.

An off-chain channel architecture could reduce on-chain transactions further, but it needs a replaceable latest-state mechanism and a unilateral recovery path. The current Factory profile does not provide those mechanisms. State-channel work therefore remains a separate protocol design with stronger data-availability and dispute requirements.

For Brant, the batch profile could serve as a settlement-round primitive. Brant would need an order domain, price and expiry commitments, partial-fill handling, participant admission, a receipt format and a recovery route that maps every settled order to a backed claim. Multiple assets and cross-Factory partition proofs remain future work.

The evidence is local CKB-VM execution with synthetic keys and funds. It is not formal verification, production network performance or a liveness proof.
