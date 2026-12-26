# Cross-Factory owner packages

This is a synthetic CKB-VM fixture based on research commit `56f5654`. The passing in-memory completion fixture was copied into a new local worktree and checkpointed at `4fd180a`. The owner package work adds a test-only format and harness. It uses the published Factory contracts.

## Package and restart evidence

`factory_owner_packages_survive_restart` starts an exporter process and waits for it to exit. The exporter writes `alice.json` and `bob.json` separately. Each contains the same seven complete packed transactions, with a separate owner label. Their witnesses contain the agreed registries and Vault manifests, the Factory vote proofs, the four joint approvals and the two signed withdrawals. Each package inventories the initial State, original Vault, fee and script dependency cells by exact outpoint and expected serialized cell output and data. The transaction bodies name the future outpoints. The packages have no signing keys.

Before A publishes, Alice and Other A authorize A's vote header and Bob and Other B authorize B's. The two selection witnesses carry no Factory or owner signature. Bob, Alice, Other A and Other B sign the exact joint digest in that slot order. Bob and Alice each sign their own exact withdrawal. The fee locks are synthetic always-success scripts.

Separate Alice and Bob replay processes each open only their own package, plus a fresh copy of the fixture's initial chain view loaded from `synthetic-chain.json`. The chain snapshot is a separate test input. Missing cells are never restored from the owner's evidence. Each replay checks the complete exact chain against a clone of the live view before advancing A. This catches a structurally complete package with an invalid signature before the relay publishes A's vote. It then publishes A's vote in the actual test view, checks that B is still Open, and applies B's vote, both selections, the joint settlement and both withdrawals. The replay path has no call to a signer.

Two more fresh processes start from `synthetic-chain-after-a.json`. That view contains A's exact vote output, with its consumed Open State and fee input removed. Each replay checks the exact live output and preflights the remaining suffix before starting with B. All four replays paid Bob from A and Alice from B. The beneficiary that is absent in each replay already signed their withdrawal during preparation. Each relay reads only its own package and uses its own live view. File export uses new files and synchronizes their contents. The test demonstrates an exporter exit followed by independent reads. It does not qualify storage under power loss or delivery over a network.

`factory_owner_package_rejects_incomplete_evidence` reports the stage for a missing B vote, a missing withdrawal witness, truncated registry and manifest evidence, and a missing joint approval. It identifies a missing external cell record and rejects a package with the wrong owner label. It also proves that a nonzero but invalid joint approval can pass structural decoding and still fail the private VM preview before A advances. The owner label identifies the intended copy. The chain scripts and transaction signatures establish its authority.

## Changed inputs

The harness first resolves the exact input and cell-dependency outpoints and returns a stage, reference kind and outpoint on failure. Only a resolvable candidate goes to the VM. `factory_owner_package_detects_each_unavailable_reference` removes every input and dependency individually from each stage's live view and distinguishes 17 input failures from 26 dependency failures. The original transaction succeeds against the unmodified view at every stage.

An unavailable input does not revoke an approval for the original body. Inclusion still requires that body's exact inputs and dependencies to be available on the canonical chain. A replacement body's validity and its authorization are separate checks.

| Transaction | What survives and what to rebuild | Signatures and recovery |
| --- | --- | --- |
| A vote and B vote | The old signed vote authorizes the proposed header for its Factory. Replace its transaction wrapper only if the live State still accepts that higher vote and its custody and economic authorization still match. A valid unsigned B begin-dispute replaced B's Open State. B's prior vote then worked against the new State, including with a new fee input. An equivalent live script-code cell also worked when its new outpoint was put in the body. | The two economic vote signatures per leg survive those compatible wrapper changes. A real fee source must supply any required lock authorization. The new vote hash changes the selection input and may invalidate the prepared joint chain. A Vault at a different outpoint was rejected even with a revised witness pointer. A changed signed custody context requires a valid new allocation and its authorizations. A selected or superseding State cannot be bypassed with an older vote. |
| A selection and B selection | Rebuild using the compatible live Challenging State and the original bound Vault. B was selected from a rewrapped vote using a new fee input. The code dependency replacement also passed. Selection follows that actual vote's 48-block delay. Substituting an otherwise identical Vault at another outpoint failed. | The selection requires no Factory or owner signature. The replacement body creates a different selected State outpoint. Selection only resolves a local allocation. It cannot repair a mismatched pair or carry the old joint signatures onto the new body. |
| Joint settlement | Both exact selected State and original Vault inputs, fee input and script dependencies must remain usable for the saved transaction. A rebuilt B selection, a new fee input or an equivalent code cell changed the joint body and yielded an authorization rejection on live inputs. Swapping either Vault for an identical cell at a different outpoint yielded a custody rejection. | For a new valid body, all four selected-registry owner signatures are required. Their digest binds the exact transaction hash and joint witness terms. New signatures alone cannot fix a stale Vault binding. There is no demonstrated signature-free joint fallback when those inputs disappear. |
| Bob's A withdrawal and Alice's B withdrawal | Each spends its own joint output pair. Rebuild from a valid live successor and its current registry and manifest, or replace a missing code dependency with a compatible one. The fixture has no withdrawal fee input to replace. | The old signature fails on the rebuilt body. Only the beneficiary needs to sign again. A valid withdrawal by Other B consumed B's pair first. Alice signed her rebuilt withdrawal against the remaining claim, and Bob's original A withdrawal still worked. If the owner whose exact withdrawal became stale is unavailable, the package supplies no replacement signature. |

