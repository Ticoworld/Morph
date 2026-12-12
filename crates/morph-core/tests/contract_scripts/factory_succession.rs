use super::*;

const FEE: u64 = 5_000_000;
const FEE_INPUT: u64 = CELL_CAPACITY;
const OLD_DOMAIN: &[u8] = b"CKB_MORPH_RESEARCH_SUCCESSION_RETIRE_V1";
const NEW_DOMAIN: &[u8] = b"CKB_MORPH_RESEARCH_SUCCESSION_RECOVERY_V1";

fn auth(digest: &[u8; 32], start: u8) -> Vec<FactoryParticipantSignature> {
    factory_auth(digest, 3)
        .into_iter()
        .skip(start as usize - 1)
        .collect()
}

fn bridge_witness(
    tx: TransactionView,
    terms: &[u8],
    old_domain: &[u8],
    new_domain: &[u8],
) -> TransactionView {
    let mut frame = terms.to_vec();
    for (domain, start) in [(old_domain, 1), (new_domain, 2)] {
        let digest = blake2b256(&[domain, tx.hash().as_slice(), terms]);
        frame.extend(encode_factory_all_participant_signatures(&auth(&digest, start)).unwrap());
    }
    let witness = WitnessArgs::new_builder()
        .output_type(Some(Bytes::from(frame)).pack())
        .build();
    let tx = tx
        .as_advanced_builder()
        .set_witnesses(vec![witness.as_bytes().pack()])
        .build();
    sign_fee_input(tx, 2, &signing_key(8))
}

fn bridge<C: BuildContext>(
    f: &mut FactoryFixture<C>,
    state: &TransactionView,
    claims: &[FactoryRight],
    payout_delta: u64,
) -> (TransactionView, Vec<u8>, MultiAssetManifest) {
    let first = CellInput::new_builder()
        .previous_output(point(state, 0))
        .build();
    let new_id = derived_funding_anchor(&first, 0);
    let new_type = f
        .factory_type
        .clone()
        .as_builder()
        .args(
            factory::encode_factory_multi_asset_type_args(&new_id)
                .unwrap()
                .to_vec(),
        )
        .build();
    let new_lock = f
        .factory_state_lock
        .clone()
        .as_builder()
        .args(new_type.calc_script_hash().as_slice().to_vec())
        .build();
    let new_vault = f
        .factory_vault_lock
        .clone()
        .as_builder()
        .args([new_id.as_slice(), new_type.calc_script_hash().as_slice()].concat())
        .build();
    let vault_point = &f.plan.source_outpoints[0];
    let mut successor = f.plan.source.clone();
    let alice = u64::try_from(claims[0].quantity).unwrap();
    let reserve_refund = CELL_CAPACITY / 10;
    successor.vaults[0].value.business_ckb -= alice;
    successor.vaults[0].value.reserve -= reserve_refund;
    successor.vaults[0].lock_hash = new_vault.calc_script_hash().unpack();
    let data = state.outputs_data().get(0).unwrap().raw_data();
    let mut header = factory::FactoryMultiAssetStateHeader::parse(&data)
        .unwrap()
        .fields();
    header.factory_id = new_id;
    header.update_number = 0;
    header.state_root = factory_right_sparse_root(&claims[1..]).unwrap();
    let signatures = encode_factory_all_participant_signatures(&auth(&[0; 32], 2)).unwrap();
    header.participants_commitment =
        morph_script_common::FactorySignatureWitness::parse(&signatures)
            .unwrap()
            .participants_commitment();
    header.content_root = successor.commitment().unwrap();
    header.outpoint_root = [0; 32];
    let (fee, fee_lock, fee_deps) =
        create_fee_input(&mut f.template.context, &signing_key(8), FEE_INPUT);
    let (alice_lock, _) = fee_wallet(&mut f.template.context, &signing_key(1));
    let tx = f.template.context.complete_tx(
        TransactionBuilder::default()
            .input(first)
            .input(
                CellInput::new_builder()
                    .previous_output(OutPoint::new(vault_point.tx_hash.pack(), vault_point.index))
                    .build(),
            )
            .input(CellInput::new_builder().previous_output(fee).build())
            .output(state_cell(CELL_CAPACITY, &new_lock, &new_type))
            .output_data(Bytes::from(header.encode().unwrap().to_vec()).pack())
            .output(
                CellOutput::new_builder()
                    .capacity(successor.vaults[0].value.capacity().unwrap())
                    .lock(new_vault)
                    .build(),
            )
            .output_data(Bytes::new().pack())
            .output(
                CellOutput::new_builder()
                    .capacity(alice + reserve_refund - payout_delta)
                    .lock(alice_lock)
                    .build(),
            )
            .output_data(Bytes::new().pack())
            .output(
                CellOutput::new_builder()
                    .capacity(FEE_INPUT - FEE + payout_delta)
                    .lock(fee_lock)
                    .build(),
            )
            .output_data(Bytes::new().pack())
            .cell_deps(fee_deps)
            .build(),
    );
    let mut terms = b"MRPHSU01".to_vec();
    let before = f.plan.source.encode().unwrap();
    let after = successor.encode().unwrap();
    terms.extend((before.len() as u16).to_le_bytes());
    terms.extend((after.len() as u16).to_le_bytes());
    terms.extend(before);
    terms.extend(after);
    terms.extend(encode_right_records(claims));
    (
        bridge_witness(tx, &terms, OLD_DOMAIN, NEW_DOMAIN),
        terms,
        successor,
    )
}

