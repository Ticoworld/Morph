fn sign2(tx: TransactionView, op: u8, i: u8, j: u8, keys: &[&SigningKey]) -> TransactionView {
    let mut h = ckb_hash::new_blake2b();
    h.update(b"MORPH_RESEARCH_MULTI_POOL_V1");
    h.update(&[op]);
    h.update(tx.hash().as_slice());
    let mut digest = [0; 32];
    h.finalize(&mut digest);
    let mut w = vec![op, i, j];
    for k in keys {
        let s: Signature = k.sign_prehash(&digest).unwrap();
        w.extend_from_slice(&s.to_bytes());
    }
    tx.as_advanced_builder()
        .set_witnesses(vec![Bytes::from(w).pack()])
        .build()
}
fn data(records: &[Vec<u8>]) -> Bytes {
    let mut d = vec![records.len() as u8];
    for r in records {
        d.extend_from_slice(r);
    }
    Bytes::from(d)
}
fn rec(id: u8, wallet: &Script, beneficiary: &SigningKey) -> Vec<u8> {
    let mut r = vec![id; 32];
    r.extend(wallet.calc_script_hash().as_slice());
    r.extend(AMOUNT.to_le_bytes());
    r.extend(public(beneficiary));
    assert_eq!(r.len(), 105);
    r
}
fn seeded(ctx: &mut Context, id: u8, lock: &Script, cap: u64, records: &[Vec<u8>]) -> OutPoint {
    let p = OutPoint::new_builder()
        .tx_hash([id; 32].pack())
        .index(0u32)
        .build();
    ctx.create_cell_with_out_point(p.clone(), output(lock, cap), data(records));
    p
}
fn lock(ctx: &mut Context, code: &OutPoint, id: u8, owner: &SigningKey) -> Script {
    let mut args = vec![id];
    args.extend(public(owner));
    ctx.build_script_with_hash_type(code, ScriptHashType::Data1, args.into())
        .unwrap()
}
fn scripts(ctx: &mut Context) -> (OutPoint, OutPoint) {
    let binary = std::env::var("MULTI_POOL_LOCK_BIN").expect("MULTI_POOL_LOCK_BIN");
    let code = ctx.deploy_cell(std::fs::read(binary).unwrap().into());
    let wallet_code = ctx.deploy_cell(
        std::fs::read(std::env::var("POOL_LOCK_BIN").unwrap())
            .unwrap()
            .into(),
    );
    (code, wallet_code)
}
fn wallet(ctx: &mut Context, code: &OutPoint, beneficiary: &SigningKey) -> Script {
    ctx.build_script_with_hash_type(code, ScriptHashType::Data1, public(beneficiary).into())
        .unwrap()
}
fn add(
    ctx: &mut Context,
    p: OutPoint,
    pool: &Script,
    cap: u64,
    rs: &[Vec<u8>],
    owner: &SigningKey,
    beneficiary: &SigningKey,
) -> TransactionView {
    let tx = ctx.complete_tx(
        TransactionBuilder::default()
            .input(input(p))
            .output(output(pool, cap))
            .output_data(data(rs).pack())
            .build(),
    );
    sign2(tx, 1, (rs.len() - 1) as u8, 0, &[owner, beneficiary])
}
fn settlement(
    ctx: &mut Context,
    p: OutPoint,
    pool: &Script,
    cap: u64,
    remaining: &[Vec<u8>],
    wallet: &Script,
    idx: u8,
) -> TransactionView {
    let tx = ctx.complete_tx(
        TransactionBuilder::default()
            .input(input(p))
            .output(output(pool, cap - AMOUNT))
            .output_data(data(remaining).pack())
            .output(output(wallet, AMOUNT))
            .output_data(Bytes::new().pack())
            .build(),
    );
    sign2(tx, 3, idx, 0, &[])
}