The specific changed-input tests are `factory_rewraps_vote_and_selection_but_requires_new_joint_signatures`, `factory_rejects_replacement_vaults_in_the_prepared_dispute_and_joint_chain`, `factory_code_dependency_replacement_requires_only_the_applicable_signers`, and `factory_withdrawal_rebuilds_after_another_beneficiary_spends_the_pair`. The Vault tests use a synthetic identical cell to isolate the outpoint check. They do not model an authorized Vault migration. The competing beneficiary withdrawal uses the existing recovery verifier.

## Accounting and monitoring

| Factory | Initial and joint business backing | Intended payout | Remaining backing and liability |
| --- | ---: | ---: | ---: |
| A | 25,000,000,000 shannons (250 CKB) | Bob, 10,000,000,000 (100 CKB) | 15,000,000,000 (150 CKB) |
| B | 35,000,000,000 shannons (350 CKB) | Alice, 10,000,000,000 (100 CKB) | 25,000,000,000 (250 CKB) |
| Total | 60,000,000,000 shannons (600 CKB) | 20,000,000,000 (200 CKB) | 40,000,000,000 (400 CKB) |

The 40,000,000,000-shannon reserve in each Vault stays with that Vault. Each of the two votes, two selections and the joint settlement uses its own 10,000-shannon fee delta from a synthetic fee cell. The total is 50,000 shannons, or 0.0005 CKB. The two roots and two activations account for a separate 40,000 shannons in setup. Both withdrawals have zero fee delta in the fixture. Neither real fee-lock signing nor node relay of zero-fee transactions is established here. In the competing-withdrawal case, Other B takes 250 CKB before Alice takes her 100 CKB, leaving B with zero business liability and its reserve.

A's vote is assigned synthetic height 100 and B's height 101. CKB's time-relative verifier rejects A at 147 and B at 148 and accepts at 148 and 149 respectively. The relay must observe current State and Vault cells, submit compatible votes before a competing selection, and wait until the actual vote outputs reach maturity before selection. The exact prepared inputs must remain available until each transaction lands. The fixture runs without a node, mempool or reorg. It assumes timely observation and inclusion and does not prove those properties.

## Opt-in design boundary

The blocking authorization is the joint digest's dependency on the exact raw body. A narrowly scoped opt-in could retain the four approvals over a single atomic transition naming both Factory authorities, the expected selected allocations and sequence, the precise live Vault bindings and the required outputs, with a separately validated fee input. This could allow replacing a fee input or using the same authorized selected allocations after wrapper-only changes. It would still have to reject changed custody or registry, replay, unauthorized payout or fee effects, and any single-leg update. Existing body-bound signatures cannot be converted into that authorization.

The preserved interruption prototype is a separate candidate. It introduces a new Factory Type profile and a portable authorization over both logical State anchors and registry terms. It uses both States in one transaction and references the bound Vaults. The draft anchor still includes the allocation sequence and custody commitment. It changes the signing roles for its new profile and has no demonstrated migration from the published profile or repair for a half-published legacy exchange. The draft was inspected after the exact-body limitation was reproduced and remains outside the tested recovery path.

## Reproduce locally

Run from the owner package worktree with the repository's pinned toolchain. The optional output directory must be new. Omit it to use temporary files. Synthetic outpoints can vary between exports.

```bash
CARGO_NET_OFFLINE=true bash scripts/build-contracts.sh
MORPH_OWNER_PACKAGE_OUTPUT="$PWD/../owner-package-evidence-new" \
  cargo test --locked --offline -p morph-core --test contract_scripts \
  preauthorized_completion::owner_packages:: -- --ignored --test-threads=1 --nocapture
cargo test --locked --offline -p morph-core --test contract_scripts -- --ignored --test-threads=1
```

The focused run passed all seven tests. The full CKB contract suite passed all 143 tests, including the original in-memory completion fixture.

For one retained copy, set `MORPH_OWNER_PACKAGE_TEST_WORKER` to `alice` or `bob` and `MORPH_OWNER_PACKAGE_TEST_DIRECTORY` to the directory that contains its package and `synthetic-chain.json`. Use `alice-after-a` or `bob-after-a` to start at the exact interruption using `synthetic-chain-after-a.json`. Select the following exact test to read the files without running the exporter.

```bash
MORPH_OWNER_PACKAGE_TEST_WORKER=alice \
MORPH_OWNER_PACKAGE_TEST_DIRECTORY="$PWD/../owner-package-evidence-new" \
  cargo test --locked --offline -p morph-core --test contract_scripts \
  multi_asset::factory::preauthorized_completion::owner_packages::factory_owner_packages_survive_restart \
  -- --ignored --exact --nocapture
```

Either owner can finish this exact exchange from their independently retained copy while the referenced chain is still available. A package preserves approvals and witness data. It cannot replace a lost approval, recreate a spent input, repair changed custody, or guarantee consistent settlement for an arbitrary interruption.
