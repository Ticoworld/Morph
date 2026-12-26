use super::*;
use ckb_testtool::{
    ckb_chain_spec::consensus::ConsensusBuilder,
    ckb_script::{TransactionScriptError, TxVerifyEnv},
    ckb_traits::{HeaderFields, HeaderFieldsProvider},
    ckb_types::{
        core::{
            EpochNumberWithFraction, HeaderBuilder, TransactionInfo,
            cell::{CellMetaBuilder, ResolvedTransaction},
        },
        packed::Byte32,
    },
    ckb_verification::{TimeRelativeTransactionVerifier, TransactionError},
};
use std::sync::Arc;

#[path = "factory_owner_packages.rs"]
mod owner_packages;

const SHANNONS_PER_CKB: u64 = 100_000_000;
const TRADED: u64 = 100 * SHANNONS_PER_CKB;
const OTHER: [u64; 2] = [150 * SHANNONS_PER_CKB, 250 * SHANNONS_PER_CKB];
const ROOTS: [[u8; 32]; 2] = [[0xa5; 32], [0xb5; 32]];
const FEE: u64 = 10_000;
const DELAY: u64 = 48;

struct PreparedCompletion {
    votes: [TransactionView; 2],
    selections: [TransactionView; 2],
    settlement: TransactionView,
    withdrawals: [TransactionView; 2],
}

fn apply_live(context: &mut Context, label: &str, tx: &TransactionView, fee: u64) {
    let mut input_capacity = 0;
    for input in tx.inputs() {
        let outpoint = input.previous_output();
        let (cell, _) = context
            .get_cell(&outpoint)
            .unwrap_or_else(|| panic!("{label}: missing live input {outpoint}"));
        input_capacity += u64::from(cell.capacity());
    }
    for dep in tx.cell_deps() {
        let outpoint = dep.out_point();
        assert!(
            context.cells.contains_key(&outpoint),
            "{label}: missing live dependency {outpoint}"
        );
    }
    assert_eq!(
        input_capacity - tx.outputs_capacity().unwrap().as_u64(),
        fee
    );
    let cycles = context
        .verify_tx(tx, 200_000_000)
        .unwrap_or_else(|err| panic!("{label} failed VM verification: {err}"));
    for input in tx.inputs() {
        assert!(context.cells.remove(&input.previous_output()).is_some());
    }
    materialise(context, tx);
    eprintln!(
        "{label} tx={:#x} cycles={cycles} fee_shannons={fee}",
        tx.hash()
    );
}

fn state_header(data: &Bytes) -> factory::FactoryMultiAssetStateHeader<'_> {
    factory::FactoryMultiAssetStateHeader::parse(data).unwrap()
}

fn state_data(tx: &TransactionView, index: usize) -> Bytes {
    tx.outputs_data().get(index).unwrap().raw_data()
}

fn encode_registry_header(
    fields: &factory::FactoryMultiAssetHeaderFields,
    side: usize,
    registry: &[u8],
) -> Vec<u8> {
    let registry = factory::FactoryClaimRegistry::parse(registry).unwrap();
    fields
        .encode_with_claim_registry(
            &ROOTS[side],
            &registry.commitment(),
            registry.aggregate().unwrap(),
            registry.count() as u8,
        )
        .unwrap()
}

fn with_exchange_witness(tx: &TransactionView, frame: Vec<u8>) -> TransactionView {
    tx.as_advanced_builder()
        .set_witnesses(vec![
            WitnessArgs::new_builder()
                .output_type(Some(Bytes::from(frame)).pack())
                .build()
                .as_bytes()
                .pack(),
        ])
        .build()
}

