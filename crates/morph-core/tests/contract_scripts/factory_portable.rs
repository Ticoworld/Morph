use super::*;

const SOURCE: &[u8] = b"CKB_MORPH_RESEARCH_PORTABLE_SOURCE_V1";
const DEST: &[u8] = b"CKB_MORPH_RESEARCH_PORTABLE_DEST_V1";

fn portable_witness(tx: TransactionView, terms: &[u8], dest_domain: &[u8]) -> TransactionView {
    let mut frame = terms.to_vec();
    for domain in [SOURCE, dest_domain] {
        let digest = blake2b256(&[domain, tx.hash().as_slice(), terms]);
        frame.extend(encode_factory_all_participant_signatures(&factory_auth(&digest, 3)).unwrap());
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

fn add_context(
    vm: &mut Context,
    ledger: &mut resolved_validation::LifecycleCells,
    ctx: &OfflineContext,
) {
    for entry in ctx.seed_context().cells {
        let (point, output, data) = entry.decode();
        match entry.kind.as_str() {
            "funding" => ledger
                .insert_funding(point.clone(), output.clone(), data.clone())
                .unwrap(),
            "code" => ledger
                .insert_dependency(point.clone(), output.clone(), data.clone())
                .unwrap(),
            _ => panic!("unexpected seed"),
        }
        vm.create_cell_with_out_point(point, output, data);
    }
}

#[test]
#[ignore = "requires portable and existing Factory RISC-V ELFs"]
fn native_portable_member_claim_vm() {
    assert!(std::env::var_os("MORPH_PORTABLE_FIXTURE").is_some());
    let (mut a, ta, rights_a) =
        setup_with(true, 67, [50_000_000_000, 400_000_000_000, 300_000_000_000]);
    let (mut b, tb, rights_b) = setup_with(true, 68, [0, 400_000_000_000, 300_000_000_000]);
    let old_a = ta[7].1.clone();
    let old_b = tb[7].1.clone();
    println!(
        "bound_factory_capacity state_a={} vault_a={} state_b={} vault_b={}",
        u64::from(old_a.outputs().get(0).unwrap().capacity()),
        a.plan.source.vaults[0].value.capacity().unwrap(),
        u64::from(old_b.outputs().get(0).unwrap().capacity()),
        b.plan.source.vaults[0].value.capacity().unwrap()
    );
    let mut next_a = rights_a.clone();
    let mut next_b = rights_b.clone();
    assert_eq!(next_a[0].quantity, 50_000_000_000);
    assert_eq!(next_b[0].quantity, 0);
    next_a[0].quantity = 0;
    next_b[0].quantity = 50_000_000_000;
    let next_data = |tx: &TransactionView, rights: &[FactoryRight]| {
        let raw = tx.outputs_data().get(0).unwrap().raw_data();
        let h = factory::FactoryMultiAssetStateHeader::parse(&raw).unwrap();
        phase_data(
            &raw,
            h.update_number() + 1,
            factory_right_sparse_root(rights).unwrap(),
            h.phase(),
            as_hash(h.epoch_id()),
            h.certificate_sequence(),
            as_hash(h.opening_rights_root()),
        )
    };
    let next_a_data = next_data(&old_a, &next_a);
    let next_b_data = next_data(&old_b, &next_b);
    let manifest_a = a.plan.source.encode().unwrap();
    let manifest_b = b.plan.source.encode().unwrap();
    let mut terms = b"MRPHPR01".to_vec();
    terms.extend((manifest_a.len() as u16).to_le_bytes());
    terms.extend((manifest_b.len() as u16).to_le_bytes());
    terms.extend([0, 0, 0, 0]);
    terms.extend(manifest_a);
    terms.extend(manifest_b);
    terms.extend(encode_right_records(&rights_a));
    terms.extend(encode_right_records(&rights_b));
    let (fee, fee_lock, fee_deps) =
        create_fee_input(&mut a.template.context, &signing_key(8), FEE_INPUT);
    let mut scratch = Context::default();
    for context in [&a.template.context, &b.template.context] {
        for seed in context.seed_context().cells {
            let (point, output, data) = seed.decode();
            scratch.create_cell_with_out_point(point, output, data);
        }
    }
    for (_, tx, _) in ta.iter().take(8).chain(tb.iter().take(8)) {
        materialise(&mut scratch, tx);
    }
    let vault = |f: &FactoryFixture<OfflineContext>| {
        OutPoint::new(
            f.plan.source_outpoints[0].tx_hash.pack(),
            f.plan.source_outpoints[0].index,
        )
    };
    let draft = scratch.complete_tx(
        TransactionBuilder::default()
            .input(
                CellInput::new_builder()
                    .previous_output(point(&old_a, 0))
                    .build(),
            )
            .input(
                CellInput::new_builder()
                    .previous_output(point(&old_b, 0))
                    .build(),
            )
            .input(CellInput::new_builder().previous_output(fee).build())
            .output(old_a.outputs().get(0).unwrap())
            .output_data(Bytes::from(next_a_data).pack())
            .output(old_b.outputs().get(0).unwrap())
            .output_data(Bytes::from(next_b_data).pack())
            .output(
                CellOutput::new_builder()
                    .capacity(FEE_INPUT - FEE)
                    .lock(fee_lock)
                    .build(),
            )
            .output_data(Bytes::new().pack())
            .cell_dep(CellDep::new_builder().out_point(vault(&a)).build())
            .cell_dep(CellDep::new_builder().out_point(vault(&b)).build())
            .cell_deps(fee_deps)
            .build(),
    );
    let transfer = portable_witness(draft.clone(), &terms, DEST);
    let wrong_domain = portable_witness(draft.clone(), &terms, SOURCE);
    let mut wrong_snapshot = terms.clone();
    let offset = 16
        + usize::from(u16::from_le_bytes([terms[8], terms[9]]))
        + usize::from(u16::from_le_bytes([terms[10], terms[11]]))
        + FACTORY_RIGHT_LEN
        - 16;
    wrong_snapshot[offset] ^= 1;
    let wrong_snapshot = portable_witness(draft, &wrong_snapshot, DEST);
    let mut deps: Vec<_> = transfer.cell_deps().into_iter().collect();
    deps.swap(0, 1);
    let wrong_vaults = portable_witness(
        transfer
            .clone()
            .as_advanced_builder()
            .set_cell_deps(deps)
            .build(),
        &terms,
        DEST,
    );
    materialise(&mut b.template.context, &transfer);
    let after = [next_b[0].quantity, next_b[1].quantity, next_b[2].quantity];
    let (alice_lock, alice_deps) = fee_wallet(&mut b.template.context, &signing_key(1));
    let recovery = reduced_alice_transaction_at(
        &mut b,
        &transfer,
        1,
        after,
        50_000_000_000,
        Some(alice_lock.clone()),
    );
    assert_eq!(recovery.outputs().get(2).unwrap().lock(), alice_lock);
    materialise(&mut b.template.context, &recovery);
    let spend = b.template.context.complete_tx(
        TransactionBuilder::default()
            .input(
                CellInput::new_builder()
                    .previous_output(point(&recovery, 2))
                    .build(),
            )
            .output(
                CellOutput::new_builder()
                    .capacity(50_000_000_000 - FEE)
                    .lock(alice_lock)
                    .build(),
            )
            .output_data(Bytes::new().pack())
            .cell_deps(alice_deps)
            .build(),
    );
    let wrong_spend = sign_fee_input(spend.clone(), 0, &signing_key(2));
    let spend = sign_fee_input(spend, 0, &signing_key(1));
    b.plan.source.vaults[0].value.reserve -= 10_000_000_000;
    b.plan.source.vaults[0].value.business_ckb -= 40_000_000_000;
    let recovery_data = recovery.outputs_data().get(0).unwrap().raw_data();
    let recovery_header = factory::FactoryMultiAssetStateHeader::parse(&recovery_data).unwrap();
    let rebound = activate_retained_factory(
        &mut b,
        &recovery,
        as_hash(recovery_header.epoch_id()),
        recovery_header.certificate_sequence(),
        as_hash(recovery_header.opening_rights_root()),
    );
    let mut vm = Context::default();
    let mut ledger = resolved_validation::LifecycleCells::default();
    add_context(&mut vm, &mut ledger, &a.template.context);
    add_context(&mut vm, &mut ledger, &b.template.context);
    for (name, tx, fee) in ta.iter().take(8).chain(tb.iter().take(8)) {
        run(&mut vm, &mut ledger, name, tx, *fee);
    }
    assert!(vm.verify_tx(&wrong_domain, 200_000_000).is_err());
    assert!(vm.verify_tx(&wrong_snapshot, 200_000_000).is_err());
    assert!(vm.verify_tx(&wrong_vaults, 200_000_000).is_err());
    let cycles = vm
        .verify_tx(&transfer, 200_000_000)
        .expect("native portability VM");
    let occupied: Vec<u64> = transfer
        .outputs()
        .into_iter()
        .enumerate()
        .map(|(i, o)| {
            o.occupied_capacity(
                Capacity::bytes(transfer.outputs_data().get(i).unwrap().raw_data().len()).unwrap(),
            )
            .unwrap()
            .as_u64()
        })
        .collect();
    let gross: u64 = transfer
        .inputs()
        .into_iter()
        .map(|i| u64::from(vm.get_cell(&i.previous_output()).unwrap().0.capacity()))
        .sum();
    println!(
        "portable_member_claim cycles={cycles} bytes={} fee={FEE} inputs={gross} occupied={occupied:?}",
        transfer.data().as_slice().len()
    );
    ledger.apply(transfer.data().as_slice(), FEE).unwrap();
    materialise(&mut vm, &transfer);
    assert!(ledger.apply(transfer.data().as_slice(), FEE).is_err());
    run(
        &mut vm,
        &mut ledger,
        "portable_member_recovery",
        &recovery,
        FEE,
    );
    assert!(vm.verify_tx(&wrong_spend, 70_000_000).is_err());
    run(
        &mut vm,
        &mut ledger,
        "portable_beneficiary_spend",
        &spend,
        FEE,
    );
    run(
        &mut vm,
        &mut ledger,
        "portable_destination_rebind",
        &rebound,
        FEE,
    );
    for (name, tx, fee) in ta.iter().skip(8) {
        run(&mut vm, &mut ledger, name, tx, *fee);
    }
    let mut seeds = std::collections::BTreeMap::new();
    let mut code = std::collections::BTreeMap::new();
    for context in [&a.template.context, &b.template.context] {
        for entry in context.seed_context().cells {
            let (point, output, data) = entry.decode();
            if entry.kind == "funding" {
                seeds.insert(point, u64::from(output.capacity()));
            } else if entry.kind == "code" {
                code.insert(point, (u64::from(output.capacity()), blake2b256(&[&data])));
            }
        }
    }
    let mut used = std::collections::BTreeSet::new();
    let mut used_code = std::collections::BTreeSet::new();
    for tx in ta
        .iter()
        .take(8)
        .map(|x| &x.1)
        .chain(tb.iter().take(8).map(|x| &x.1))
        .chain([&transfer, &recovery, &spend, &rebound])
        .chain(ta.iter().skip(8).map(|x| &x.1))
    {
        for input in tx.inputs().into_iter() {
            let p = input.previous_output();
            if seeds.contains_key(&p) {
                used.insert(p);
            }
        }
        for dep in tx.cell_deps().into_iter() {
            let p = dep.out_point();
            if code.contains_key(&p) {
                used_code.insert(p);
            }
        }
    }
    let seed_capacity: u64 = used.iter().map(|p| seeds[p]).sum();
    println!(
        "accepted_seed_funding cells={} capacity={seed_capacity}",
        used.len()
    );
    let code_capacity: u64 = used_code.iter().map(|p| code[p].0).sum();
    let mut distinct = std::collections::BTreeMap::new();
    for p in &used_code {
        distinct.entry(code[p].1).or_insert(code[p].0);
    }
    let unique_capacity: u64 = distinct.values().sum();
    println!(
        "used_code_deps cells={} capacity={code_capacity} distinct_data={} distinct_capacity={unique_capacity}",
        used_code.len(),
        distinct.len()
    );
}
