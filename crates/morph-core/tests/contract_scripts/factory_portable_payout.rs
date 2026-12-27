use super::*;

#[path = "factory_partial_exchange.rs"]
mod partial_exchange;
#[path = "factory_partial_transfer.rs"]
mod partial_transfer;

const TRADE: u64 = 10_000_000_000;
const OTHER: [u64; 2] = [15_000_000_000, 25_000_000_000];
const ROOTS: [[u8; 32]; 2] = [[0xa5; 32], [0xb5; 32]];
const FEE: u64 = 10_000;

struct Plan {
    live: Context,
    states: [TransactionView; 2],
    vaults: [TransactionView; 2],
    locks: [Script; 2],
    other_locks: [Script; 2],
    fee_lock: Script,
    original: [Vec<u8>; 2],
    paid: [Vec<u8>; 2],
    manifest: [MultiAssetManifest; 2],
    residual: [MultiAssetManifest; 2],
    copies: [Bytes; 2],
}

fn apply(live: &mut Context, tx: &TransactionView, fee: u64, label: &str) {
    let inputs: u64 = tx
        .input_pts_iter()
        .map(|point| {
            let (cell, _) = live
                .get_cell(&point)
                .unwrap_or_else(|| panic!("{label}: unavailable {point}"));
            u64::from(cell.capacity())
        })
        .sum();
    assert_eq!(inputs - tx.outputs_capacity().unwrap().as_u64(), fee);
    assert!(
        tx.cell_deps_iter()
            .all(|dep| live.get_cell(&dep.out_point()).is_some())
    );
    let cycles = live
        .verify_tx(tx, 200_000_000)
        .unwrap_or_else(|err| panic!("{label}: {err}"));
    for point in tx.input_pts_iter() {
        live.cells.remove(&point).unwrap();
    }
    materialise(live, tx);
    eprintln!("{label} cycles={cycles} fee_shannons={fee}");
}

fn fee_cell(live: &mut Context, lock: &Script) -> OutPoint {
    live.create_cell(
        CellOutput::new_builder()
            .capacity(CELL_CAPACITY + FEE)
            .lock(lock.clone())
            .build(),
        Bytes::new(),
    )
}

fn fee_change(lock: &Script) -> CellOutput {
    CellOutput::new_builder()
        .capacity(CELL_CAPACITY)
        .lock(lock.clone())
        .build()
}

fn output_witness(tx: &TransactionView, frame: Bytes) -> TransactionView {
    tx.as_advanced_builder()
        .set_witnesses(vec![
            WitnessArgs::new_builder()
                .output_type(Some(frame).pack())
                .build()
                .as_bytes()
                .pack(),
        ])
        .build()
}

fn data(tx: &TransactionView, index: usize) -> Bytes {
    tx.outputs_data().get(index).unwrap().raw_data()
}

fn setup(portable: bool) -> Plan {
    setup_amounts(portable, [TRADE; 2])
}

fn setup_amounts(portable: bool, amounts: [u64; 2]) -> Plan {
    setup_pair(portable, amounts, OTHER, [7, 9], [8, 10])
}

fn setup_pair(
    portable: bool,
    amounts: [u64; 2],
    unrelated: [u64; 2],
    owners: [u8; 2],
    others: [u8; 2],
) -> Plan {
    let keys = owners.map(signing_key);
    let other = others.map(signing_key);
    let mut live = Context::default();
    let [alice, bob, other_a, other_b] = [0x81, 0x91, 0x82, 0x92]
        .map(|tag| deploy_always_success_with_args(&mut live, Bytes::from(vec![tag])));
    let locks = [alice, bob];
    let other_locks = [other_a, other_b];
    let registry = |side: usize, owner: usize, settled: u64| {
        claim_registry_two_settled(
            [0x11; 32],
            locks[owner].calc_script_hash().unpack(),
            &keys[owner],
            amounts[side],
            settled,
            [0x22; 32],
            other_locks[side].calc_script_hash().unpack(),
            &other[side],
            unrelated[side],
            0,
        )
    };
    let original = [0, 1].map(|side| registry(side, side, 0));
    let paid = [0, 1].map(|side| registry(side, 1 - side, amounts[side]));
    let factories = [0, 1].map(|side| {
        build_factory_profile_with_delay_and_claim(
            0,
            true,
            1,
            false,
            2,
            false,
            None,
            Some(ROOTS[side]),
            None,
            Some((original[side].clone(), amounts[side] + unrelated[side], 2)),
            None,
            None,
            portable,
            1 + 2 * side as u8,
        )
    });
    for fixture in &factories {
        for (point, (cell, data)) in &fixture.template.context.cells {
            live.create_cell_with_out_point(point.clone(), cell.clone(), data.clone());
        }
        for tx in [&fixture.root, &fixture.active] {
            for i in 0..tx.outputs().len() {
                live.cells.remove(&point(tx, i)).unwrap();
            }
        }
    }
    for fixture in &factories {
        apply(&mut live, &fixture.root, FEE, "fund");
        apply(&mut live, &fixture.active, FEE, "activate");
    }
    let manifest = factories.each_ref().map(|f| f.plan.source.clone());
    let residual = [0, 1].map(|side| {
        let mut residual = manifest[side].clone();
        residual.vaults[0].value.business_ckb -= amounts[side];
        residual
    });
    let states = factories.each_ref().map(|f| f.active.clone());
    let vaults = factories.each_ref().map(|f| f.root.clone());
    let fee_lock = factories[0].template.locks[0].clone();
    let mut terms = factory::PORTABLE_PAYOUT_MAGIC.to_vec();
    for side in 0..2 {
        terms.extend_from_slice(&original[side]);
        terms.extend_from_slice(&paid[side]);
        terms.extend_from_slice(&manifest[side].encode().unwrap());
        terms.extend_from_slice(&residual[side].encode().unwrap());
    }
    let [a, b] = states.each_ref().map(|tx| data(tx, 0));
    let digest = factory::portable_payout_digest(
        &factories[0].factory_type.calc_script_hash().unpack(),
        &factory::FactoryMultiAssetStateHeader::parse(&a).unwrap(),
        &factories[1].factory_type.calc_script_hash().unpack(),
        &factory::FactoryMultiAssetStateHeader::parse(&b).unwrap(),
        &terms,
    );
    for key in keys {
        terms.extend_from_slice(&signature(&key, &digest));
    }
    assert_eq!(terms.len(), factory::PORTABLE_PAYOUT_WITNESS_LEN);
    // Two retained serialized copies. The caller receives approvals, not keys.
    let copies = [Bytes::from(terms.clone()), Bytes::from(terms)];
    Plan {
        live,
        states,
        vaults,
        locks,
        other_locks,
        fee_lock,
        original,
        paid,
        manifest,
        residual,
        copies,
    }
}