fn prepare_joint(
    context: &mut Context,
    factories: &[FactoryFixture; 2],
    selections: &[TransactionView; 2],
    registries: &[Vec<u8>; 2],
    signers: [&SigningKey; 4],
) -> TransactionView {
    let mut builder = TransactionBuilder::default();
    for selection in selections {
        builder = builder.input(CellInput::new(point(selection, 0), 0));
    }
    for factory in factories {
        builder = builder.input(CellInput::new(point(&factory.root, 1), 0));
    }
    let fee_lock = factories[0].template.locks[0].clone();
    let fee = context.create_cell(
        CellOutput::new_builder()
            .capacity(CELL_CAPACITY + FEE)
            .lock(fee_lock.clone())
            .build(),
        Bytes::new(),
    );
    builder = builder.input(CellInput::new(fee, 0));
    for (side, selected) in selections.iter().enumerate() {
        let mut fields = state_header(&state_data(selected, 0)).fields();
        fields.update_number += 1;
        builder = builder
            .output(selected.outputs().get(0).unwrap())
            .output_data(
                Bytes::from(encode_registry_header(&fields, side, &registries[side])).pack(),
            );
    }
    for factory in factories {
        builder = builder
            .output(factory.root.outputs().get(1).unwrap())
            .output_data(Bytes::new().pack());
    }
    let unsigned = context.complete_tx(
        builder
            .output(
                CellOutput::new_builder()
                    .capacity(CELL_CAPACITY)
                    .lock(fee_lock)
                    .build(),
            )
            .output_data(Bytes::new().pack())
            .build(),
    );
    let mut frame = vec![0; factory::FACTORY_POLICY_BATCH_EXCHANGE_WITNESS_LEN];
    frame[..8].copy_from_slice(factory::FACTORY_POLICY_BATCH_EXCHANGE_MAGIC);
    frame[8..10].copy_from_slice(&1u16.to_le_bytes());
    frame[10..12]
        .copy_from_slice(&factory::FACTORY_POLICY_BATCH_JOINT_SETTLEMENT_FLAG.to_le_bytes());
    for (side, registry) in registries.iter().enumerate() {
        let start = 12 + side * 684;
        frame[start..start + 342].copy_from_slice(registry);
        frame[start + 342..start + 684].copy_from_slice(registry);
        let start = 1380 + side * 101;
        frame[start..start + 101].copy_from_slice(&factories[side].plan.source.encode().unwrap());
    }
    let terms = economic_policy_terms([0xe9; 32], 1, TRADED);
    frame[1582..1646].copy_from_slice(&terms);
    frame[1973..2037].copy_from_slice(&terms);
    let hash: [u8; 32] = unsigned.hash().unpack();
    let digest = blake2b256(&[
        factory::FACTORY_POLICY_BATCH_EXCHANGE_OWNER_DOMAIN,
        &hash,
        &frame[..1582],
        &terms,
        &terms,
    ]);
    for (slot, key) in frame[2364..2620].chunks_exact_mut(64).zip(signers) {
        slot.copy_from_slice(&signature(key, &digest));
    }
    with_exchange_witness(&unsigned, frame)
}

