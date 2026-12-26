use super::*;

fn planned() -> (Context, [TransactionView; 7]) {
    let (live, prepared) = prepare_completion();
    (live, transactions(prepared))
}

fn require_unavailable(
    live: &Context,
    stage: &'static str,
    tx: &TransactionView,
    kind: &'static str,
    point: &OutPoint,
) {
    match check_live(live, stage, tx).unwrap_err() {
        SubmitError::Unavailable {
            stage: actual,
            kind: cell_role,
            outpoint,
        } => {
            assert_eq!((actual, cell_role, &outpoint), (stage, kind, point));
        }
        error => panic!("expected resolution failure, got {error}"),
    }
}

fn requires_rejection(
    live: &Context,
    stage: &'static str,
    tx: &TransactionView,
    code: ScriptError,
) {
    check_live(live, stage, tx).expect("candidate must resolve before checking the verifier");
    let error = live.verify_tx(tx, 200_000_000).unwrap_err();
    let script_error = error
        .root_cause()
        .downcast_ref::<TransactionScriptError>()
        .unwrap();
    assert!(
        matches!(
            script_error.script_error(),
            ckb_testtool::ckb_script::ScriptError::ValidationFailure(_, actual) if *actual == code as i8
        ),
        "{stage}: {error}"
    );
    eprintln!("{stage}: live candidate rejected by VM with {code:?}");
}

fn replace_input(tx: &TransactionView, index: usize, replacement: OutPoint) -> TransactionView {
    let mut inputs: Vec<_> = tx.inputs().into_iter().collect();
    inputs[index] = CellInput::new(replacement, u64::from(inputs[index].since()));
    tx.as_advanced_builder().set_inputs(inputs).build()
}

fn replace_dep(tx: &TransactionView, index: usize, replacement: OutPoint) -> TransactionView {
    let mut deps: Vec<_> = tx.cell_deps_iter().collect();
    deps[index] = deps[index]
        .clone()
        .as_builder()
        .out_point(replacement)
        .build();
    tx.as_advanced_builder().set_cell_deps(deps).build()
}

fn copy_live_cell(live: &mut Context, original: &OutPoint) -> OutPoint {
    let (cell, data) = live.get_cell(original).expect("source cell");
    live.create_cell(cell, data)
}

fn with_input_frame(tx: &TransactionView, frame: Vec<u8>) -> TransactionView {
    let packed = tx.witnesses().get(0).unwrap();
    let args = WitnessArgs::from_slice(&packed.raw_data()).unwrap();
    let mut witnesses: Vec<_> = tx.witnesses().into_iter().collect();
    witnesses[0] = args
        .as_builder()
        .input_type(Some(Bytes::from(frame)).pack())
        .build()
        .as_bytes()
        .pack();
    tx.as_advanced_builder().set_witnesses(witnesses).build()
}

#[test]
#[ignore = "requires built RISC-V scripts"]
fn factory_owner_package_detects_each_unavailable_reference() {
    let (mut live, txs) = planned();
    for (i, (stage, tx)) in STAGES.into_iter().zip(&txs).enumerate() {
        let mut missing_inputs = 0;
        let mut missing_deps = 0;
        for p in tx.input_pts_iter() {
            let mut changed = live.clone();
            assert!(changed.cells.remove(&p).is_some());
            require_unavailable(&changed, stage, tx, "input", &p);
            missing_inputs += 1;
        }
        for dep in tx.cell_deps_iter() {
            let p = dep.out_point();
            let mut changed = live.clone();
            assert!(changed.cells.remove(&p).is_some());
            require_unavailable(&changed, stage, tx, "cell dependency", &p);
            missing_deps += 1;
        }
        eprintln!(
            "{stage}: {missing_inputs} missing input cases, {missing_deps} missing dependency cases"
        );
        submit(&mut live, stage, tx, if i < 5 { FEE } else { 0 }).unwrap();
    }
}