fn renewal(plan: &mut Plan, side: usize, fee: OutPoint) -> TransactionView {
    let state = &plan.states[side];
    let vault = &plan.vaults[side];
    let mut output = data(state, 0).to_vec();
    output[270..302].fill(0);
    let unsigned = plan.live.complete_tx(
        TransactionBuilder::default()
            .input(CellInput::new(point(state, 0), 0))
            .input(CellInput::new(point(vault, 1), 0))
            .input(CellInput::new(fee, 0))
            .output(state.outputs().get(0).unwrap())
            .output_data(Bytes::from(output).pack())
            .output(vault.outputs().get(1).unwrap())
            .output_data(Bytes::new().pack())
            .output(fee_change(&plan.fee_lock))
            .output_data(Bytes::new().pack())
            .build(),
    );
    let manifest = plan.manifest[side].encode().unwrap();
    let digest = factory::portable_renewal_digest(&unsigned.hash().unpack(), &manifest);
    let mut witness = factory::PORTABLE_RENEWAL_MAGIC.to_vec();
    witness.extend_from_slice(&manifest);
    witness.extend_from_slice(
        &encode_factory_all_participant_signatures(&factory_auth_at(
            &digest,
            2,
            1 + 2 * side as u8,
        ))
        .unwrap(),
    );
    output_witness(&unsigned, Bytes::from(witness))
}

fn bind(
    live: &mut Context,
    source: &TransactionView,
    si: usize,
    vi: usize,
    manifest: &MultiAssetManifest,
) -> TransactionView {
    let mut output = data(source, si).to_vec();
    let vault = MultiAssetOutPoint {
        tx_hash: source.hash().unpack(),
        index: vi as u32,
    };
    output[270..302]
        .copy_from_slice(&multi_asset_outpoint_commitment(manifest, &[vault.clone()]).unwrap());
    live.complete_tx(
        TransactionBuilder::default()
            .input(CellInput::new(point(source, si), 0))
            .output(source.outputs().get(si).unwrap())
            .output_data(Bytes::from(output).pack())
            .cell_dep(CellDep::new_builder().out_point(point(source, vi)).build())
            .witness(
                fs_witness(
                    factory::FACTORY_STATE_WITNESS_ACTIVATE,
                    manifest,
                    &[vault],
                    &[],
                )
                .pack(),
            )
            .build(),
    )
}

fn payout(plan: &mut Plan, fee: OutPoint, agreement: Bytes) -> TransactionView {
    let mut builder = TransactionBuilder::default();
    for tx in &plan.states {
        builder = builder.input(CellInput::new(point(tx, 0), 0));
    }
    for tx in &plan.vaults {
        builder = builder.input(CellInput::new(point(tx, 1), 0));
    }
    builder = builder.input(CellInput::new(fee, 0));
    for side in 0..2 {
        let state = &plan.states[side];
        let mut fields = factory::FactoryMultiAssetStateHeader::parse(&data(state, 0))
            .unwrap()
            .fields();
        fields.update_number += 1;
        fields.outpoint_root = [0; 32];
        fields.content_root = plan.residual[side].commitment().unwrap();
        let registry = factory::FactoryClaimRegistry::parse(&plan.paid[side]).unwrap();
        let raw = fields
            .encode_with_claim_registry(
                &ROOTS[side],
                &registry.commitment(),
                registry.aggregate().unwrap(),
                registry.count() as u8,
            )
            .unwrap();
        builder = builder
            .output(state.outputs().get(0).unwrap())
            .output_data(Bytes::from(raw).pack());
    }
    for side in 0..2 {
        let cell = plan.vaults[side]
            .outputs()
            .get(1)
            .unwrap()
            .as_builder()
            .capacity(plan.residual[side].vaults[0].value.capacity().unwrap())
            .build();
        builder = builder.output(cell).output_data(Bytes::new().pack());
    }
    for lock in plan.locks.iter().rev() {
        builder = builder
            .output(
                CellOutput::new_builder()
                    .lock(lock.clone())
                    .capacity(TRADE)
                    .build(),
            )
            .output_data(Bytes::new().pack());
    }
    let tx = plan.live.complete_tx(
        builder
            .output(fee_change(&plan.fee_lock))
            .output_data(Bytes::new().pack())
            .build(),
    );
    output_witness(&tx, agreement)
}

