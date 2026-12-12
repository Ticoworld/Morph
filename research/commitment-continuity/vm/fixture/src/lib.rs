#[cfg(test)]
mod tests {
    include!("multi.rs");
    include!("adapter.rs");
    use ckb_testtool::{
        builtin::ALWAYS_SUCCESS,
        ckb_types::{
            bytes::Bytes,
            core::{Capacity, ScriptHashType, TransactionBuilder, TransactionView},
            packed::{CellInput, CellOutput, OutPoint, Script},
            prelude::*,
        },
        context::Context,
    };
    use k256::ecdsa::{Signature, SigningKey, signature::hazmat::PrehashSigner};
    use std::collections::HashSet;

    const CKB: u64 = 100_000_000;
    const CAP: u64 = 1_000 * CKB;
    const AMOUNT: u64 = 150 * CKB;
    const LIMIT: u64 = 100_000_000;

    fn key(n: u8) -> SigningKey {
        SigningKey::from_slice(&[n; 32]).unwrap()
    }
    fn public(k: &SigningKey) -> Vec<u8> {
        k.verifying_key().to_sec1_point(true).as_bytes().to_vec()
    }
    fn digest(op: u8, tx: &TransactionView) -> [u8; 32] {
        let mut h = ckb_hash::new_blake2b();
        h.update(b"MORPH_RESEARCH_POOL_V1");
        h.update(&[op]);
        h.update(tx.hash().as_slice());
        let mut out = [0; 32];
        h.finalize(&mut out);
        out
    }
    fn sign(tx: TransactionView, op: u8, keys: &[&SigningKey]) -> TransactionView {
        let d = digest(op, &tx);
        let mut w = vec![op];
        for k in keys {
            let s: Signature = k.sign_prehash(&d).unwrap();
            w.extend_from_slice(&s.to_bytes());
        }
        tx.as_advanced_builder()
            .set_witnesses(vec![Bytes::from(w).pack()])
            .build()
    }
    fn output(lock: &Script, cap: u64) -> CellOutput {
        CellOutput::new_builder()
            .capacity(cap)
            .lock(lock.clone())
            .build()
    }
    fn input(point: OutPoint) -> CellInput {
        CellInput::new_builder().previous_output(point).build()
    }
    fn apply(ctx: &mut Context, live: &mut HashSet<OutPoint>, tx: &TransactionView) {
        let inputs: Vec<_> = tx
            .inputs()
            .into_iter()
            .map(|i| i.previous_output())
            .collect();
        assert!(inputs.iter().all(|p| live.contains(p)));
        assert_eq!(inputs.iter().collect::<HashSet<_>>().len(), inputs.len());
        let input_total: u64 = inputs
            .iter()
            .map(|p| {
                let (o, _) = ctx.get_cell(p).unwrap();
                u64::from(o.capacity())
            })
            .sum();
        let output_total: u64 = tx
            .outputs()
            .into_iter()
            .map(|o| u64::from(o.capacity()))
            .sum();
        assert_eq!(input_total, output_total); // This synthetic fixture uses zero fees.
        for p in inputs {
            assert!(live.remove(&p));
        }
        for (i, (out, data)) in tx
            .outputs()
            .into_iter()
            .zip(tx.outputs_data().into_iter())
            .enumerate()
        {
            let occupied = out
                .occupied_capacity(Capacity::bytes(data.raw_data().len()).unwrap())
                .unwrap()
                .as_u64();
            assert!(u64::from(out.capacity()) >= occupied);
            let p = OutPoint::new_builder()
                .tx_hash(tx.hash())
                .index(i as u32)
                .build();
            assert!(live.insert(p.clone()));
            ctx.create_cell_with_out_point(p, out, data.raw_data());
        }
    }
    fn point(tx: &TransactionView, i: u32) -> OutPoint {
        OutPoint::new_builder().tx_hash(tx.hash()).index(i).build()
    }
    fn report(name: &str, ctx: &Context, tx: &TransactionView) {
        let cycles = ctx.verify_tx(tx, LIMIT).unwrap();
        let occupied: Vec<u64> = tx
            .outputs()
            .into_iter()
            .zip(tx.outputs_data().into_iter())
            .map(|(o, d)| {
                o.occupied_capacity(Capacity::bytes(d.raw_data().len()).unwrap())
                    .unwrap()
                    .as_u64()
            })
            .collect();
        println!(
            "{name}: cycles={cycles} bytes={} occupied_shannons={occupied:?}",
            tx.data().as_slice().len()
        );
    }

