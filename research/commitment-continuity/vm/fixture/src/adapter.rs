use morph_script_common::{
    blake2b256,
    factory_multi_asset::{FactoryMultiAssetHeaderFields, FactoryMultiAssetStateHeader},
    factory_participants_commitment,
};

fn adapter_records(rs: &[Vec<u8>]) -> Vec<u8> {
    let mut d = vec![rs.len() as u8];
    for r in rs {
        d.extend_from_slice(r);
    }
    d
}
fn adapter_record(id: u8, wallet: &Script, ben: &SigningKey) -> Vec<u8> {
    let pk = public(ben);
    let mut r = Vec::new();
    r.extend_from_slice(&blake2b256(&[&pk]));
    r.extend([id; 32]);
    r.extend([1, 0]);
    r.extend([0; 32]);
    r.extend((AMOUNT as u128).to_le_bytes());
    r.extend(wallet.calc_script_hash().as_slice());
    r.extend(pk);
    assert_eq!(r.len(), 179);
    r
}
fn roster(keys: &[(u8, SigningKey)]) -> [u8; 32] {
    let ids: Vec<[u8; 32]> = keys.iter().map(|(id, _)| [*id; 32]).collect();
    let pubs: Vec<Vec<u8>> = keys.iter().map(|(_, k)| public(k)).collect();
    let entries: Vec<(&[u8], &[u8])> = ids
        .iter()
        .zip(pubs.iter())
        .map(|(a, b)| (a.as_slice(), b.as_slice()))
        .collect();
    factory_participants_commitment(2, &entries)
}
fn adapter_initial(id: u8, members: &[(u8, SigningKey)]) -> Vec<u8> {
    let list = adapter_records(&[]);
    let fields = FactoryMultiAssetHeaderFields {
        chain_id: [9; 32],
        factory_id: [id; 32],
        update_number: 1,
        state_root: blake2b256(&[b"RESEARCH_COMMITMENT_LIST_V1", &list]),
        participants_commitment: roster(members),
        access_manifest_root: [0; 32],
        non_interference_digest: [0; 32],
        challenge_policy_commitment: [8; 32],
        content_root: [7; 32],
        outpoint_root: [6; 32],
        vault_count: 1,
    };
    let mut data = fields.encode().unwrap().to_vec();
    data.extend(list);
    data
}
fn adapter_next(before: &[u8], rs: &[Vec<u8>]) -> Bytes {
    let mut fields = FactoryMultiAssetStateHeader::parse(&before[..306])
        .unwrap()
        .fields();
    fields.update_number += 1;
    let list = adapter_records(rs);
    fields.state_root = blake2b256(&[b"RESEARCH_COMMITMENT_LIST_V1", &list]);
    let mut data = fields.encode().unwrap().to_vec();
    data.extend(list);
    Bytes::from(data)
}
fn factory_signatures(
    tx: &TransactionView,
    output_index: usize,
    members: &[(u8, SigningKey)],
) -> Vec<u8> {
    let data = tx.outputs_data().get(output_index).unwrap().raw_data();
    factory_signatures_from_header(tx, &data, members)
}
fn factory_signatures_from_header(
    tx: &TransactionView,
    data: &[u8],
    members: &[(u8, SigningKey)],
) -> Vec<u8> {
    let h = FactoryMultiAssetStateHeader::parse(&data[..306]).unwrap();
    let scoped = blake2b256(&[b"RESEARCH_MORPH_ADAPTER_UPDATE_V1", tx.hash().as_slice()]);
    let d = h.update_signing_digest(&scoped).unwrap();
    let mut w = vec![1, 0, 2, 2];
    for (id, k) in members {
        let s: Signature = k.sign_prehash(&d).unwrap();
        w.extend([*id; 32]);
        w.extend(public(k));
        w.extend(s.to_bytes());
    }
    w
}
fn adapter_close(
    ctx: &mut Context,
    p: OutPoint,
    cap: u64,
    state: &[u8],
    payout: &Script,
    members: &[(u8, SigningKey)],
) -> TransactionView {
    let tx = ctx.complete_tx(
        TransactionBuilder::default()
            .input(input(p))
            .output(output(payout, cap))
            .output_data(Bytes::new().pack())
            .build(),
    );
    let mut witness = vec![4, 0, 0];
    witness.extend(factory_signatures_from_header(&tx, state, members));
    tx.as_advanced_builder()
        .set_witnesses(vec![Bytes::from(witness).pack()])
        .build()
}
fn adapter_sign(
    tx: TransactionView,
    op: u8,
    i: u8,
    j: u8,
    a: &[(u8, SigningKey)],
    b: Option<&[(u8, SigningKey)]>,
    ben: Option<&SigningKey>,
) -> TransactionView {
    let mut w = vec![op, i, j];
    w.extend(factory_signatures(&tx, 0, a));
    if let Some(m) = b {
        w.extend(factory_signatures(&tx, 1, m));
    }
    if let Some(k) = ben {
        let d = blake2b256(&[b"RESEARCH_COMMITMENT_CONSENT_V1", tx.hash().as_slice()]);
        let s: Signature = k.sign_prehash(&d).unwrap();
        w.extend(s.to_bytes());
    }
    tx.as_advanced_builder()
        .set_witnesses(vec![Bytes::from(w).pack()])
        .build()
}
fn adapter_settle(
    ctx: &mut Context,
    p: OutPoint,
    lock: &Script,
    cap: u64,
    before: &[u8],
    rs: &[Vec<u8>],
    payout: &Script,
    idx: u8,
) -> TransactionView {
    let tx = ctx.complete_tx(
        TransactionBuilder::default()
            .input(input(p))
            .output(output(lock, cap - AMOUNT))
            .output_data(adapter_next(before, rs).pack())
            .output(output(payout, AMOUNT))
            .output_data(Bytes::new().pack())
            .build(),
    );
    tx.as_advanced_builder()
        .set_witnesses(vec![Bytes::from(vec![3, idx, 0]).pack()])
        .build()
}