fn activate<C: BuildContext>(
    f: &mut FactoryFixture<C>,
    root: &TransactionView,
    manifest: &MultiAssetManifest,
    vault: OutPoint,
) -> TransactionView {
    let data = root.outputs_data().get(0).unwrap().raw_data();
    let mut header = factory::FactoryMultiAssetStateHeader::parse(&data)
        .unwrap()
        .fields();
    let points = vec![MultiAssetOutPoint {
        tx_hash: vault.tx_hash().unpack(),
        index: vault.index().unpack(),
    }];
    header.outpoint_root = multi_asset_outpoint_commitment(manifest, &points).unwrap();
    let (fee, lock, deps) = create_fee_input(&mut f.template.context, &signing_key(8), FEE_INPUT);
    let tx = f.template.context.complete_tx(
        TransactionBuilder::default()
            .input(
                CellInput::new_builder()
                    .previous_output(point(root, 0))
                    .build(),
            )
            .input(CellInput::new_builder().previous_output(fee).build())
            .output(root.outputs().get(0).unwrap())
            .output_data(Bytes::from(header.encode().unwrap().to_vec()).pack())
            .output(
                CellOutput::new_builder()
                    .capacity(FEE_INPUT - FEE)
                    .lock(lock)
                    .build(),
            )
            .output_data(Bytes::new().pack())
            .cell_dep(CellDep::new_builder().out_point(vault).build())
            .cell_deps(deps)
            .witness(
                fs_witness(
                    factory::FACTORY_STATE_WITNESS_ACTIVATE,
                    manifest,
                    &points,
                    &[],
                )
                .pack(),
            )
            .build(),
    );
    sign_fee_input(tx, 1, &signing_key(8))
}

fn update<C: BuildContext>(
    f: &mut FactoryFixture<C>,
    active: &TransactionView,
    rights: &[FactoryRight],
    member_start: u8,
) -> TransactionView {
    let data = active.outputs_data().get(0).unwrap().raw_data();
    let mut header = factory::FactoryMultiAssetStateHeader::parse(&data)
        .unwrap()
        .fields();
    header.update_number += 1;
    header.state_root = factory_right_sparse_root(rights).unwrap();
    // Existing metadata validation loads the exact bound Vault as a cell dep.
    let vault = &f.plan.source_outpoints[0];
    let (fee, lock, deps) = create_fee_input(&mut f.template.context, &signing_key(8), FEE_INPUT);
    let tx = f.template.context.complete_tx(
        TransactionBuilder::default()
            .input(
                CellInput::new_builder()
                    .previous_output(point(active, 0))
                    .build(),
            )
            .input(CellInput::new_builder().previous_output(fee).build())
            .output(active.outputs().get(0).unwrap())
            .output_data(Bytes::from(header.encode().unwrap().to_vec()).pack())
            .output(
                CellOutput::new_builder()
                    .capacity(FEE_INPUT - FEE)
                    .lock(lock)
                    .build(),
            )
            .output_data(Bytes::new().pack())
            .cell_dep(
                CellDep::new_builder()
                    .out_point(OutPoint::new(vault.tx_hash.pack(), vault.index))
                    .build(),
            )
            .cell_deps(deps)
            .build(),
    );
    let digest = factory::FactoryMultiAssetStateHeader::parse(&header.encode().unwrap())
        .unwrap()
        .update_signing_digest(&tx.hash().unpack())
        .unwrap();
    let witness = fs_witness(
        factory::FACTORY_STATE_WITNESS_UPDATE,
        &f.plan.source,
        &f.plan.source_outpoints,
        &auth(&digest, member_start),
    );
    let tx = tx
        .as_advanced_builder()
        .set_witnesses(vec![witness.pack()])
        .build();
    sign_fee_input(tx, 1, &signing_key(8))
}