#[test]
fn shared_pool_create_handoff_and_independent_recovery() {
    let mut ctx = Context::new_with_deterministic_rng();
    let (code, wallet_code) = scripts(&mut ctx);
    let (ka, kb) = (key(1), key(2));
    let beneficiaries: Vec<_> = (10..15).map(key).collect();
    let wallets: Vec<_> = beneficiaries
        .iter()
        .map(|b| wallet(&mut ctx, &wallet_code, b))
        .collect();
    let a = lock(&mut ctx, &code, 1, &ka);
    let b = lock(&mut ctx, &code, 2, &kb);
    let cap = 2_000 * CKB;
    let mut pa = seeded(&mut ctx, 101, &a, cap, &[]);
    let mut pb = seeded(&mut ctx, 102, &b, cap, &[]);
    let mut live = HashSet::from([pa.clone(), pb.clone()]);
    let mut ar = Vec::new();
    for n in 1..=4 {
        ar.push(rec(
            n,
            &wallets[(n - 1) as usize],
            &beneficiaries[(n - 1) as usize],
        ));
        let tx = add(
            &mut ctx,
            pa,
            &a,
            cap,
            &ar,
            &ka,
            &beneficiaries[(n - 1) as usize],
        );
        report(&format!("create_{n}"), &ctx, &tx);
        apply(&mut ctx, &mut live, &tx);
        pa = point(&tx, 0);
    }
    let mut overflow = ar.clone();
    overflow.push(rec(7, &wallets[4], &beneficiaries[4]));
    let too_many = add(
        &mut ctx,
        pa.clone(),
        &a,
        cap,
        &overflow,
        &ka,
        &beneficiaries[4],
    );
    assert!(ctx.verify_tx(&too_many, LIMIT).is_err());
    let br = vec![rec(8, &wallets[4], &beneficiaries[4])];
    let tx = add(&mut ctx, pb, &b, cap, &br, &kb, &beneficiaries[4]);
    report("create_b", &ctx, &tx);
    apply(&mut ctx, &mut live, &tx);
    pb = point(&tx, 0);
    let mut dest = vec![ar[1].clone()];
    dest.extend(br.clone());
    let remain = vec![ar[0].clone(), ar[2].clone(), ar[3].clone()];
    let tx = ctx.complete_tx(
        TransactionBuilder::default()
            .input(input(pa.clone()))
            .input(input(pb.clone()))
            .output(output(&a, cap))
            .output_data(data(&remain).pack())
            .output(output(&b, cap))
            .output_data(data(&dest).pack())
            .build(),
    );
    let tx = sign2(tx, 2, 1, 0, &[&ka, &kb]);
    report("handoff_4_to_1", &ctx, &tx);
    let underfunded = seeded(&mut ctx, 103, &b, 331 * CKB, &br);
    let poor = ctx.complete_tx(
        TransactionBuilder::default()
            .input(input(pa.clone()))
            .input(input(underfunded))
            .output(output(&a, cap))
            .output_data(data(&remain).pack())
            .output(output(&b, 331 * CKB))
            .output_data(data(&dest).pack())
            .build(),
    );
    let poor = sign2(poor, 2, 1, 0, &[&ka, &kb]);
    assert!(ctx.verify_tx(&poor, LIMIT).is_err());
    let wrong_auth = sign2(tx.clone(), 2, 1, 0, &[&ka, &beneficiaries[0]]);
    assert!(ctx.verify_tx(&wrong_auth, LIMIT).is_err());
    let mut bad = remain.clone();
    bad[0][50] ^= 1;
    let mut d: Vec<_> = tx.outputs_data().into_iter().collect();
    d[0] = data(&bad).pack();
    let altered = sign2(
        tx.clone().as_advanced_builder().set_outputs_data(d).build(),
        2,
        1,
        0,
        &[&ka, &kb],
    );
    assert!(ctx.verify_tx(&altered, LIMIT).is_err());
    apply(&mut ctx, &mut live, &tx);
    pa = point(&tx, 0);
    pb = point(&tx, 1);
    let wrong = settlement(&mut ctx, pb.clone(), &b, cap, &[], &wallets[1], 0);
    assert!(ctx.verify_tx(&wrong, LIMIT).is_err()); // would erase B's other beneficiary
    let paid_existing = settlement(&mut ctx, pb, &b, cap, &dest[..1], &wallets[4], 1);
    report("settle_existing_b", &ctx, &paid_existing);
    apply(&mut ctx, &mut live, &paid_existing);
    pb = point(&paid_existing, 0);
    let paid_moved = settlement(&mut ctx, pb, &b, cap - AMOUNT, &[], &wallets[1], 0);
    report("settle_moved", &ctx, &paid_moved);
    apply(&mut ctx, &mut live, &paid_moved);
    let paid_a = settlement(&mut ctx, pa, &a, cap, &remain[1..], &wallets[0], 0);
    report("settle_unrelated_a", &ctx, &paid_a);
    apply(&mut ctx, &mut live, &paid_a);
    let last = settlement(
        &mut ctx,
        point(&paid_a, 0),
        &a,
        cap - AMOUNT,
        &remain[1..2],
        &wallets[3],
        1,
    );
    report("settle_fourth", &ctx, &last);
    apply(&mut ctx, &mut live, &last);
    let third = settlement(
        &mut ctx,
        point(&last, 0),
        &a,
        cap - 2 * AMOUNT,
        &[],
        &wallets[2],
        0,
    );
    report("settle_third", &ctx, &third);
    apply(&mut ctx, &mut live, &third);
    let sink_code = ctx.deploy_cell(ALWAYS_SUCCESS.clone());
    let sink = ctx
        .build_script_with_hash_type(&sink_code, ScriptHashType::Data1, Bytes::new())
        .unwrap();
    let spend = ctx.complete_tx(
        TransactionBuilder::default()
            .input(input(point(&paid_moved, 1)))
            .output(output(&sink, AMOUNT))
            .output_data(Bytes::new().pack())
            .build(),
    );
    let wrong_key = sign(spend.clone(), 4, &[&beneficiaries[0]]);
    assert!(ctx.verify_tx(&wrong_key, LIMIT).is_err());
    let spend = sign(spend, 4, &[&beneficiaries[1]]);
    report("moved_beneficiary_spend", &ctx, &spend);
    apply(&mut ctx, &mut live, &spend);
    let total: u64 = live
        .iter()
        .map(|p| u64::from(ctx.get_cell(p).unwrap().0.capacity()))
        .sum();
    assert_eq!(total, 2 * cap);
}