fn paid_record(registry: &[u8], index: usize, amount: u64) -> Vec<u8> {
    let registry = factory::FactoryClaimRegistry::parse(registry).unwrap();
    let mut records: Vec<[u8; factory::FACTORY_CLAIM_REGISTRY_RECORD_LEN]> = (0..registry.count())
        .map(|i| registry.record(i).unwrap().try_into().unwrap())
        .collect();
    records[index][105..113].copy_from_slice(&amount.to_le_bytes());
    factory::encode_claim_registry(&records).unwrap()
}

fn exchange_agreement(
    plan: &Plan,
    source: [(&TransactionView, usize); 2],
    before: &[Vec<u8>; 2],
    after: &[Vec<u8>; 2],
    owners: [u8; 2],
) -> Bytes {
    let mut terms = factory::PORTABLE_RIGHTS_EXCHANGE_MAGIC.to_vec();
    for side in 0..2 {
        let manifest = plan.manifest[side].encode().unwrap();
        terms.extend_from_slice(&before[side]);
        terms.extend_from_slice(&after[side]);
        terms.extend_from_slice(&manifest);
        terms.extend_from_slice(&manifest);
    }
    let types: [[u8; 32]; 2] = source.map(|(tx, index)| {
        tx.outputs()
            .get(index)
            .unwrap()
            .type_()
            .to_opt()
            .unwrap()
            .calc_script_hash()
            .unpack()
    });
    let [a, b] = source.map(|(tx, index)| data(tx, index));
    let digest = factory::portable_payout_digest(
        &types[0],
        &factory::FactoryMultiAssetStateHeader::parse(&a).unwrap(),
        &types[1],
        &factory::FactoryMultiAssetStateHeader::parse(&b).unwrap(),
        &terms,
    );
    for owner in owners {
        terms.extend_from_slice(&signature(&signing_key(owner), &digest));
    }
    terms.into()
}

fn exchange(
    plan: &mut Plan,
    source: [(&TransactionView, usize); 2],
    after: &[Vec<u8>; 2],
    fee: OutPoint,
    agreement: Bytes,
) -> TransactionView {
    let mut builder = TransactionBuilder::default();
    for side in 0..2 {
        let (state, index) = source[side];
        let mut fields = factory::FactoryMultiAssetStateHeader::parse(&data(state, index))
            .unwrap()
            .fields();
        fields.update_number += 1;
        let registry = factory::FactoryClaimRegistry::parse(&after[side]).unwrap();
        let next = fields
            .encode_with_claim_registry(
                &ROOTS[side],
                &registry.commitment(),
                registry.aggregate().unwrap(),
                registry.count() as u8,
            )
            .unwrap();
        builder = builder
            .input(CellInput::new(point(state, index), 0))
            .cell_dep(
                CellDep::new_builder()
                    .out_point(point(&plan.vaults[side], 1))
                    .build(),
            )
            .output(state.outputs().get(index).unwrap())
            .output_data(Bytes::from(next).pack());
    }
    let raw = plan.live.complete_tx(
        builder
            .input(CellInput::new(fee, 0))
            .output(fee_change(&plan.fee_lock))
            .output_data(Bytes::new().pack())
            .build(),
    );
    output_witness(&raw, agreement)
}

#[test]
#[ignore = "requires built RISC-V scripts"]
fn factory_state_only_exchange_keeps_vault_outpoints_and_rights_usable() {
    exchange_lifecycle([TRADE; 2]);
}

#[test]
#[ignore = "requires built RISC-V scripts"]
fn factory_state_only_exchange_unequal_ckb_and_terminal_lifecycle() {
    exchange_lifecycle([TRADE, TRADE + 2_500_000_000]);
}

fn retained_frame(agreement: &Bytes) -> Bytes {
    use std::{fs, io::Write};
    let dir = std::env::temp_dir().join(format!(
        "morph-rights-{}-{:?}",
        std::process::id(),
        std::thread::current().id(),
    ));
    fs::create_dir(&dir).unwrap();
    for owner in ["alice", "bob"] {
        let mut file = fs::File::create(dir.join(owner)).unwrap();
        file.write_all(agreement).unwrap();
        file.sync_all().unwrap();
    }
    let restored = fs::read(dir.join("alice")).unwrap();
    assert_eq!(restored, fs::read(dir.join("bob")).unwrap());
    for owner in ["alice", "bob"] {
        fs::remove_file(dir.join(owner)).unwrap();
    }
    fs::remove_dir(dir).unwrap();
    restored.into()
}

