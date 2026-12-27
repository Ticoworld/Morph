use super::*;
use ckb_testtool::ckb_types::core::Capacity;

const CKB: u64 = 100_000_000;
const INITIAL: [u64; 2] = [300 * CKB, 400 * CKB];
const UNRELATED: u64 = 200 * CKB;
const EXCHANGED: [u64; 2] = [75 * CKB, 125 * CKB];
const OWNERS: [u8; 2] = [7, 11];
const OTHERS: [u8; 2] = [9, 13];
type Record = [u8; factory::FACTORY_CLAIM_REGISTRY_RECORD_LEN];

fn setup_exchange() -> Plan {
    setup_pair(true, INITIAL, [UNRELATED; 2], OWNERS, OTHERS)
}

fn post_records(plan: &Plan, side: usize) -> [Record; 3] {
    let original = factory::FactoryClaimRegistry::parse(&plan.original[side]).unwrap();
    let mut retained: Record = original.record(0).unwrap().try_into().unwrap();
    let unrelated = original.record(1).unwrap().try_into().unwrap();
    let mut recipient = retained;
    retained[97..105].copy_from_slice(&(INITIAL[side] - EXCHANGED[side]).to_le_bytes());
    recipient[..32].fill(0x33);
    recipient[32..64].copy_from_slice(plan.locks[1 - side].calc_script_hash().as_slice());
    recipient[64..97].copy_from_slice(&pubkey(&signing_key(OWNERS[1 - side])));
    recipient[97..105].copy_from_slice(&EXCHANGED[side].to_le_bytes());
    [retained, unrelated, recipient]
}

fn post_registries(plan: &Plan) -> [Vec<u8>; 2] {
    [0, 1].map(|side| factory::encode_claim_registry(&post_records(plan, side)).unwrap())
}

fn approval(plan: &Plan, after: &[Vec<u8>; 2], signers: [Option<u8>; 2]) -> Bytes {
    let mut terms = factory::PORTABLE_PARTIAL_EXCHANGE_MAGIC.to_vec();
    for (side, registry) in after.iter().enumerate() {
        terms.extend_from_slice(&[0, 2]);
        terms.extend_from_slice(&plan.original[side]);
        terms.extend_from_slice(registry);
        terms.extend_from_slice(&plan.manifest[side].encode().unwrap());
    }
    let [a, b] = plan.states.each_ref().map(|tx| data(tx, 0));
    let types = plan.states.each_ref().map(|tx| {
        tx.outputs()
            .get(0)
            .unwrap()
            .type_()
            .to_opt()
            .unwrap()
            .calc_script_hash()
            .unpack()
    });
    let digest = factory::portable_partial_exchange_digest(
        &types,
        [
            &factory::FactoryMultiAssetStateHeader::parse(&a).unwrap(),
            &factory::FactoryMultiAssetStateHeader::parse(&b).unwrap(),
        ],
        &terms,
    );
    for signer in signers {
        terms.extend_from_slice(
            &signer
                .map(|seed| signature(&signing_key(seed), &digest))
                .unwrap_or([0; 64]),
        );
    }
    assert_eq!(terms.len(), factory::PORTABLE_PARTIAL_EXCHANGE_WITNESS_LEN);
    terms.into()
}

fn accept(live: &mut Context, tx: &TransactionView, fee: u64, label: &str) {
    for (cell, bytes) in tx.outputs_with_data_iter() {
        assert!(u64::from(cell.capacity()) >= occupied(&cell, bytes.len()));
    }
    apply(live, tx, fee, label);
    eprintln!("{label} bytes={}", tx.data().as_slice().len());
}

fn occupied(cell: &CellOutput, data_len: usize) -> u64 {
    cell.occupied_capacity(Capacity::bytes(data_len).unwrap())
        .unwrap()
        .as_u64()
}

fn reject(live: &Context, tx: &TransactionView, expected: ScriptError, label: &str) {
    assert!(tx.input_pts_iter().all(|p| live.get_cell(&p).is_some()));
    assert!(
        tx.cell_deps_iter()
            .all(|dep| live.get_cell(&dep.out_point()).is_some())
    );
    let err = live.verify_tx(tx, 200_000_000).unwrap_err();
    let script = err
        .root_cause()
        .downcast_ref::<ckb_testtool::ckb_script::TransactionScriptError>()
        .unwrap();
    assert!(
        matches!(script.script_error(),
        ckb_testtool::ckb_script::ScriptError::ValidationFailure(_, code) if *code == expected as i8),
        "{label}: {err}"
    );
    eprintln!("{label}: {expected:?}");
}