fn withdraw<C: BuildContext>(
    f: &mut FactoryFixture<C>,
    state: &TransactionView,
    root_tx: &TransactionView,
    rights: &[FactoryRight],
) -> (TransactionView, MultiAssetManifest) {
    let data = state.outputs_data().get(0).unwrap().raw_data();
    let before = factory::FactoryMultiAssetStateHeader::parse(&data)
        .unwrap()
        .fields();
    let mut after = before;
    after.update_number += 1;
    let amount = 30_000_000_000;
    let mut updated = rights.to_vec();
    updated[0].quantity -= u128::from(amount);
    after.state_root = factory_right_sparse_root(&updated).unwrap();
    let source = f.plan.source.clone();
    let mut retained = source.clone();
    retained.vaults[0].value.reserve -= 10_000_000_000;
    retained.vaults[0].value.business_ckb -= amount - 10_000_000_000;
    after.content_root = retained.commitment().unwrap();
    after.outpoint_root = [0; 32];
    let id = &rights[0].id;
    let right = FactoryReducedReleaseRight {
        before: factory_right_sparse_proof_compact(rights, id).unwrap(),
        after: factory_right_sparse_proof_compact(&updated, id).unwrap(),
    };
    let bob_key = signing_key(2);
    let (bob_lock, _) = fee_wallet(&mut f.template.context, &bob_key);
    let payout = FactoryReducedReleasePayout {
        asset: VaultAsset::Ckb,
        value: MultiAssetValue {
            reserve: 10_000_000_000,
            business_ckb: amount - 10_000_000_000,
            amount: 0,
        },
        lock_script: bob_lock.as_slice().to_vec(),
        output_index: 2,
    };
    let (fee, fee_lock, deps) =
        create_fee_input(&mut f.template.context, &signing_key(8), FEE_INPUT);
    let output = state.outputs().get(0).unwrap();
    let vault_lock = root_tx.outputs().get(1).unwrap().lock();
    let tx = f.template.context.complete_tx(build_reduced_release_body(
        point(state, 0),
        point(root_tx, 1),
        fee,
        CELL_CAPACITY,
        output.lock(),
        output.type_().to_opt().unwrap(),
        after.encode().unwrap().to_vec(),
        retained.vaults[0].value.capacity().unwrap(),
        vault_lock.clone(),
        amount,
        bob_lock,
        FEE_INPUT - FEE,
        fee_lock,
        deps,
    ));
    let mut plan = FactoryMultiAssetReducedRelease {
        operation: morph_core::FactoryTransitionOperation::ReducedRelease,
        before,
        after,
        members: auth(&[0; 32], 2)
            .into_iter()
            .map(|member| FactoryParticipantKey {
                participant: member.participant,
                pubkey_sec1: member.pubkey_sec1,
            })
            .collect(),
        signer_index: 0,
        old_state: MultiAssetOutPoint {
            tx_hash: state.hash().unpack(),
            index: 0,
        },
        transaction_hash: tx.hash().unpack(),
        carrier_capacity: CELL_CAPACITY,
        source,
        source_outpoints: f.plan.source_outpoints.clone(),
        retained: retained.clone(),
        factory_lock_script: vault_lock.as_slice().to_vec(),
        type_scripts: Vec::new(),
        payouts: vec![payout],
        rights: vec![right],
        materialisation: None,
    };
    plan.set_locality_digest().unwrap();
    // The derived locality commitment is part of the raw State output. Finalize
    // the body before either the Factory signature or fee-wallet signature.
    let mut data = tx.outputs_data().into_iter().collect::<Vec<_>>();
    data[0] = Bytes::from(plan.after.encode().unwrap().to_vec()).pack();
    let tx = tx.as_advanced_builder().set_outputs_data(data).build();
    plan.transaction_hash = tx.hash().unpack();
    let raw = plan.encode_unsigned().unwrap();
    let digest = factory::FactoryReducedReleaseWitness::parse(&raw)
        .unwrap()
        .signing_digest();
    let raw = plan
        .encode_authorized(&[signature(&bob_key, &digest)])
        .unwrap();
    let witness = WitnessArgs::new_builder()
        .output_type(Some(Bytes::from(raw)).pack())
        .build();
    let tx = tx
        .as_advanced_builder()
        .set_witnesses(vec![witness.as_bytes().pack()])
        .build();
    (sign_fee_input(tx, 2, &signing_key(8)), retained)
}