fn prepare_completion() -> (Context, PreparedCompletion) {
    let [alice, bob, other_a, other_b] = [7, 9, 8, 10].map(signing_key);
    let mut live = Context::default();
    let [alice_lock, bob_lock, other_a_lock, other_b_lock] = [0x81, 0x91, 0x82, 0x92]
        .map(|tag| deploy_always_success_with_args(&mut live, Bytes::from(vec![tag])));
    let owners = [(&alice, &alice_lock), (&bob, &bob_lock)];
    let others = [(&other_a, &other_a_lock), (&other_b, &other_b_lock)];
    let registry = |side: usize, owner: usize, paid: u64| {
        claim_registry_two_settled(
            [0x11; 32],
            owners[owner].1.calc_script_hash().unpack(),
            owners[owner].0,
            TRADED,
            paid,
            [0x22; 32],
            others[side].1.calc_script_hash().unpack(),
            others[side].0,
            OTHER[side],
            0,
        )
    };
    let old: [Vec<u8>; 2] = [0, 1].map(|side| registry(side, side, 0));
    let agreed = [0, 1].map(|side| registry(side, 1 - side, 0));
    let shared_root = blake2b256(&[b"preauthorized-exchange", &agreed[0], &agreed[1]]);
    let since = relative_since(DELAY);
    let mut factories = [0, 1].map(|side| {
        build_factory_profile_with_claim_registry_economic_dispute_at(
            0,
            true,
            1,
            false,
            2,
            false,
            since,
            ROOTS[side],
            old[side].clone(),
            TRADED + OTHER[side],
            2,
            members_at(2, 7 + 2 * side as u8),
            1 + 2 * side as u8,
        )
    });
    for fixture in &factories {
        for (outpoint, (cell, data)) in &fixture.template.context.cells {
            live.create_cell_with_out_point(outpoint.clone(), cell.clone(), data.clone());
        }
        // The ordinary builder materialises these for convenience. Replay the
        // funding and activation from their synthetic inputs in the live view.
        for tx in [&fixture.root, &fixture.active] {
            for index in 0..tx.outputs().len() {
                assert!(live.cells.remove(&point(tx, index)).is_some());
            }
        }
    }
    for (side, fixture) in factories.iter().enumerate() {
        apply_live(&mut live, ["A root", "B root"][side], &fixture.root, FEE);
        apply_live(
            &mut live,
            ["A activate", "B activate"][side],
            &fixture.active,
            FEE,
        );
    }

    // Predict outpoints in a separate context. Only the fee cells are carried
    // over to the live view before publication. No future State or Vault is.
    let mut staging = live.clone();
    let mut fee_points = Vec::new();
    let [(vote_a, select_a), (vote_b, select_b)] = std::array::from_fn(|side| {
        let fixture = &mut factories[side];
        fixture.template.context = staging.clone();
        let active = fixture.active.clone();
        let mut fields = state_header(&state_data(&active, 0)).fields();
        fields.state_root = shared_root;
        fields.update_number += 1;
        fields.phase = factory::FactoryPhase::Challenging;
        let vote_data = encode_registry_header(&fields, side, &agreed[side]);
        let digest = factory::FactoryMultiAssetStateHeader::parse(&vote_data)
            .unwrap()
            .dispute_vote_digest(&fixture.factory_type.calc_script_hash().unpack())
            .unwrap();
        let signatures = factory_auth_at(&digest, 2, 7 + 2 * side as u8);
        let vote = economic_dispute_step(
            fixture,
            &active,
            vote_data,
            factory::FACTORY_STATE_WITNESS_PUBLISH_VOTE,
            0,
            &signatures,
        );
        materialise(&mut fixture.template.context, &vote);
        fields.phase = factory::FactoryPhase::Selected;
        let selection = economic_dispute_step(
            fixture,
            &vote,
            encode_registry_header(&fields, side, &agreed[side]),
            factory::FACTORY_STATE_WITNESS_SELECT,
            since,
            &[],
        );
        materialise(&mut fixture.template.context, &selection);
        for tx in [&vote, &selection] {
            fee_points.push(tx.inputs().get(1).unwrap().previous_output());
        }
        staging = fixture.template.context.clone();
        (vote, selection)
    });
    let votes = [vote_a, vote_b];
    let selections = [select_a, select_b];
    // Joint slots follow the selected records, in order A0, B0, A1, B1.
    let settlement = prepare_joint(
        &mut staging,
        &factories,
        &selections,
        &agreed,
        [&bob, &alice, &other_a, &other_b],
    );
    fee_points.push(settlement.inputs().get(4).unwrap().previous_output());
    materialise(&mut staging, &settlement);
    let withdrawals = std::array::from_fn(|side| {
        let fixture = &mut factories[side];
        fixture.template.context = staging.clone();
        let before = fixture.plan.source.clone();
        let mut after = before.clone();
        after.vaults[0].value.business_ckb -= TRADED;
        let (key, lock) = owners[1 - side];
        let paid_registry = registry(side, 1 - side, TRADED);
        assert_eq!(
            factory::FactoryClaimRegistry::parse(&paid_registry)
                .unwrap()
                .aggregate()
                .unwrap(),
            after.vaults[0].value.business_ckb,
        );
        let withdrawal = recover_registry_claim(
            fixture,
            &settlement,
            side,
            &settlement,
            side + 2,
            ROOTS[side],
            &agreed[side],
            &paid_registry,
            &before,
            &after,
            0,
            lock,
            key,
            TRADED,
        );
        assert_eq!(withdrawal.outputs().get(2).unwrap().lock(), *lock);
        assert_eq!(
            u64::from(withdrawal.outputs().get(1).unwrap().capacity()),
            after.vaults[0].value.capacity().unwrap(),
        );
        withdrawal
    });
    for outpoint in fee_points {
        let (cell, data) = staging.get_cell(&outpoint).expect("reserved fee cell");
        assert!(live.get_cell(&outpoint).is_none());
        live.create_cell_with_out_point(outpoint, cell, data);
    }
    eprintln!(
        "prepared before A publishes: vote_A=Alice+OtherA vote_B=Bob+OtherB \
         selections=unsigned joint=Bob+Alice+OtherA+OtherB withdrawals=Bob+Alice"
    );
    (
        live,
        PreparedCompletion {
            votes,
            selections,
            settlement,
            withdrawals,
        },
    )
}