fn exchange_lifecycle(amounts: [u64; 2]) {
    let mut plan = setup_amounts(true, amounts);
    for side in 0..2 {
        let source = plan.states[side].clone();
        let vault = point(&plan.vaults[side], 1);
        let update = governed(
            &mut plan.live,
            &source,
            &vault,
            &plan.manifest[side],
            &plan.original[side],
            side,
            [0x61; 32],
        );
        apply(&mut plan.live, &update, 0, "governance before exchange");
        plan.states[side] = update;
    }
    let exchanged = plan
        .paid
        .each_ref()
        .map(|registry| paid_record(registry, 0, 0));
    let states = plan.states.clone();
    let source = [(&states[0], 0), (&states[1], 0)];
    let agreement = retained_frame(&exchange_agreement(
        &plan,
        source,
        &plan.original,
        &exchanged,
        [7, 9],
    ));
    let fee = fee_cell(&mut plan.live, &plan.fee_lock);
    let first = exchange(&mut plan, source, &exchanged, fee, agreement.clone());

    // Neither Bob nor either roster supplies a new signature. Alice replaces
    // the prepared fee wrapper while retaining both original owner approvals.
    plan.live
        .cells
        .remove(&first.inputs().get(2).unwrap().previous_output())
        .unwrap();
    let fee = fee_cell(&mut plan.live, &plan.fee_lock);
    let replacement = exchange(&mut plan, source, &exchanged, fee, agreement);
    assert_ne!(first.hash(), replacement.hash());
    assert_eq!(
        first.witnesses().as_slice(),
        replacement.witnesses().as_slice()
    );
    let packed = replacement.witnesses().get(0).unwrap().raw_data();
    let frame = WitnessArgs::from_slice(&packed)
        .unwrap()
        .output_type()
        .to_opt()
        .unwrap();
    let mut missing = frame.raw_data().to_vec();
    missing[factory::PORTABLE_PAYOUT_TERMS_LEN + 64..].fill(0);
    assert!(
        plan.live
            .verify_tx(&output_witness(&replacement, missing.into()), 200_000_000)
            .is_err()
    );
    let inputs: Vec<_> = replacement
        .inputs()
        .into_iter()
        .enumerate()
        .filter_map(|(i, input)| (i != 1).then_some(input))
        .collect();
    assert!(
        plan.live
            .verify_tx(
                &replacement.as_advanced_builder().set_inputs(inputs).build(),
                200_000_000
            )
            .is_err()
    );
    let vault_points = plan.vaults.each_ref().map(|tx| point(tx, 1));
    let vaults = vault_points
        .each_ref()
        .map(|p| plan.live.get_cell(p).unwrap());
    apply(
        &mut plan.live,
        &replacement,
        FEE,
        "state-only rights exchange",
    );
    assert_eq!(replacement.outputs().len(), 3);
    eprintln!(
        "exchange tx_bytes={} shannons={amounts:?}",
        replacement.data().as_slice().len()
    );
    for side in 0..2 {
        assert_eq!(
            plan.live.get_cell(&vault_points[side]),
            Some(vaults[side].clone())
        );
        let source = data(&plan.states[side], 0);
        let output = data(&replacement, side);
        let source = factory::FactoryMultiAssetStateHeader::parse(&source).unwrap();
        let output = factory::FactoryMultiAssetStateHeader::parse(&output).unwrap();
        assert_eq!(source.outpoint_root(), output.outpoint_root());
        assert_eq!(
            source.participants_commitment(),
            output.participants_commitment()
        );
        let original = factory::FactoryClaimRegistry::parse(&plan.original[side]).unwrap();
        let changed = factory::FactoryClaimRegistry::parse(&exchanged[side]).unwrap();
        assert_eq!(original.record(1).unwrap(), changed.record(1).unwrap());
    }
    let source = [(&replacement, 0), (&replacement, 1)];
    let original = plan.original.clone();
    // A separate continuation branch demonstrates reuse before either withdrawal.
    let reverse = exchange_agreement(&plan, source, &exchanged, &original, [9, 7]);
    let fee = fee_cell(&mut plan.live, &plan.fee_lock);
    let reverse = exchange(&mut plan, source, &original, fee, reverse);
    let mut continued = plan.live.clone();
    apply(
        &mut continued,
        &reverse,
        FEE,
        "new owners exchange their rights again",
    );
    for side in 0..2 {
        assert_eq!(
            continued.get_cell(&vault_points[side]),
            Some(vaults[side].clone())
        );
    }
    for side in 0..2 {
        let withdrawal = build_registry_withdrawal(
            &mut plan.live,
            &vaults[side].0.lock(),
            (&replacement, side),
            (&plan.vaults[side], 1),
            ROOTS[side],
            &exchanged[side],
            &plan.paid[side],
            &plan.manifest[side],
            &plan.residual[side],
            0,
            &plan.locks[1 - side],
            &signing_key([9, 7][side]),
            amounts[side],
        );
        apply(
            &mut plan.live,
            &withdrawal,
            0,
            "new rights holder withdraws independently",
        );
        assert_eq!(
            u64::from(withdrawal.outputs().get(2).unwrap().capacity()),
            amounts[side]
        );
        assert_eq!(
            plan.residual[side].vaults[0].value.business_ckb,
            OTHER[side]
        );
        finish_rights_lifecycle(&mut plan, side, &withdrawal);
    }
}

fn governed(
    context: &mut Context,
    source: &TransactionView,
    vault: &OutPoint,
    manifest: &MultiAssetManifest,
    registry: &[u8],
    side: usize,
    root: [u8; 32],
) -> TransactionView {
    governed_from(context, (source, 0), vault, manifest, registry, side, root)
}