    #[test]
    fn pooled_commitment_lifecycle_vm() {
        let mut ctx = Context::new_with_deterministic_rng();
        let binary =
            std::env::var("POOL_LOCK_BIN").expect("POOL_LOCK_BIN points to built experimental ELF");
        let code = ctx.deploy_cell(std::fs::read(binary).unwrap().into());
        let beneficiary_code = ctx.deploy_cell(ALWAYS_SUCCESS.clone());
        let akey = key(1);
        let bkey = key(2);
        let beneficiary_key = key(3);
        let beneficiary = ctx
            .build_script_with_hash_type(
                &code,
                ScriptHashType::Data1,
                public(&beneficiary_key).into(),
            )
            .unwrap();
        let destination = ctx
            .build_script_with_hash_type(&beneficiary_code, ScriptHashType::Data1, Bytes::new())
            .unwrap();
        let make_lock = |ctx: &mut Context, id: u8, k: &SigningKey| {
            let mut args = vec![id];
            args.extend(public(k));
            ctx.build_script_with_hash_type(&code, ScriptHashType::Data1, args.into())
                .unwrap()
        };
        let a = make_lock(&mut ctx, 1, &akey);
        let b = make_lock(&mut ctx, 2, &bkey);
        let empty = vec![0u8; 106];
        let mut terms = vec![1];
        terms.extend([7u8; 32]);
        terms.extend(beneficiary.calc_script_hash().as_slice());
        terms.extend(AMOUNT.to_le_bytes());
        terms.extend(public(&beneficiary_key));
        assert_eq!(terms.len(), 106);
        let ia = OutPoint::new_builder()
            .tx_hash([11u8; 32].pack())
            .index(0u32)
            .build();
        let ib = OutPoint::new_builder()
            .tx_hash([12u8; 32].pack())
            .index(0u32)
            .build();
        ctx.create_cell_with_out_point(ia.clone(), output(&a, CAP), Bytes::from(empty.clone()));
        ctx.create_cell_with_out_point(ib.clone(), output(&b, CAP), Bytes::from(empty.clone()));
        let mut live = HashSet::from([ia.clone(), ib.clone()]);
        let create = ctx.complete_tx(
            TransactionBuilder::default()
                .input(input(ia))
                .output(output(&a, CAP))
                .output_data(Bytes::from(terms.clone()).pack())
                .build(),
        );
        let create = sign(create, 1, &[&akey, &beneficiary_key]);
        report("create", &ctx, &create);
        let bad_create = sign(create.clone(), 1, &[&akey, &bkey]);
        assert!(ctx.verify_tx(&bad_create, LIMIT).is_err());
        apply(&mut ctx, &mut live, &create);
        let swap = ctx.complete_tx(
            TransactionBuilder::default()
                .input(input(point(&create, 0)))
                .input(input(ib))
                .output(output(&a, CAP))
                .output_data(Bytes::from(empty.clone()).pack())
                .output(output(&b, CAP))
                .output_data(Bytes::from(terms.clone()).pack())
                .build(),
        );
        let swap = sign(swap, 2, &[&akey, &bkey]);
        report("handoff", &ctx, &swap);
        let bad_auth = sign(swap.clone(), 2, &[&akey, &beneficiary_key]);
        assert!(ctx.verify_tx(&bad_auth, LIMIT).is_err());
        let poor_b = OutPoint::new_builder()
            .tx_hash([13u8; 32].pack())
            .index(0u32)
            .build();
        ctx.create_cell_with_out_point(
            poor_b.clone(),
            output(&b, 250 * CKB),
            Bytes::from(empty.clone()),
        );
        let underfunded = ctx.complete_tx(
            TransactionBuilder::default()
                .input(input(point(&create, 0)))
                .input(input(poor_b))
                .output(output(&a, CAP))
                .output_data(Bytes::from(empty.clone()).pack())
                .output(output(&b, 250 * CKB))
                .output_data(Bytes::from(terms.clone()).pack())
                .build(),
        );
        let underfunded = sign(underfunded, 2, &[&akey, &bkey]);
        assert!(ctx.verify_tx(&underfunded, LIMIT).is_err());
        let mut changed = terms.clone();
        changed[1] ^= 1;
        let mut data: Vec<_> = swap.outputs_data().into_iter().collect();
        data[1] = Bytes::from(changed).pack();
        let altered = swap
            .clone()
            .as_advanced_builder()
            .set_outputs_data(data)
            .build();
        let altered = sign(altered, 2, &[&akey, &bkey]);
        assert!(ctx.verify_tx(&altered, LIMIT).is_err());
        apply(&mut ctx, &mut live, &swap);
        let settle = ctx.complete_tx(
            TransactionBuilder::default()
                .input(input(point(&swap, 1)))
                .output(output(&b, CAP - AMOUNT))
                .output_data(Bytes::from(empty).pack())
                .output(output(&beneficiary, AMOUNT))
                .output_data(Bytes::new().pack())
                .build(),
        );
        let settle = sign(settle, 3, &[]);
        report("settlement", &ctx, &settle);
        let mut outputs: Vec<_> = settle.outputs().into_iter().collect();
        outputs[1] = output(&a, AMOUNT);
        let wrong_payout = settle
            .clone()
            .as_advanced_builder()
            .set_outputs(outputs)
            .build();
        assert!(ctx.verify_tx(&wrong_payout, LIMIT).is_err());
        apply(&mut ctx, &mut live, &settle);
        assert!(!live.contains(&point(&swap, 1)));
        let spend = ctx.complete_tx(
            TransactionBuilder::default()
                .input(input(point(&settle, 1)))
                .output(output(&destination, AMOUNT))
                .output_data(Bytes::new().pack())
                .build(),
        );
        let wrong_key = sign(spend.clone(), 4, &[&akey]);
        assert!(ctx.verify_tx(&wrong_key, LIMIT).is_err());
        let spend = sign(spend, 4, &[&beneficiary_key]);
        report("beneficiary_spend", &ctx, &spend);
        apply(&mut ctx, &mut live, &spend);
    }
}