fn assert_live_output(context: &Context, tx: &TransactionView, index: usize) {
    let outpoint = point(tx, index);
    let expected = (tx.outputs().get(index).unwrap(), state_data(tx, index));
    assert_eq!(context.get_cell(&outpoint), Some(expected), "{outpoint}");
}

struct BlockNumberOnly;

impl HeaderFieldsProvider for BlockNumberOnly {
    fn get_header_fields(&self, _: &Byte32) -> Option<HeaderFields> {
        None
    }
}

fn verify_selection_maturity(context: &Context, tx: &TransactionView, vote_height: u64) {
    let epoch = EpochNumberWithFraction::new(1, 0, 1000);
    let vote_header = HeaderBuilder::default()
        .number(vote_height)
        .epoch(epoch)
        .build();
    let resolved_inputs = tx
        .inputs()
        .into_iter()
        .enumerate()
        .map(|(index, input)| {
            let outpoint = input.previous_output();
            let (cell, data) = context.get_cell(&outpoint).unwrap();
            let meta = CellMetaBuilder::from_cell_output(cell, data).out_point(outpoint);
            if index == 0 {
                meta.transaction_info(TransactionInfo::new(
                    vote_height,
                    epoch,
                    vote_header.hash(),
                    1,
                ))
                .build()
            } else {
                meta.build()
            }
        })
        .collect();
    let resolved = Arc::new(ResolvedTransaction {
        transaction: tx.clone(),
        resolved_inputs,
        resolved_cell_deps: vec![],
        resolved_dep_groups: vec![],
    });
    let consensus = Arc::new(ConsensusBuilder::default().build());
    let at_height = |height| {
        let header = HeaderBuilder::default().number(height).epoch(epoch).build();
        TimeRelativeTransactionVerifier::new(
            resolved.clone(),
            consensus.clone(),
            BlockNumberOnly,
            Arc::new(TxVerifyEnv::new_commit(&header)),
        )
        .verify()
    };
    let mature_height = vote_height + DELAY;
    let early = at_height(mature_height - 1).unwrap_err();
    assert_eq!(
        early.root_cause().downcast_ref::<TransactionError>(),
        Some(&TransactionError::Immature { index: 0 }),
    );
    at_height(mature_height).expect("selection has reached relative block maturity");
    eprintln!(
        "selection timing: vote_height={vote_height} rejected_at={} mature_at={mature_height}",
        mature_height - 1
    );
}