#[test]
fn pooled_and_independent_scaling_vm() {
    let mut ctx = Context::new_with_deterministic_rng();
    let (code, wallet_code) = scripts(&mut ctx);
    let (owner, ben) = (key(1), key(9));
    let wallet = wallet(&mut ctx, &wallet_code, &ben);
    for n in 1..=4usize {
        let pooled = lock(&mut ctx, &code, 10 + n as u8, &owner);
        let rights: Vec<_> = (1..=n).map(|i| rec(i as u8, &wallet, &ben)).collect();
        let occupied = output(&pooled, 0)
            .occupied_capacity(Capacity::bytes(data(&rights).len()).unwrap())
            .unwrap()
            .as_u64();
        let cap = occupied + n as u64 * AMOUNT;
        let p = seeded(&mut ctx, 110 + n as u8, &pooled, cap, &rights);
        let mut live = HashSet::from([p.clone()]);
        let tx = settlement(&mut ctx, p, &pooled, cap, &rights[1..], &wallet, 0);
        report(&format!("scale_pool_{n}"), &ctx, &tx);
        apply(&mut ctx, &mut live, &tx);
        let mut next = point(&tx, 0);
        for j in 1..n {
            let tx = settlement(
                &mut ctx,
                next,
                &pooled,
                cap - j as u64 * AMOUNT,
                &rights[j + 1..],
                &wallet,
                0,
            );
            ctx.verify_tx(&tx, LIMIT).unwrap();
            apply(&mut ctx, &mut live, &tx);
            next = point(&tx, 0);
        }
        let total: u64 = live
            .iter()
            .map(|p| u64::from(ctx.get_cell(p).unwrap().0.capacity()))
            .sum();
        assert_eq!(total, cap);
        let mut independent_occupied = 0;
        let mut independent_funding = 0;
        for j in 0..n {
            let l = lock(&mut ctx, &code, 30 + (n * 4 + j) as u8, &owner);
            let one = [rights[j].clone()];
            let o = output(&l, 0)
                .occupied_capacity(Capacity::bytes(data(&one).len()).unwrap())
                .unwrap()
                .as_u64();
            let c = o + AMOUNT;
            independent_occupied += o;
            independent_funding += c;
            let p = seeded(&mut ctx, 140 + (n * 4 + j) as u8, &l, c, &one);
            let tx = settlement(&mut ctx, p, &l, c, &[], &wallet, 0);
            let cycles = ctx.verify_tx(&tx, LIMIT).unwrap();
            if j == 0 {
                println!(
                    "scale_independent_{n}: one_settle_cycles={cycles} one_settle_bytes={}",
                    tx.data().as_slice().len()
                );
            }
        }
        println!(
            "scale_{n}: pool_occupied={occupied} pool_funding={cap} independent_occupied={independent_occupied} independent_funding={independent_funding}"
        );
    }
}