#[test]
#[ignore = "requires built RISC-V scripts"]
fn factory_rewraps_vote_and_selection_but_requires_new_joint_signatures() {
    let (mut live, txs) = planned();
    submit(&mut live, "vote_a", &txs[0], FEE).unwrap();
    let b_open = txs[1].inputs().get(0).unwrap().previous_output();
    let vote_fee = txs[1].inputs().get(1).unwrap().previous_output();

    // Begin a real local dispute using B's original allocation and a different
    // fee cell. This spends B's Open State without changing custody or claims.
    let begin_fee = copy_live_cell(&mut live, &vote_fee);
    let (_, old_data) = live.get_cell(&b_open).unwrap();
    let old = state_header(&old_data);
    let mut challenged = old.as_bytes().to_vec();
    challenged[304..306]
        .copy_from_slice(&(factory::FactoryPhase::Challenging as u16).to_le_bytes());
    let mut frame = witness_frame("vote_b", &txs[1], false).unwrap().to_vec();
    let signatures_len = u32::from_le_bytes(frame[20..24].try_into().unwrap()) as usize;
    frame.truncate(frame.len() - signatures_len);
    frame[12..14].copy_from_slice(&factory::FACTORY_STATE_WITNESS_BEGIN_DISPUTE.to_le_bytes());
    frame[20..24].fill(0);
    let begin = replace_input(&txs[1], 1, begin_fee)
        .as_advanced_builder()
        .set_outputs_data(vec![
            Bytes::from(challenged).pack(),
            txs[1].outputs_data().get(1).unwrap(),
        ])
        .build();
    let begin = with_input_frame(&begin, frame);
    submit(&mut live, "B begins dispute on old allocation", &begin, FEE).unwrap();
    require_unavailable(&live, "vote_b", &txs[1], "input", &b_open);

    let rebased_vote = replace_input(&txs[1], 0, point(&begin, 0));
    assert_eq!(
        rebased_vote.witnesses().as_slice(),
        txs[1].witnesses().as_slice()
    );
    assert_ne!(rebased_vote.hash(), txs[1].hash());
    let mut state_only = live.clone();
    submit(
        &mut state_only,
        "B vote with newer compatible State only",
        &rebased_vote,
        FEE,
    )
    .unwrap();

    let new_fee = copy_live_cell(&mut live, &vote_fee);
    live.cells.remove(&vote_fee).unwrap();
    require_unavailable(
        &live,
        "vote_b with compatible State",
        &rebased_vote,
        "input",
        &vote_fee,
    );
    let rebased_vote = replace_input(&rebased_vote, 1, new_fee);
    assert_eq!(
        rebased_vote.witnesses().as_slice(),
        txs[1].witnesses().as_slice()
    );
    submit(
        &mut live,
        "B vote with replacement State and fee",
        &rebased_vote,
        FEE,
    )
    .unwrap();

    submit(&mut live, "select_a", &txs[2], FEE).unwrap();
    require_unavailable(&live, "select_b", &txs[3], "input", &point(&txs[1], 0));
    let rebased_selection = replace_input(&txs[3], 0, point(&rebased_vote, 0));
    let fee = txs[3].inputs().get(1).unwrap().previous_output();
    let new_fee = copy_live_cell(&mut live, &fee);
    live.cells.remove(&fee).unwrap();
    require_unavailable(
        &live,
        "select_b with revised vote",
        &rebased_selection,
        "input",
        &fee,
    );
    let rebased_selection = replace_input(&rebased_selection, 1, new_fee);
    assert_eq!(
        rebased_selection.witnesses().as_slice(),
        txs[3].witnesses().as_slice()
    );
    verify_selection_maturity(&live, &rebased_selection, 101);
    submit(
        &mut live,
        "B selection with replacement vote output and fee",
        &rebased_selection,
        FEE,
    )
    .unwrap();

    require_unavailable(&live, "joint", &txs[4], "input", &point(&txs[3], 0));
    let rebased_joint = replace_input(&txs[4], 1, point(&rebased_selection, 0));
    assert_eq!(
        rebased_joint.witnesses().as_slice(),
        txs[4].witnesses().as_slice()
    );
    assert_ne!(rebased_joint.hash(), txs[4].hash());
    requires_rejection(
        &live,
        "joint with rebuilt B selection",
        &rebased_joint,
        ScriptError::ParticipantWitnessEncoding,
    );
}