fn governed_from(
    context: &mut Context,
    (source, index): (&TransactionView, usize),
    vault: &OutPoint,
    manifest: &MultiAssetManifest,
    registry: &[u8],
    side: usize,
    root: [u8; 32],
) -> TransactionView {
    let mut header = factory::FactoryMultiAssetStateHeader::parse(&data(source, index))
        .unwrap()
        .fields();
    header.update_number += 1;
    header.state_root = root;
    let registry = factory::FactoryClaimRegistry::parse(registry).unwrap();
    let output = header
        .encode_with_claim_registry(
            &ROOTS[side],
            &registry.commitment(),
            registry.aggregate().unwrap(),
            registry.count() as u8,
        )
        .unwrap();
    let body = context.complete_tx(
        TransactionBuilder::default()
            .input(CellInput::new(point(source, index), 0))
            .cell_dep(CellDep::new_builder().out_point(vault.clone()).build())
            .output(source.outputs().get(index).unwrap())
            .output_data(Bytes::from(output.clone()).pack())
            .build(),
    );
    let digest = factory::FactoryMultiAssetStateHeader::parse(&output)
        .unwrap()
        .update_signing_digest(&body.hash().unpack())
        .unwrap();
    let witness = fs_witness(
        factory::FACTORY_STATE_WITNESS_UPDATE,
        manifest,
        &[MultiAssetOutPoint {
            tx_hash: vault.tx_hash().unpack(),
            index: vault.index().unpack(),
        }],
        &factory_auth_at(&digest, 2, 1 + 2 * side as u8),
    );
    body.as_advanced_builder()
        .set_witnesses(vec![witness.pack()])
        .build()
}

fn finish_rights_lifecycle(plan: &mut Plan, side: usize, withdrawal: &TransactionView) {
    let residual = &plan.residual[side];
    let rebound = bind(&mut plan.live, withdrawal, 0, 1, residual);
    apply(&mut plan.live, &rebound, 0, "bind residual custody");
    let vault = point(withdrawal, 1);
    let updated = governed(
        &mut plan.live,
        &rebound,
        &vault,
        residual,
        &plan.paid[side],
        side,
        [0x62; 32],
    );
    apply(
        &mut plan.live,
        &updated,
        0,
        "governance after independent withdrawal",
    );
    let settled = paid_record(&plan.paid[side], 1, OTHER[side]);
    let mut reserve = residual.clone();
    reserve.vaults[0].value.business_ckb = 0;
    let other = build_registry_withdrawal(
        &mut plan.live,
        &withdrawal.outputs().get(1).unwrap().lock(),
        (&updated, 0),
        (withdrawal, 1),
        ROOTS[side],
        &plan.paid[side],
        &settled,
        residual,
        &reserve,
        1,
        &plan.other_locks[side],
        &signing_key([8, 10][side]),
        OTHER[side],
    );
    apply(
        &mut plan.live,
        &other,
        0,
        "unrelated beneficiary withdrawal",
    );
    let rebound = bind(&mut plan.live, &other, 0, 1, &reserve);
    apply(&mut plan.live, &rebound, 0, "bind reserve-only custody");
    let members = [plan.fee_lock.clone(), plan.other_locks[side].clone()];
    let (body, terms) = reserve_exit(
        &mut plan.live,
        (&rebound, &other),
        &reserve,
        &settled,
        &plan.fee_lock,
        &members,
    );
    let exit = approve_exit(&body, &terms, 1 + 2 * side as u8);
    apply(&mut plan.live, &exit, FEE, "terminal retirement");
    assert_eq!(
        u64::from(exit.outputs().get(0).unwrap().capacity()),
        20_000_000_000
    );
    assert_eq!(
        u64::from(exit.outputs().get(1).unwrap().capacity()),
        20_000_000_000
    );
}

fn reserve_exit(
    live: &mut Context,
    (state, vault): (&TransactionView, &TransactionView),
    manifest: &MultiAssetManifest,
    registry: &[u8],
    fee_lock: &Script,
    members: &[Script; 2],
) -> (TransactionView, Vec<u8>) {
    let fee = fee_cell(live, fee_lock);
    let reserve = manifest.vaults[0].value.reserve;
    let carrier: u64 = state.outputs().get(0).unwrap().capacity().unpack();
    let mut builder = TransactionBuilder::default()
        .input(CellInput::new(point(state, 0), 0))
        .input(CellInput::new(point(vault, 1), 0))
        .input(CellInput::new(fee, 0));
    for (amount, lock) in [reserve / 2, reserve - reserve / 2]
        .into_iter()
        .zip(members)
    {
        builder = builder
            .output(
                CellOutput::new_builder()
                    .capacity(amount)
                    .lock(lock.clone())
                    .build(),
            )
            .output_data(Bytes::new().pack());
    }
    let body = live.complete_tx(
        builder
            .output(
                CellOutput::new_builder()
                    .capacity(carrier)
                    .lock(members[0].clone())
                    .build(),
            )
            .output_data(Bytes::new().pack())
            .output(fee_change(fee_lock))
            .output_data(Bytes::new().pack())
            .build(),
    );
    let mut frame = factory::PORTABLE_RESERVE_EXIT_MAGIC.to_vec();
    frame.extend_from_slice(registry);
    frame.extend_from_slice(&manifest.encode().unwrap());
    (body, frame)
}