#[test]
fn morph_header_right_and_unanimous_roster_vm() {
    let mut ctx = Context::new_with_deterministic_rng();
    let code = ctx.deploy_cell(
        std::fs::read(std::env::var("MORPH_ADAPTER_BIN").expect("MORPH_ADAPTER_BIN"))
            .unwrap()
            .into(),
    );
    let wallet_code = ctx.deploy_cell(
        std::fs::read(std::env::var("POOL_LOCK_BIN").unwrap())
            .unwrap()
            .into(),
    );
    for (name, point) in [
        ("adapter_code_dep", &code),
        ("wallet_code_dep", &wallet_code),
    ] {
        let (cell, bytes) = ctx.get_cell(point).unwrap();
        println!(
            "{name}: occupied={} data_bytes={}",
            u64::from(cell.capacity()),
            bytes.len()
        );
    }
    let (ka, kb) = (
        vec![(1, key(1)), (2, key(2))],
        vec![(3, key(3)), (4, key(4))],
    );
    let bens = [key(10), key(11)];
    let wallets: Vec<_> = bens
        .iter()
        .map(|k| {
            ctx.build_script_with_hash_type(&wallet_code, ScriptHashType::Data1, public(k).into())
                .unwrap()
        })
        .collect();
    let owners: Vec<_> = [&ka[0].1, &kb[0].1]
        .iter()
        .map(|k| {
            ctx.build_script_with_hash_type(&wallet_code, ScriptHashType::Data1, public(k).into())
                .unwrap()
        })
        .collect();
    let a = ctx
        .build_script_with_hash_type(&code, ScriptHashType::Data1, vec![41u8; 32].into())
        .unwrap();
    let b = ctx
        .build_script_with_hash_type(&code, ScriptHashType::Data1, vec![42u8; 32].into())
        .unwrap();
    let cap = 2000 * CKB;
    let mut da = adapter_initial(41, &ka);
    let db = adapter_initial(42, &kb);
    let pa = OutPoint::new_builder()
        .tx_hash([51u8; 32].pack())
        .index(0u32)
        .build();
    let pb = OutPoint::new_builder()
        .tx_hash([52u8; 32].pack())
        .index(0u32)
        .build();
    ctx.create_cell_with_out_point(pa.clone(), output(&a, cap), Bytes::from(da.clone()));
    ctx.create_cell_with_out_point(pb.clone(), output(&b, cap), Bytes::from(db.clone()));
    let mut live = HashSet::from([pa.clone(), pb.clone()]);
    let mut pa = pa;
    let rights: Vec<_> = (0..2)
        .map(|i| adapter_record((i + 1) as u8, &wallets[i], &bens[i]))
        .collect();
    for n in 1..=2 {
        let next = adapter_next(&da, &rights[..n]);
        let tx = ctx.complete_tx(
            TransactionBuilder::default()
                .input(input(pa))
                .output(output(&a, cap))
                .output_data(next.clone().pack())
                .build(),
        );
        let tx = adapter_sign(tx, 1, (n - 1) as u8, 0, &ka, None, Some(&bens[n - 1]));
        report(&format!("adapter_create_{n}"), &ctx, &tx);
        let wrong = adapter_sign(
            tx.clone(),
            1,
            (n - 1) as u8,
            0,
            &[(1, key(1)), (2, key(9))],
            None,
            Some(&bens[n - 1]),
        );
        assert!(ctx.verify_tx(&wrong, LIMIT).is_err());
        apply(&mut ctx, &mut live, &tx);
        pa = point(&tx, 0);
        da = next.to_vec();
    }
    let aout = adapter_next(&da, &rights[1..]);
    let bout = adapter_next(&db, &rights[..1]);
    let tx = ctx.complete_tx(
        TransactionBuilder::default()
            .input(input(pa))
            .input(input(pb))
            .output(output(&a, cap))
            .output_data(aout.clone().pack())
            .output(output(&b, cap))
            .output_data(bout.clone().pack())
            .build(),
    );
    let tx = adapter_sign(tx, 2, 0, 0, &ka, Some(&kb), None);
    report("adapter_partition", &ctx, &tx);
    let poor = OutPoint::new_builder()
        .tx_hash([53u8; 32].pack())
        .index(0u32)
        .build();
    ctx.create_cell_with_out_point(poor.clone(), output(&b, 700 * CKB), Bytes::from(db.clone()));
    let bad_funding = ctx.complete_tx(
        TransactionBuilder::default()
            .input(tx.inputs().get(0).unwrap())
            .input(input(poor))
            .output(output(&a, cap))
            .output_data(aout.clone().pack())
            .output(output(&b, 700 * CKB))
            .output_data(bout.clone().pack())
            .build(),
    );
    let bad_funding = adapter_sign(bad_funding, 2, 0, 0, &ka, Some(&kb), None);
    assert!(ctx.verify_tx(&bad_funding, LIMIT).is_err());
    let wrong = adapter_sign(
        tx.clone(),
        2,
        0,
        0,
        &ka,
        Some(&[(3, key(3)), (4, key(9))]),
        None,
    );
    assert!(ctx.verify_tx(&wrong, LIMIT).is_err());
    let mut altered = rights[1].clone();
    altered[120] ^= 1;
    let mut data: Vec<_> = tx.outputs_data().into_iter().collect();
    data[0] = adapter_next(&da, &[altered]).pack();
    let altered = adapter_sign(
        tx.clone()
            .as_advanced_builder()
            .set_outputs_data(data)
            .build(),
        2,
        0,
        0,
        &ka,
        Some(&kb),
        None,
    );
    assert!(ctx.verify_tx(&altered, LIMIT).is_err());
    apply(&mut ctx, &mut live, &tx);
    let early_close = adapter_close(&mut ctx, point(&tx, 0), cap, &aout, &owners[0], &ka);
    assert!(ctx.verify_tx(&early_close, LIMIT).is_err());
    let empty_b = adapter_next(&bout, &[]);
    let combined_a = adapter_next(&aout, &rights);
    let repool = ctx.complete_tx(
        TransactionBuilder::default()
            .input(input(point(&tx, 1)))
            .input(input(point(&tx, 0)))
            .output(output(&b, cap))
            .output_data(empty_b.pack())
            .output(output(&a, cap))
            .output_data(combined_a.pack())
            .build(),
    );
    let repool = adapter_sign(repool, 2, 0, 0, &kb, Some(&ka), None);
    report("adapter_repool_alternate", &ctx, &repool);
    let sa = adapter_settle(&mut ctx, point(&tx, 0), &a, cap, &aout, &[], &wallets[1], 0);
    report("adapter_settle_unmoved", &ctx, &sa);
    apply(&mut ctx, &mut live, &sa);
    let sb = adapter_settle(&mut ctx, point(&tx, 1), &b, cap, &bout, &[], &wallets[0], 0);
    let mut redirected: Vec<_> = sb.outputs().into_iter().collect();
    redirected[1] = output(&wallets[1], AMOUNT);
    assert!(
        ctx.verify_tx(
            &sb.clone()
                .as_advanced_builder()
                .set_outputs(redirected)
                .build(),
            LIMIT
        )
        .is_err()
    );
    report("adapter_settle_moved", &ctx, &sb);
    apply(&mut ctx, &mut live, &sb);
    let final_a = sa.outputs_data().get(0).unwrap().raw_data();
    let final_b = sb.outputs_data().get(0).unwrap().raw_data();
    let close_a = adapter_close(
        &mut ctx,
        point(&sa, 0),
        cap - AMOUNT,
        &final_a,
        &owners[0],
        &ka,
    );
    let wrong_close = adapter_close(
        &mut ctx,
        point(&sa, 0),
        cap - AMOUNT,
        &final_a,
        &owners[0],
        &[(1, key(1)), (2, key(9))],
    );
    assert!(ctx.verify_tx(&wrong_close, LIMIT).is_err());
    report("adapter_close_a", &ctx, &close_a);
    apply(&mut ctx, &mut live, &close_a);
    let close_b = adapter_close(
        &mut ctx,
        point(&sb, 0),
        cap - AMOUNT,
        &final_b,
        &owners[1],
        &kb,
    );
    report("adapter_close_b", &ctx, &close_b);
    apply(&mut ctx, &mut live, &close_b);
    let total: u64 = live
        .iter()
        .map(|p| u64::from(ctx.get_cell(p).unwrap().0.capacity()))
        .sum();
    assert_eq!(total, 2 * cap);
}