#[test]
#[ignore = "requires built RISC-V scripts"]
fn factory_preauthorized_completion_after_one_owner_disconnects() {
    let (
        mut live,
        PreparedCompletion {
            votes,
            selections,
            settlement,
            withdrawals,
        },
    ) = prepare_completion();
    apply_live(&mut live, "A vote", &votes[0], FEE);

    // Bob goes offline here. Alice holds the already-authorized transactions
    // and relays them unchanged. The submission scope receives no signing keys.
    let b_open = votes[1].inputs().get(0).unwrap().previous_output();
    let (_, b_open_data) = live.get_cell(&b_open).expect("B has not advanced");
    assert!(state_header(&b_open_data).phase() == factory::FactoryPhase::Open);
    assert!(state_header(&state_data(&votes[0], 0)).phase() == factory::FactoryPhase::Challenging);
    assert_live_output(&live, &votes[0], 0);
    assert!(live.get_cell(&point(&votes[1], 0)).is_none());
    for side in 0..2 {
        assert!(live.get_cell(&point(&selections[side], 0)).is_none());
        let original_vault = settlement.inputs().get(side + 2).unwrap().previous_output();
        assert_eq!(
            original_vault,
            votes[side].cell_deps().get(0).unwrap().out_point()
        );
        let (vault, _) = live
            .get_cell(&original_vault)
            .expect("original Vault still live");
        assert_eq!(vault, settlement.outputs().get(side + 2).unwrap());
        assert!(live.get_cell(&point(&settlement, side)).is_none());
        assert!(live.get_cell(&point(&settlement, side + 2)).is_none());
    }
    eprintln!("interruption: Bob offline, A vote live, B open, both original Vaults live");

    apply_live(&mut live, "B vote relayed by Alice", &votes[1], FEE);
    for (side, selection) in selections.iter().enumerate() {
        assert_eq!(
            u64::from(selection.inputs().get(0).unwrap().since()),
            relative_since(DELAY)
        );
        verify_selection_maturity(&live, selection, [100, 101][side]);
        apply_live(&mut live, ["A select", "B select"][side], selection, FEE);
        assert!(live.get_cell(&point(&votes[side], 0)).is_none());
        assert_live_output(&live, selection, 0);
    }

    // With exactly the same live inputs and body, an absent Bob authorization
    // still blocks joint settlement. Keep this candidate out of the live view.
    let witness = settlement.witnesses().get(0).unwrap().raw_data();
    let args = WitnessArgs::from_slice(&witness).unwrap();
    let mut frame = args.output_type().to_opt().unwrap().raw_data().to_vec();
    frame[2364..2428].fill(0);
    let missing_bob = with_exchange_witness(&settlement, frame);
    assert_eq!(missing_bob.hash(), settlement.hash());
    let error = live.verify_tx(&missing_bob, 200_000_000).unwrap_err();
    let script_error = error
        .root_cause()
        .downcast_ref::<TransactionScriptError>()
        .unwrap();
    assert!(matches!(
        script_error.script_error(),
        ckb_testtool::ckb_script::ScriptError::ValidationFailure(_, code)
            if *code == ScriptError::ParticipantWitnessEncoding as i8
    ));
    eprintln!("joint without Bob signature rejected: {error}");

    apply_live(
        &mut live,
        "joint settlement relayed by Alice",
        &settlement,
        FEE,
    );
    for (side, (selection, withdrawal)) in selections.iter().zip(&withdrawals).enumerate() {
        assert!(live.get_cell(&point(selection, 0)).is_none());
        assert!(
            live.get_cell(&settlement.inputs().get(side + 2).unwrap().previous_output())
                .is_none()
        );
        assert_live_output(&live, &settlement, side);
        assert_live_output(&live, &settlement, side + 2);
        assert_eq!(
            withdrawal.inputs().get(0).unwrap().previous_output(),
            point(&settlement, side)
        );
        assert_eq!(
            withdrawal.inputs().get(1).unwrap().previous_output(),
            point(&settlement, side + 2)
        );
    }
    for (side, withdrawal) in withdrawals.iter().enumerate() {
        apply_live(
            &mut live,
            ["Bob withdrawal", "Alice withdrawal"][side],
            withdrawal,
            0,
        );
        assert!(live.get_cell(&point(&settlement, side)).is_none());
        assert!(live.get_cell(&point(&settlement, side + 2)).is_none());
        let (_, raw) = live.get_cell(&point(withdrawal, 0)).unwrap();
        assert_eq!(
            state_header(&raw).claim_registry_outstanding(),
            Some(OTHER[side])
        );
        assert_live_output(&live, withdrawal, 1);
        let (payout, _) = live.get_cell(&point(withdrawal, 2)).unwrap();
        assert_eq!(u64::from(payout.capacity()), TRADED);
        eprintln!(
            "{} payout_shannons={TRADED} residual_business_shannons={} payout={}",
            ["Bob from A", "Alice from B"][side],
            OTHER[side],
            point(withdrawal, 2),
        );
    }
}