fn approve_exit(body: &TransactionView, frame: &[u8], first_member: u8) -> TransactionView {
    let digest = factory::portable_reserve_exit_digest(&body.hash().unpack());
    let mut approved = frame.to_vec();
    approved.extend_from_slice(
        &encode_factory_all_participant_signatures(&factory_auth_at(&digest, 2, first_member))
            .unwrap(),
    );
    output_witness(body, Bytes::from(approved))
}

#[test]
#[ignore = "requires built RISC-V scripts"]
fn factory_portable_recovery_completes_with_owner_and_rosters_offline() {
    for preauthorized_successor in [false, true] {
        let mut plan = setup(true);
        let agreement = plan.copies[0].clone();
        assert_eq!(agreement, plan.copies[1]);
        let planned_fee = fee_cell(&mut plan.live, &plan.fee_lock);
        let planned = payout(&mut plan, planned_fee.clone(), agreement.clone());
        let prepared_successor =
            preauthorized_successor.then(|| renewal(&mut plan, 1, planned_fee.clone()));
        let members = [0xa1, 0xa2, 0xb1, 0xb2]
            .map(|tag| deploy_always_success_with_args(&mut plan.live, Bytes::from(vec![tag])));
        let [a0, a1, b0, b1] = members;
        let members = [[a0, a1], [b0, b1]];
        let (premature, terms) = reserve_exit(
            &mut plan.live,
            (&plan.states[0], &plan.vaults[0]),
            &plan.manifest[0],
            &plan.original[0],
            &plan.fee_lock,
            &members[0],
        );
        let early_approval = approve_exit(&premature, &terms, 1);
        // The full roster cannot exit while the original claims are outstanding.
        assert!(plan.live.verify_tx(&early_approval, 200_000_000).is_err());

        // Bob and both rosters are now offline. The only governance witness
        // used below is the optional exact renewal retained before this point.
        if let Some(successor) = prepared_successor {
            let mut unsigned = factory::PORTABLE_RENEWAL_MAGIC.to_vec();
            unsigned.extend_from_slice(&plan.manifest[1].encode().unwrap());
            assert!(
                plan.live
                    .verify_tx(&output_witness(&successor, unsigned.into()), 200_000_000,)
                    .is_err()
            );
            apply(
                &mut plan.live,
                &successor,
                FEE,
                "relay previously roster-signed renewal",
            );
            let rebound = bind(&mut plan.live, &successor, 0, 1, &plan.manifest[1]);
            apply(&mut plan.live, &rebound, 0, "unsigned successor binding");
            plan.states[1] = rebound;
            plan.vaults[1] = successor;
        } else {
            let spend = plan.live.complete_tx(
                TransactionBuilder::default()
                    .input(CellInput::new(planned_fee, 0))
                    .output(fee_change(&plan.fee_lock))
                    .output_data(Bytes::new().pack())
                    .build(),
            );
            apply(
                &mut plan.live,
                &spend,
                FEE,
                "original fee spent independently",
            );
        }
        assert_eq!(
            planned
                .input_pts_iter()
                .filter(|p| plan.live.get_cell(p).is_none())
                .count(),
            if preauthorized_successor { 3 } else { 1 }
        );
        let fee = fee_cell(&mut plan.live, &plan.fee_lock);
        let tx = payout(&mut plan, fee, agreement);
        assert_ne!(tx.hash(), planned.hash());
        assert_eq!(tx.witnesses().as_slice(), planned.witnesses().as_slice());
        for index in [0, 2] {
            let missing = tx.inputs().get(index).unwrap().previous_output();
            let mut without_successor = plan.live.clone();
            without_successor.cells.remove(&missing).unwrap();
            // Resolution fails before VM verification. The agreement cannot
            // insert a missing State or Vault into the chain view.
            assert!(
                tx.input_pts_iter()
                    .any(|p| without_successor.get_cell(&p).is_none())
            );
        }
        apply(
            &mut plan.live,
            &tx,
            FEE,
            "payout with owner and both rosters offline",
        );
        let mut exits = Vec::new();
        for side in 0..2 {
            let payment = tx.outputs().get(side + 4).unwrap();
            assert_eq!(u64::from(payment.capacity()), TRADE);
            assert_eq!(payment.lock(), plan.locks[1 - side]);
            let rebound = bind(&mut plan.live, &tx, side, side + 2, &plan.residual[side]);
            apply(
                &mut plan.live,
                &rebound,
                0,
                "unsigned residual Vault binding",
            );
            let registry = paid_record(&plan.paid[side], 1, OTHER[side]);
            let mut manifest = plan.residual[side].clone();
            manifest.vaults[0].value.business_ckb = 0;
            let withdrawal = build_registry_withdrawal(
                &mut plan.live,
                &tx.outputs().get(side + 2).unwrap().lock(),
                (&rebound, 0),
                (&tx, side + 2),
                ROOTS[side],
                &plan.paid[side],
                &registry,
                &plan.residual[side],
                &manifest,
                1,
                &plan.other_locks[side],
                &signing_key([8, 10][side]),
                OTHER[side],
            );
            apply(
                &mut plan.live,
                &withdrawal,
                0,
                "unrelated beneficiary withdraws while rosters offline",
            );
            assert_eq!(
                u64::from(withdrawal.outputs().get(2).unwrap().capacity()),
                OTHER[side]
            );
            let state = bind(&mut plan.live, &withdrawal, 0, 1, &manifest);
            apply(&mut plan.live, &state, 0, "unsigned reserve-only binding");
            assert_eq!(
                u64::from(withdrawal.outputs().get(1).unwrap().capacity()),
                40_000_000_000
            );
            let (body, terms) = reserve_exit(
                &mut plan.live,
                (&state, &withdrawal),
                &manifest,
                &registry,
                &plan.fee_lock,
                &members[side],
            );
            assert!(
                plan.live
                    .verify_tx(&output_witness(&body, terms.clone().into()), 200_000_000)
                    .is_err()
            );
            exits.push((body, terms));
        }

        // Only now do the rosters return. Bob still does not sign again.
        for (side, (body, terms)) in exits.iter().enumerate() {
            let approved = approve_exit(body, terms, [1, 3][side]);
            let wrong_roster = approve_exit(body, terms, [3, 1][side]);
            assert!(plan.live.verify_tx(&wrong_roster, 200_000_000).is_err());
            let mut outputs: Vec<_> = approved.outputs().into_iter().collect();
            outputs[0] = outputs[0]
                .clone()
                .as_builder()
                .lock(plan.locks[0].clone())
                .build();
            let redirected = approved.as_advanced_builder().set_outputs(outputs).build();
            assert!(plan.live.verify_tx(&redirected, 200_000_000).is_err());
            apply(
                &mut plan.live,
                &approved,
                FEE,
                "full roster exact reserve exit",
            );
            for index in 0..2 {
                let cell = approved.outputs().get(index).unwrap();
                assert_eq!(u64::from(cell.capacity()), 20_000_000_000);
                assert_eq!(cell.lock(), members[side][index]);
            }
            assert_eq!(
                u64::from(approved.outputs().get(2).unwrap().capacity()),
                CELL_CAPACITY
            );
            assert!(
                approved
                    .input_pts_iter()
                    .all(|p| plan.live.get_cell(&p).is_none())
            );
        }
    }
}