#[test]
fn adapter_pooled_vs_independent_vm() {
    let mut ctx = Context::new_with_deterministic_rng();
    let code = ctx.deploy_cell(
        std::fs::read(std::env::var("MORPH_ADAPTER_BIN").unwrap())
            .unwrap()
            .into(),
    );
    let wallet_code = ctx.deploy_cell(
        std::fs::read(std::env::var("POOL_LOCK_BIN").unwrap())
            .unwrap()
            .into(),
    );
    let members = vec![(1, key(1)), (2, key(2))];
    let bens = [key(10), key(11)];
    let wallets: Vec<_> = bens
        .iter()
        .map(|k| {
            ctx.build_script_with_hash_type(&wallet_code, ScriptHashType::Data1, public(k).into())
                .unwrap()
        })
        .collect();
    let rights: Vec<_> = (0..2)
        .map(|i| adapter_record((i + 1) as u8, &wallets[i], &bens[i]))
        .collect();
    for n in 1..=2 {
        let lock = ctx
            .build_script_with_hash_type(
                &code,
                ScriptHashType::Data1,
                vec![70 + n as u8; 32].into(),
            )
            .unwrap();
        let initial = adapter_initial(70 + n as u8, &members);
        let state = adapter_next(&initial, &rights[..n]);
        let occupied = output(&lock, 0)
            .occupied_capacity(Capacity::bytes(state.len()).unwrap())
            .unwrap()
            .as_u64();
        let cap = occupied + n as u64 * AMOUNT;
        let p = OutPoint::new_builder()
            .tx_hash([80 + n as u8; 32].pack())
            .index(0u32)
            .build();
        ctx.create_cell_with_out_point(p.clone(), output(&lock, cap), state.clone());
        let tx = adapter_settle(
            &mut ctx,
            p,
            &lock,
            cap,
            &state,
            &rights[1..n],
            &wallets[0],
            0,
        );
        report(&format!("adapter_scale_{n}"), &ctx, &tx);
        println!("adapter_funding_{n}: occupied={occupied} capacity={cap}");
    }
}