fn setup(
    succession: bool,
) -> (
    FactoryFixture<OfflineContext>,
    Vec<(&'static str, TransactionView, u64)>,
    Vec<FactoryRight>,
) {
    setup_with(succession, 67, [200_000_000_000, 400_000_000_000, 300_000_000_000])
}

fn setup_with(
    succession: bool,
    seed: u64,
    quantities: [u128; 3],
) -> (
    FactoryFixture<OfflineContext>,
    Vec<(&'static str, TransactionView, u64)>,
    Vec<FactoryRight>,
) {
    let duration = 20;
    let (mut f, active, manifest, points, opening) =
        bound_fixture_with_programs(OfflineContext::new(seed, None), duration, true, succession);
    let (open, epoch) = opened(&mut f, &active, &manifest, &points, &opening, duration);
    let (rights1, root1) = claims([250_000_000_000, 350_000_000_000, 300_000_000_000]);
    let (rights2, root2) = claims(quantities);
    let mut correction = cert_frame(
        &f,
        &open,
        &manifest,
        &points,
        &rights2,
        duration,
        2,
        epoch,
        factory::FACTORY_ADJUDICATION_CORRECT,
    );
    let published = publish(
        &mut f,
        &open,
        &manifest,
        &points,
        &rights1,
        root1,
        duration,
        1,
        epoch,
        factory::FACTORY_ADJUDICATION_PUBLISH,
    );
    correction[28..64].copy_from_slice(point(&published, 0).as_slice());
    let data = published.outputs_data().get(0).unwrap().raw_data();
    let before = factory::FactoryMultiAssetStateHeader::parse(&data).unwrap();
    let opening_root = as_hash(before.opening_rights_root());
    let after = phase_data(
        &data,
        before.update_number() + 1,
        root2,
        factory::FACTORY_PHASE_CHALLENGING,
        epoch,
        2,
        opening_root,
    );
    let corrected = phase_tx(&mut f, &published, &after, &correction, 0);
    materialise(&mut f.template.context, &corrected);
    let before = factory::FactoryMultiAssetStateHeader::parse(&after).unwrap();
    let selected = phase_data(
        &after,
        before.update_number() + 1,
        root2,
        factory::FACTORY_PHASE_RESOLVED,
        epoch,
        2,
        opening_root,
    );
    let maturity = frame(
        factory::FACTORY_ADJUDICATION_MATURE,
        point(&corrected, 0).as_slice(),
        duration,
        &manifest,
        &points,
        &rights2,
        false,
    );
    let mature = phase_tx(
        &mut f,
        &corrected,
        &selected,
        &maturity,
        relative_since(duration),
    );
    materialise(&mut f.template.context, &mature);
    let (child, plan, child_value) = reduced_bob_child_transaction(&mut f, &mature, quantities);
    materialise(&mut f.template.context, &child);
    f.plan = plan.materialisation.unwrap();
    f.materialisation = child.clone();
    let (child_activation, child_publication, child_close) =
        verify_child_private_exit_with_fees(&mut f, true);
    f.plan.source = plan.retained;
    let retained = activate_retained_factory(&mut f, &child, epoch, 2, opening_root);
    let mut claims = right_records(quantities);
    claims[1].quantity -= child_value;
    let transactions = vec![
        ("root", f.root.clone(), FEE),
        ("activation", active, 10_000),
        ("open", open, FEE),
        ("publish", published, FEE),
        ("correct", corrected, FEE),
        ("mature", mature, FEE),
        ("existing_child", child, FEE),
        ("old_rebind", retained, FEE),
        ("child_activation", child_activation, FEE),
        ("child_publication", child_publication, FEE),
        ("child_recovery", child_close, FEE),
    ];
    (f, transactions, claims)
}

fn load_vm(context: &OfflineContext) -> (Context, resolved_validation::LifecycleCells) {
    let mut vm = Context::default();
    let mut ledger = resolved_validation::LifecycleCells::default();
    for entry in context.seed_context().cells {
        let (point, output, data) = entry.decode();
        match entry.kind.as_str() {
            "funding" => ledger
                .insert_funding(point.clone(), output.clone(), data.clone())
                .unwrap(),
            "code" => ledger
                .insert_dependency(point.clone(), output.clone(), data.clone())
                .unwrap(),
            _ => panic!("unexpected fixture cell category"),
        }
        vm.create_cell_with_out_point(point, output, data);
    }
    (vm, ledger)
}

fn run(
    vm: &mut Context,
    ledger: &mut resolved_validation::LifecycleCells,
    name: &str,
    tx: &TransactionView,
    fee: u64,
) -> (u64, usize, u64) {
    ledger
        .apply(tx.data().as_slice(), fee)
        .unwrap_or_else(|error| panic!("{name}: {error}"));
    let cycles = vm
        .verify_tx(tx, 70_000_000)
        .unwrap_or_else(|error| panic!("{name}: {error:?}"));
    let input_capacity: u64 = tx
        .inputs()
        .into_iter()
        .map(|input| -> u64 {
            vm.get_cell(&input.previous_output())
                .unwrap()
                .0
                .capacity()
                .unpack()
        })
        .sum();
    let occupied: Vec<u64> = tx
        .outputs()
        .into_iter()
        .enumerate()
        .map(|(index, output)| {
            output
                .occupied_capacity(
                    Capacity::bytes(tx.outputs_data().get(index).unwrap().raw_data().len())
                        .unwrap(),
                )
                .unwrap()
                .as_u64()
        })
        .collect();
    let bytes = tx.data().as_slice().len();
    println!(
        "{name} cycles={cycles} bytes={bytes} fee={fee} inputs={input_capacity} occupied={occupied:?}"
    );
    materialise(vm, tx);
    (cycles, bytes, input_capacity)
}

#[test]
#[ignore = "requires focused RISC-V contract ELFs"]
fn factory_succession_vm_lifecycle() {
    let (mut f, mut transactions, claims) = setup(true);
    let child = transactions.split_off(8);
    let old = transactions.last().unwrap().1.clone();
    let (replacement, terms, retained) = bridge(&mut f, &old, &claims, 0);
    let (underpaid, _, _) = bridge(&mut f, &old, &claims, 1);
    let wrong_role = bridge_witness(replacement.clone(), &terms, OLD_DOMAIN, OLD_DOMAIN);
    let mut wrong_claims = claims.clone();
    wrong_claims[0].quantity -= 1;
    let (wrong_allocation, _, _) = bridge(&mut f, &old, &wrong_claims, 0);
    materialise(&mut f.template.context, &replacement);
    let activation = activate(&mut f, &replacement, &retained, point(&replacement, 1));
    let delayed_activation = activate(&mut f, &replacement, &retained, point(&replacement, 1));
    let wrong_vault = activate(&mut f, &replacement, &retained, point(&old, 1));
    materialise(&mut f.template.context, &activation);
    f.plan.source = retained;
    f.plan.source_outpoints = vec![MultiAssetOutPoint {
        tx_hash: replacement.hash().unpack(),
        index: 1,
    }];
    let mut next_rights = claims[1..].to_vec();
    next_rights[0].quantity -= 10_000_000_000;
    next_rights[1].quantity += 10_000_000_000;
    let updated = update(&mut f, &activation, &next_rights, 2);
    let old_roster_update = update(&mut f, &activation, &next_rights, 1);
    materialise(&mut f.template.context, &updated);
    let (withdrawal, post_withdrawal) = withdraw(&mut f, &updated, &replacement, &next_rights);
    materialise(&mut f.template.context, &withdrawal);
    let rebound = activate(&mut f, &withdrawal, &post_withdrawal, point(&withdrawal, 1));
    let seed_funding: std::collections::BTreeMap<_, u64> = f
        .template
        .context
        .seed_context()
        .cells
        .into_iter()
        .filter(|entry| entry.kind == "funding")
        .map(|entry| {
            let (point, output, _) = entry.decode();
            (point, output.capacity().unpack())
        })
        .collect();
    let (mut vm, mut ledger) = load_vm(&f.template.context);
    let mut totals = (0, 0, 0, 0);
    let mut funding_cells = 0;
    let mut funding_capacity = 0;
    let mut main = |vm: &mut Context,
                    ledger: &mut resolved_validation::LifecycleCells,
                    name: &str,
                    tx: &TransactionView,
                    fee: u64| {
        let (cycles, bytes, funding) = run(vm, ledger, name, tx, fee);
        totals.0 += cycles;
        totals.1 += bytes;
        totals.2 += fee;
        totals.3 = totals.3.max(funding);
        for input in tx.inputs().into_iter() {
            if let Some(capacity) = seed_funding.get(&input.previous_output()) {
                funding_cells += 1;
                funding_capacity += capacity;
            }
        }
    };
    for (name, tx, fee) in &transactions {
        main(&mut vm, &mut ledger, name, tx, *fee);
    }
    for (name, tx) in [
        ("underpayment", underpaid),
        ("wrong signature domain", wrong_role),
        ("unauthenticated rights", wrong_allocation),
    ] {
        assert!(vm.verify_tx(&tx, MAX_CYCLES).is_err(), "{name}");
    }
    main(&mut vm, &mut ledger, "succession", &replacement, FEE);
    assert!(ledger.apply(replacement.data().as_slice(), FEE).is_err());
    assert!(vm.verify_tx(&wrong_vault, MAX_CYCLES).is_err());
    // Verify a second activation with another external fee cell from the
    // same unbound source. Only the selected activation enters the ledger.
    let rescue_cycles = vm.verify_tx(&delayed_activation, MAX_CYCLES).unwrap();
    println!("alternate activation cycles={rescue_cycles}");
    main(&mut vm, &mut ledger, "successor_activate", &activation, FEE);
    assert!(vm.verify_tx(&old_roster_update, MAX_CYCLES).is_err());
    main(&mut vm, &mut ledger, "survivor_update", &updated, FEE);
    main(&mut vm, &mut ledger, "bob_withdrawal", &withdrawal, FEE);
    main(&mut vm, &mut ledger, "successor_rebind", &rebound, FEE);
    for (name, tx, fee) in &child {
        main(&mut vm, &mut ledger, name, tx, *fee);
    }
    println!(
        "total cycles={} bytes={} fees={} peak_input={}",
        totals.0, totals.1, totals.2, totals.3
    );
    println!("external funding cells={funding_cells} capacity={funding_capacity}");
    let payout: u64 = replacement.outputs().get(2).unwrap().capacity().unpack();
    assert_eq!(payout, 210_000_000_000);
}

#[test]
#[ignore = "requires focused RISC-V contract ELFs"]
fn factory_succession_vm_rejects_legacy_input_scripts() {
    let (mut f, transactions, claims) = setup(false);
    let (replacement, _, _) = bridge(&mut f, &transactions[7].1, &claims, 0);
    let (mut vm, mut ledger) = load_vm(&f.template.context);
    for (name, tx, fee) in &transactions[..8] {
        run(&mut vm, &mut ledger, name, tx, *fee);
    }
    assert!(vm.verify_tx(&replacement, MAX_CYCLES).is_err());
}

#[path = "factory_portable.rs"]
mod portable;