#[test]
#[ignore = "requires built RISC-V scripts"]
fn factory_portable_payout_survives_state_vault_and_fee_renewal() {
    let mut plan = setup(true);
    let old_fee = fee_cell(&mut plan.live, &plan.fee_lock);
    let original = plan.copies[0].clone();
    assert_eq!(original, plan.copies[1]); // Bob also retained the exact agreement.
    let stale = payout(&mut plan, old_fee.clone(), original.clone());
    plan.live.verify_tx(&stale, 200_000_000).unwrap();
    let alternate_fee = fee_cell(&mut plan.live, &plan.fee_lock);
    let changed_fee = payout(&mut plan, alternate_fee, original.clone());
    assert_ne!(stale.hash(), changed_fee.hash());
    plan.live.verify_tx(&changed_fee, 200_000_000).unwrap();

    // Bob is unavailable. Only B's distinct governance roster signs the
    // renewal. Its fee consumes the previously planned payout fee cell.
    let renewed = renewal(&mut plan, 1, old_fee);
    let mut bad_witness = factory::PORTABLE_RENEWAL_MAGIC.to_vec();
    bad_witness.extend_from_slice(&plan.manifest[1].encode().unwrap());
    assert!(
        plan.live
            .verify_tx(&output_witness(&renewed, bad_witness.into()), MAX_CYCLES)
            .is_err()
    );
    apply(&mut plan.live, &renewed, FEE, "B live Vault renewal");
    assert_eq!(
        stale
            .input_pts_iter()
            .filter(|p| plan.live.get_cell(p).is_none())
            .count(),
        3
    );
    let rebound = bind(&mut plan.live, &renewed, 0, 1, &plan.manifest[1]);
    apply(&mut plan.live, &rebound, 0, "B same allocation rebind");
    plan.states[1] = rebound;
    plan.vaults[1] = renewed;
    let fee = fee_cell(&mut plan.live, &plan.fee_lock);
    let tx = payout(&mut plan, fee, original);
    assert_ne!(stale.hash(), tx.hash());
    assert_eq!(stale.witnesses().as_slice(), tx.witnesses().as_slice());
    apply(&mut plan.live, &tx, FEE, "portable joint payout");
    for side in 0..2 {
        let payout = tx.outputs().get(4 + side).unwrap();
        assert_eq!(u64::from(payout.capacity()), TRADE);
        assert_eq!(payout.lock(), plan.locks[1 - side]);
        assert_eq!(
            plan.residual[side].vaults[0].value.business_ckb,
            OTHER[side]
        );
        assert_eq!(plan.residual[side].vaults[0].value.reserve, 40_000_000_000);
        let residual = factory::FactoryClaimRegistry::parse(&plan.paid[side]).unwrap();
        let before = factory::FactoryClaimRegistry::parse(&plan.original[side]).unwrap();
        assert_eq!(residual.record(1).unwrap(), before.record(1).unwrap());
        let rebound = bind(&mut plan.live, &tx, side, side + 2, &plan.residual[side]);
        apply(&mut plan.live, &rebound, 0, "residual rebind");
        let mut end = plan.residual[side].clone();
        end.vaults[0].value.business_ckb = 0;
        let third_party = build_registry_withdrawal(
            &mut plan.live,
            &tx.outputs().get(side + 2).unwrap().lock(),
            (&rebound, 0),
            (&tx, side + 2),
            ROOTS[side],
            &plan.paid[side],
            &paid_record(&plan.paid[side], 1, OTHER[side]),
            &plan.residual[side],
            &end,
            1,
            &plan.other_locks[side],
            &signing_key([8, 10][side]),
            OTHER[side],
        );
        apply(
            &mut plan.live,
            &third_party,
            0,
            "unrelated beneficiary withdraws",
        );
        assert_eq!(
            u64::from(third_party.outputs().get(2).unwrap().capacity()),
            OTHER[side]
        );
    }
}