#[test]
fn single_owner_two_to_zero_comparison_vm() {
    let mut ctx = Context::new_with_deterministic_rng();
    let (code, wallet_code) = scripts(&mut ctx);
    let (ka, kb) = (key(1), key(2));
    let bens = [key(10), key(11)];
    let wallets: Vec<_> = bens
        .iter()
        .map(|k| wallet(&mut ctx, &wallet_code, k))
        .collect();
    let rights: Vec<_> = (0..2)
        .map(|i| rec((i + 1) as u8, &wallets[i], &bens[i]))
        .collect();
    let a = lock(&mut ctx, &code, 1, &ka);
    let b = lock(&mut ctx, &code, 2, &kb);
    let cap = 2000 * CKB;
    let pa = seeded(&mut ctx, 91, &a, cap, &rights);
    let pb = seeded(&mut ctx, 92, &b, cap, &[]);
    let tx = ctx.complete_tx(
        TransactionBuilder::default()
            .input(input(pa))
            .input(input(pb))
            .output(output(&a, cap))
            .output_data(data(&rights[1..]).pack())
            .output(output(&b, cap))
            .output_data(data(&rights[..1]).pack())
            .build(),
    );
    let tx = sign2(tx, 2, 0, 0, &[&ka, &kb]);
    report("single_owner_partition_2_to_0", &ctx, &tx);
}