#[test]
#[ignore = "requires built RISC-V scripts"]
fn factory_rejects_replacement_vaults_in_the_prepared_dispute_and_joint_chain() {
    let (mut live, txs) = planned();
    for (i, tx) in txs[..5].iter().enumerate() {
        let mut changed = live.clone();
        if i < 4 {
            let original = tx.cell_deps().get(0).unwrap().out_point();
            let replacement = copy_live_cell(&mut changed, &original);
            changed.cells.remove(&original).unwrap();
            require_unavailable(&changed, STAGES[i], tx, "cell dependency", &original);
            let mut frame = witness_frame(STAGES[i], tx, false).unwrap().to_vec();
            let manifest_length = u32::from_le_bytes(frame[16..20].try_into().unwrap()) as usize;
            let start = 24 + manifest_length;
            assert_eq!(&frame[start..start + 36], original.as_slice());
            frame[start..start + 36].copy_from_slice(replacement.as_slice());
            let candidate = with_input_frame(&replace_dep(tx, 0, replacement), frame);
            requires_rejection(
                &changed,
                STAGES[i],
                &candidate,
                ScriptError::FactoryMultiAssetPartitionMismatch,
            );
        } else {
            for index in [2, 3] {
                let mut changed = live.clone();
                let original = tx.inputs().get(index).unwrap().previous_output();
                let replacement = copy_live_cell(&mut changed, &original);
                changed.cells.remove(&original).unwrap();
                require_unavailable(&changed, "joint", tx, "input", &original);
                let candidate = replace_input(tx, index, replacement);
                requires_rejection(
                    &changed,
                    "joint with replacement Vault",
                    &candidate,
                    ScriptError::FactoryMultiAssetPartitionMismatch,
                );
            }
        }
        submit(&mut live, STAGES[i], tx, FEE).unwrap();
    }
}

#[test]
#[ignore = "requires built RISC-V scripts"]
fn factory_code_dependency_replacement_requires_only_the_applicable_signers() {
    let (mut live, txs) = planned();
    for (i, (stage, tx)) in STAGES.into_iter().zip(&txs).enumerate() {
        let type_code_hash = tx
            .outputs()
            .get(0)
            .unwrap()
            .type_()
            .to_opt()
            .unwrap()
            .code_hash();
        let (index, old_dep) = tx
            .cell_deps_iter()
            .enumerate()
            .find(|(_, dep)| {
                let (_, data) = &live.cells[&dep.out_point()];
                CellOutput::calc_data_hash(data) == type_code_hash
            })
            .unwrap();
        let original = old_dep.out_point();
        let mut changed = live.clone();
        let replacement = copy_live_cell(&mut changed, &original);
        changed.cells.remove(&original).unwrap();
        require_unavailable(&changed, stage, tx, "cell dependency", &original);
        let candidate = replace_dep(tx, index, replacement);
        assert_ne!(candidate.hash(), tx.hash());
        assert_eq!(candidate.witnesses().as_slice(), tx.witnesses().as_slice());
        match i {
            0..=3 => submit(&mut changed, stage, &candidate, FEE).unwrap(),
            4 => {
                requires_rejection(
                    &changed,
                    stage,
                    &candidate,
                    ScriptError::ParticipantWitnessEncoding,
                );
                let mut changed = live.clone();
                let original = tx.inputs().get(4).unwrap().previous_output();
                let replacement = copy_live_cell(&mut changed, &original);
                changed.cells.remove(&original).unwrap();
                require_unavailable(&changed, stage, tx, "input", &original);
                let candidate = replace_input(tx, 4, replacement);
                requires_rejection(
                    &changed,
                    "joint with replacement fee",
                    &candidate,
                    ScriptError::ParticipantWitnessEncoding,
                );
            }
            _ => {
                requires_rejection(
                    &changed,
                    stage,
                    &candidate,
                    ScriptError::ParticipantWitnessEncoding,
                );
                let mut frame = witness_frame(stage, &candidate, false).unwrap().to_vec();
                // Only this beneficiary signs the rebuilt withdrawal.
                let key = signing_key([9, 7][i - 5]);
                frame[79..143].copy_from_slice(&signature(&key, &candidate.hash().unpack()));
                let signed = with_input_frame(&candidate, frame);
                submit(&mut changed, stage, &signed, 0).unwrap();
            }
        }
        submit(&mut live, stage, tx, if i < 5 { FEE } else { 0 }).unwrap();
    }
}