#[test]
#[ignore = "requires built RISC-V scripts"]
fn factory_partial_exchange_rejects_incomplete_or_incompatible_legs() {
    let mut plan = setup_exchange();
    let sources = plan.states.clone();
    let source = [(&sources[0], 0), (&sources[1], 0)];
    let after = post_registries(&plan);
    let fee = fee_cell(&mut plan.live, &plan.fee_lock);
    let frame = approval(&plan, &after, [Some(OWNERS[0]), None]);
    let tx = exchange(&mut plan, source, &after, fee.clone(), frame);
    reject(
        &plan.live,
        &tx,
        ScriptError::ParticipantWitnessEncoding,
        "missing Carol approval",
    );
    let frame = approval(&plan, &after, OWNERS.map(Some));
    let tx = exchange(&mut plan, source, &after, fee.clone(), frame);
    let one_leg = tx
        .as_advanced_builder()
        .set_inputs(vec![
            tx.inputs().get(0).unwrap(),
            tx.inputs().get(2).unwrap(),
        ])
        .build();
    reject(
        &plan.live,
        &one_leg,
        ScriptError::FactoryMultiAssetPartitionMismatch,
        "missing second State input",
    );

    let mut tampered = after.clone();
    let mut redirected = post_records(&plan, 1);
    redirected[2][32..64].copy_from_slice(plan.other_locks[1].calc_script_hash().as_slice());
    tampered[1] = factory::encode_claim_registry(&redirected).unwrap();
    let signed = approval(&plan, &tampered, OWNERS.map(Some));
    let tx = exchange(&mut plan, source, &tampered, fee.clone(), signed);
    reject(
        &plan.live,
        &tx,
        ScriptError::FactoryMultiAssetPartitionMismatch,
        "wrong reciprocal payout lock",
    );

    let mut changed = post_records(&plan, 1);
    changed[0][97..105].copy_from_slice(&(274 * CKB).to_le_bytes());
    changed[1][97..105].copy_from_slice(&(201 * CKB).to_le_bytes());
    tampered[1] = factory::encode_claim_registry(&changed).unwrap();
    let signed = approval(&plan, &tampered, OWNERS.map(Some));
    let tx = exchange(&mut plan, source, &tampered, fee, signed);
    reject(
        &plan.live,
        &tx,
        ScriptError::FactoryMultiAssetPartitionMismatch,
        "second leg changes David despite conserved total",
    );
}

#[test]
#[ignore = "requires built RISC-V scripts"]
fn factory_partial_exchange_reuses_rights_and_retires_without_spending_vaults_at_exchange() {
    let mut plan = setup_exchange();
    let sources = plan.states.clone();
    let source = [(&sources[0], 0), (&sources[1], 0)];
    let vault_points = plan.vaults.each_ref().map(|tx| point(tx, 1));
    let vaults = vault_points
        .each_ref()
        .map(|p| plan.live.get_cell(p).unwrap());
    for side in 0..2 {
        assert_eq!(
            u64::from(vaults[side].0.capacity()),
            INITIAL[side] + UNRELATED + 400 * CKB
        );
        eprintln!(
            "Factory {side}: Vault occupied={} State occupied={}",
            occupied(&vaults[side].0, 0),
            occupied(
                &sources[side].outputs().get(0).unwrap(),
                data(&sources[side], 0).len()
            )
        );
    }
    let after = post_registries(&plan);
    let frame = approval(&plan, &after, OWNERS.map(Some));
    let agreement_len = frame.len();
    let fee = fee_cell(&mut plan.live, &plan.fee_lock);
    let first = exchange(&mut plan, source, &after, fee.clone(), frame.clone());
    let fee_spend = plan.live.complete_tx(
        TransactionBuilder::default()
            .input(CellInput::new(fee, 0))
            .output(fee_change(&plan.fee_lock))
            .output_data(Bytes::new().pack())
            .build(),
    );
    accept(
        &mut plan.live,
        &fee_spend,
        FEE,
        "competing synthetic fee spend",
    );
    let fee = fee_cell(&mut plan.live, &plan.fee_lock);
    let swapped = exchange(&mut plan, source, &after, fee, frame);
    assert_ne!(swapped.hash(), first.hash());
    assert_eq!(swapped.witnesses().as_slice(), first.witnesses().as_slice());
    accept(&mut plan.live, &swapped, FEE, "75 for 125 partial exchange");
    eprintln!("retained protocol approval frame bytes={agreement_len}");
    assert_eq!(swapped.outputs().len(), 3);
    for side in 0..2 {
        assert!(!swapped.input_pts_iter().any(|p| p == vault_points[side]));
        assert_eq!(
            swapped.cell_deps().get(side).unwrap().out_point(),
            vault_points[side]
        );
        assert_eq!(
            plan.live.get_cell(&vault_points[side]),
            Some(vaults[side].clone())
        );
        let raw = data(&swapped, side);
        let state = factory::FactoryMultiAssetStateHeader::parse(&raw).unwrap();
        let original_raw = data(&sources[side], 0);
        let old = factory::FactoryMultiAssetStateHeader::parse(&original_raw).unwrap();
        assert_eq!(
            state.participants_commitment(),
            old.participants_commitment()
        );
        assert_eq!(state.outpoint_root(), old.outpoint_root());
        let registry = factory::FactoryClaimRegistry::parse(&after[side]).unwrap();
        assert_eq!(
            state.claim_registry_root(),
            Some(registry.commitment().as_slice())
        );
        assert_eq!(
            [0, 1, 2].map(|i| read_u64(registry.record(i).unwrap(), 97)),
            [INITIAL[side] - EXCHANGED[side], UNRELATED, EXCHANGED[side]]
        );
        assert_eq!(
            registry.record(1).unwrap(),
            factory::FactoryClaimRegistry::parse(&plan.original[side])
                .unwrap()
                .record(1)
                .unwrap()
        );
    }

    // Alternate continuation: the new holders swap their acquired records
    // back with fresh approvals under the existing whole-claim operation.
    let returned = [0, 1].map(|side| {
        let mut records = post_records(&plan, side);
        let previous_owner: [u8; 65] = records[0][32..97].try_into().unwrap();
        records[2][32..97].copy_from_slice(&previous_owner);
        factory::encode_claim_registry(&records).unwrap()
    });
    let current = [(&swapped, 0), (&swapped, 1)];
    let frame = exchange_agreement(&plan, current, &after, &returned, [OWNERS[1], OWNERS[0]]);
    let fee = fee_cell(&mut plan.live, &plan.fee_lock);
    let reuse = exchange(&mut plan, current, &returned, fee, frame);
    let mut alternate = plan.live.clone();
    accept(
        &mut alternate,
        &reuse,
        FEE,
        "new owners re-exchange acquired rights",
    );
    for side in 0..2 {
        assert_eq!(
            alternate.get_cell(&vault_points[side]),
            Some(vaults[side].clone())
        );
        finish_factory(&mut plan, side, &swapped, &after[side]);
    }
}