#[test]
#[ignore = "requires built RISC-V scripts"]
fn factory_portable_payout_conflict_preserves_original_owner_recovery() {
    let mut plan = setup(true);
    let agreement = plan.copies[0].clone();
    // Alice controls her own outstanding claim. A confirmed withdrawal is a
    // cancellation of this specific agreement by consuming its allocation.
    let mut manifest = plan.manifest[0].clone();
    manifest.vaults[0].value.business_ckb -= TRADE;
    let exit = build_registry_withdrawal(
        &mut plan.live,
        &plan.vaults[0].outputs().get(1).unwrap().lock(),
        (&plan.states[0], 0),
        (&plan.vaults[0], 1),
        ROOTS[0],
        &plan.original[0],
        &paid_record(&plan.original[0], 0, TRADE),
        &plan.manifest[0],
        &manifest,
        0,
        &plan.locks[0],
        &signing_key(7),
        TRADE,
    );
    apply(
        &mut plan.live,
        &exit,
        0,
        "Alice original allocation withdrawal",
    );
    let rebound = bind(&mut plan.live, &exit, 0, 1, &manifest);
    apply(&mut plan.live, &rebound, 0, "A rebinds changed allocation");
    plan.states[0] = rebound;
    plan.vaults[0] = exit;
    let fee = fee_cell(&mut plan.live, &plan.fee_lock);
    let candidate = payout(&mut plan, fee, agreement);
    assert!(
        candidate
            .input_pts_iter()
            .all(|p| plan.live.get_cell(&p).is_some())
    );
    let reject = plan.live.verify_tx(&candidate, 200_000_000).unwrap_err();
    eprintln!("live changed allocation rejects portable agreement: {reject}");
    assert!(plan.live.get_cell(&point(&plan.states[1], 0)).is_some());
    assert_eq!(
        u64::from(
            plan.live
                .get_cell(&point(&plan.vaults[1], 1))
                .unwrap()
                .0
                .capacity()
        ),
        plan.manifest[1].vaults[0].value.capacity().unwrap()
    );
}

#[test]
#[ignore = "requires built RISC-V scripts"]
fn factory_portable_payout_rejects_legacy_and_changed_terms() {
    for portable in [true, false] {
        let mut plan = setup(portable);
        let fee = fee_cell(&mut plan.live, &plan.fee_lock);
        let agreement = plan.copies[0].clone();
        let tx = payout(&mut plan, fee, agreement.clone());
        if !portable {
            assert!(plan.live.verify_tx(&tx, 200_000_000).is_err());
            continue;
        }
        plan.live.verify_tx(&tx, 200_000_000).unwrap();
        let mut missing = agreement.to_vec();
        missing[factory::PORTABLE_PAYOUT_TERMS_LEN + 64..].fill(0);
        assert!(
            plan.live
                .verify_tx(&output_witness(&tx, missing.into()), 200_000_000)
                .is_err()
        );
        let mut outputs: Vec<_> = tx.outputs().into_iter().collect();
        outputs[4] = outputs[4]
            .clone()
            .as_builder()
            .lock(plan.locks[0].clone())
            .build();
        let redirect = tx.as_advanced_builder().set_outputs(outputs).build();
        assert!(plan.live.verify_tx(&redirect, 200_000_000).is_err());
        let mut outputs: Vec<_> = tx.outputs().into_iter().collect();
        outputs[3] = outputs[3]
            .clone()
            .as_builder()
            .capacity(u64::from(outputs[3].capacity()) - 1)
            .build();
        assert!(
            plan.live
                .verify_tx(
                    &tx.as_advanced_builder().set_outputs(outputs).build(),
                    200_000_000
                )
                .is_err()
        );
        let inputs: Vec<_> = tx
            .inputs()
            .into_iter()
            .enumerate()
            .filter_map(|(index, cell)| (![1, 3].contains(&index)).then_some(cell))
            .collect();
        let partial = tx.as_advanced_builder().set_inputs(inputs).build();
        assert!(plan.live.verify_tx(&partial, 200_000_000).is_err());

        // A byte-identical Vault at an unrelated outpoint is not a renewal.
        let (cell, data) = plan.live.get_cell(&point(&plan.vaults[1], 1)).unwrap();
        let unrelated = plan.live.create_cell(cell, data);
        let mut inputs: Vec<_> = tx.inputs().into_iter().collect();
        inputs[3] = CellInput::new(unrelated, 0);
        let wrong_vault = tx.as_advanced_builder().set_inputs(inputs).build();
        let error = plan.live.verify_tx(&wrong_vault, 200_000_000).unwrap_err();
        let error = error
            .root_cause()
            .downcast_ref::<ckb_testtool::ckb_script::TransactionScriptError>()
            .unwrap();
        assert!(matches!(
            error.script_error(),
            ckb_testtool::ckb_script::ScriptError::ValidationFailure(_, code)
                if *code == ScriptError::VaultOutPointMismatch as i8
        ));
    }
}