#[test]
#[ignore = "requires built RISC-V scripts"]
fn factory_withdrawal_rebuilds_after_another_beneficiary_spends_the_pair() {
    let (mut live, txs) = planned();
    for (stage, tx) in STAGES.into_iter().zip(&txs[..5]) {
        submit(&mut live, stage, tx, FEE).unwrap();
    }
    let joint = &txs[4];
    let alice_withdrawal = &txs[6];
    let alice_frame = witness_frame("withdraw_alice", alice_withdrawal, false).unwrap();
    let evidence = factory::FactoryClaimRegistryRecoveryWitness::parse(&alice_frame).unwrap();
    let old = evidence.old_registry();
    let records: [[u8; factory::FACTORY_CLAIM_REGISTRY_RECORD_LEN]; 2] =
        std::array::from_fn(|index| old.record(index).unwrap().try_into().unwrap());
    let encoded = |records| factory::encode_claim_registry(records).unwrap();
    let before = MultiAssetManifest::decode(evidence.old_manifest().as_bytes()).unwrap();
    let vault_lock = joint.outputs().get(3).unwrap().lock();

    let mut other_paid = records;
    other_paid[1][105..113].copy_from_slice(&OTHER[1].to_le_bytes());
    let mut after_other = before.clone();
    after_other.vaults[0].value.business_ckb -= OTHER[1];
    let other_lock = deploy_always_success_with_args(&mut live, Bytes::from(vec![0x92]));
    let other = build_registry_withdrawal(
        &mut live,
        &vault_lock,
        (joint, 1),
        (joint, 3),
        ROOTS[1],
        &encoded(&records),
        &encoded(&other_paid),
        &before,
        &after_other,
        1,
        &other_lock,
        &signing_key(10),
        OTHER[1],
    );
    submit(&mut live, "other B beneficiary withdraws first", &other, 0).unwrap();
    require_unavailable(
        &live,
        "withdraw_alice",
        alice_withdrawal,
        "input",
        &point(joint, 1),
    );
    assert!(live.get_cell(&point(joint, 3)).is_none());
    assert_live_output(&live, &other, 0);
    assert_live_output(&live, &other, 1);

    let mut both_paid = other_paid;
    both_paid[0][105..113].copy_from_slice(&TRADED.to_le_bytes());
    let mut after_alice = after_other.clone();
    after_alice.vaults[0].value.business_ckb -= TRADED;
    let alice_lock = alice_withdrawal.outputs().get(2).unwrap().lock();
    let rebuilt = build_registry_withdrawal(
        &mut live,
        &vault_lock,
        (&other, 0),
        (&other, 1),
        ROOTS[1],
        &encoded(&other_paid),
        &encoded(&both_paid),
        &after_other,
        &after_alice,
        0,
        &alice_lock,
        &signing_key(7),
        TRADED,
    );
    let mut stale = witness_frame("rebuilt withdrawal", &rebuilt, false)
        .unwrap()
        .to_vec();
    stale[79..143].copy_from_slice(evidence.signature());
    requires_rejection(
        &live,
        "rebuilt withdrawal with old Alice signature",
        &with_input_frame(&rebuilt, stale),
        ScriptError::ParticipantWitnessEncoding,
    );
    submit(
        &mut live,
        "Alice only signs her rebuilt withdrawal",
        &rebuilt,
        0,
    )
    .unwrap();
    assert_eq!(
        state_header(&state_data(&rebuilt, 0)).claim_registry_outstanding(),
        Some(0)
    );
    assert_eq!(after_alice.vaults[0].value.business_ckb, 0);
    assert_eq!(
        u64::from(rebuilt.outputs().get(2).unwrap().capacity()),
        TRADED
    );

    // B's competing withdrawal and rebuild never touched A's pair.
    submit(
        &mut live,
        "Bob's original withdrawal remains valid",
        &txs[5],
        0,
    )
    .unwrap();
    assert_eq!(
        state_header(&state_data(&txs[5], 0)).claim_registry_outstanding(),
        Some(OTHER[0])
    );
}