fn finish_factory(plan: &mut Plan, side: usize, swapped: &TransactionView, after: &[u8]) {
    let mut state = governed_from(
        &mut plan.live,
        (swapped, side),
        &point(&plan.vaults[side], 1),
        &plan.manifest[side],
        after,
        side,
        [0x73; 32],
    );
    accept(
        &mut plan.live,
        &state,
        0,
        "ordinary governance preserves three claims",
    );
    let mut vault = plan.vaults[side].clone();
    let mut manifest = plan.manifest[side].clone();
    let mut registry = after.to_vec();
    for (index, amount, seed, lock) in [
        (2, EXCHANGED[side], OWNERS[1 - side], &plan.locks[1 - side]),
        (
            0,
            INITIAL[side] - EXCHANGED[side],
            OWNERS[side],
            &plan.locks[side],
        ),
        (1, UNRELATED, OTHERS[side], &plan.other_locks[side]),
    ] {
        let settled = paid_record(&registry, index, amount);
        let mut next = manifest.clone();
        next.vaults[0].value.business_ckb -= amount;
        let withdrawal = build_registry_withdrawal(
            &mut plan.live,
            &vault.outputs().get(1).unwrap().lock(),
            (&state, 0),
            (&vault, 1),
            ROOTS[side],
            &registry,
            &settled,
            &manifest,
            &next,
            index as u16,
            lock,
            &signing_key(seed),
            amount,
        );
        accept(
            &mut plan.live,
            &withdrawal,
            0,
            "independent beneficiary withdrawal",
        );
        let payout = withdrawal.outputs().get(2).unwrap();
        assert_eq!(payout.lock(), *lock);
        assert_eq!(u64::from(payout.capacity()), amount);
        assert_eq!(
            u64::from(withdrawal.outputs().get(1).unwrap().capacity()),
            next.vaults[0].value.business_ckb + 400 * CKB
        );
        state = bind(&mut plan.live, &withdrawal, 0, 1, &next);
        accept(&mut plan.live, &state, 0, "bind residual Vault");
        vault = withdrawal;
        manifest = next;
        registry = settled;
    }
    assert_eq!(manifest.vaults[0].value.business_ckb, 0);
    assert_eq!(
        factory::FactoryClaimRegistry::parse(&registry)
            .unwrap()
            .aggregate()
            .unwrap(),
        0
    );
    let members = [0xc1 + 2 * side as u8, 0xc2 + 2 * side as u8]
        .map(|tag| deploy_always_success_with_args(&mut plan.live, Bytes::from(vec![tag])));
    let (body, terms) = reserve_exit(
        &mut plan.live,
        (&state, &vault),
        &manifest,
        &registry,
        &plan.fee_lock,
        &members,
    );
    let retirement = approve_exit(&body, &terms, 1 + 2 * side as u8);
    accept(
        &mut plan.live,
        &retirement,
        FEE,
        "roster-authorized terminal exit",
    );
    assert_eq!(
        [0, 1, 2].map(|i| u64::from(retirement.outputs().get(i).unwrap().capacity())),
        [200 * CKB, 200 * CKB, CELL_CAPACITY]
    );
}
