#![cfg_attr(target_arch = "riscv64", no_std)]
#![cfg_attr(target_arch = "riscv64", no_main)]

#[cfg(target_arch = "riscv64")]
mod vm {
    use alloc::vec::Vec;
    use ckb_std::{
        ckb_constants::Source,
        high_level::{
            load_cell_capacity, load_cell_data, load_cell_lock, load_cell_lock_hash,
            load_cell_occupied_capacity, load_cell_type, load_script, load_tx_hash, load_witness,
        },
    };
    use k256::ecdsa::{Signature, VerifyingKey, signature::hazmat::PrehashVerifier};

    const RECORD: usize = 105; // identity, payout hash, amount, beneficiary key
    const MAX: usize = 4;
    fn amount(r: &[u8]) -> u64 {
        let mut n = [0; 8];
        n.copy_from_slice(&r[64..72]);
        u64::from_le_bytes(n)
    }
    fn records(d: &[u8]) -> Result<Vec<&[u8]>, ()> {
        let n = *d.first().ok_or(())? as usize;
        if n > MAX || d.len() != 1 + n * RECORD {
            return Err(());
        }
        let mut prev: Option<&[u8]> = None;
        let mut out = Vec::new();
        for r in d[1..].chunks_exact(RECORD) {
            if r[..32].iter().all(|b| *b == 0)
                || r[32..64].iter().all(|b| *b == 0)
                || amount(r) == 0
                || VerifyingKey::from_sec1_bytes(&r[72..105]).is_err()
                || prev.is_some_and(|p| p >= &r[..32])
            {
                return Err(());
            }
            prev = Some(&r[..32]);
            out.push(r);
        }
        Ok(out)
    }
    fn signed(key: &[u8], sig: &[u8], op: u8, tx: &[u8; 32]) -> bool {
        let mut h = ckb_hash::new_blake2b();
        h.update(b"MORPH_RESEARCH_MULTI_POOL_V1");
        h.update(&[op]);
        h.update(tx);
        let mut digest = [0; 32];
        h.finalize(&mut digest);
        match (
            VerifyingKey::from_sec1_bytes(key),
            Signature::from_slice(sig),
        ) {
            (Ok(k), Ok(s)) => k.verify_prehash(&digest, &s).is_ok(),
            _ => false,
        }
    }
    fn pool(i: usize, s: Source) -> Result<(ckb_std::ckb_types::packed::Script, Vec<u8>, u64), ()> {
        let lock = load_cell_lock(i, s).map_err(|_| ())?;
        let data = load_cell_data(i, s).map_err(|_| ())?;
        let cap = load_cell_capacity(i, s).map_err(|_| ())?;
        if lock.args().raw_data().len() != 34 || load_cell_type(i, s).map_err(|_| ())?.is_some() {
            return Err(());
        }
        let sum = records(&data)?
            .iter()
            .try_fold(0u64, |s, r| s.checked_add(amount(r)).ok_or(()))?;
        if cap.checked_sub(sum).ok_or(())? < load_cell_occupied_capacity(i, s).map_err(|_| ())? {
            return Err(());
        }
        Ok((lock, data, cap))
    }
    fn removed(d: &[u8], i: usize) -> Result<(Vec<u8>, &[u8]), ()> {
        let r = records(d)?;
        let selected = *r.get(i).ok_or(())?;
        let mut result = Vec::new();
        result.push((r.len() - 1) as u8);
        for (j, item) in r.iter().enumerate() {
            if i != j {
                result.extend_from_slice(item);
            }
        }
        Ok((result, selected))
    }
    pub fn run() -> Result<(), ()> {
        let own = load_script().map_err(|_| ())?;
        let w = load_witness(0, Source::Input).map_err(|_| ())?;
        if w.len() < 3 {
            return Err(());
        }
        let (op, i, j) = (w[0], w[1] as usize, w[2] as usize);
        let tx = load_tx_hash().map_err(|_| ())?;
        let (a, before, ca) = pool(0, Source::Input)?;
        let (ao, after, cao) = pool(0, Source::Output)?;
        if a != ao || own.code_hash() != a.code_hash() || own.hash_type() != a.hash_type() {
            return Err(());
        }
        let owner = a.args().raw_data();
        match op {
            1 => {
                let (rest, added) = removed(&after, i)?;
                if own != a
                    || j != 0
                    || w.len() != 131
                    || rest != before
                    || ca != cao
                    || !signed(&owner[1..], &w[3..67], op, &tx)
                    || !signed(&added[72..105], &w[67..131], op, &tx)
                    || load_cell_capacity(1, Source::Input).is_ok()
                    || load_cell_capacity(1, Source::Output).is_ok()
                {
                    return Err(());
                }
            }
            2 => {
                let (b, bb, cb) = pool(1, Source::Input)?;
                let (bo, ba, cbo) = pool(1, Source::Output)?;
                let (remain_a, moved) = removed(&before, i)?;
                let (remain_b, added) = removed(&ba, j)?;
                if w.len() != 131
                    || a == b
                    || b != bo
                    || own != a && own != b
                    || a.code_hash() != b.code_hash()
                    || a.hash_type() != b.hash_type()
                    || remain_a != after
                    || remain_b != bb
                    || moved != added
                    || ca != cao
                    || cb != cbo
                    || !signed(&owner[1..], &w[3..67], op, &tx)
                    || !signed(&b.args().raw_data()[1..], &w[67..131], op, &tx)
                    || load_cell_capacity(2, Source::Input).is_ok()
                    || load_cell_capacity(2, Source::Output).is_ok()
                {
                    return Err(());
                }
            }
            3 => {
                let (rest, paid) = removed(&before, i)?;
                if own != a
                    || w.len() != 3
                    || j != 0
                    || rest != after
                    || ca.checked_sub(cao) != Some(amount(paid))
                    || load_cell_capacity(1, Source::Output).map_err(|_| ())? != amount(paid)
                    || load_cell_capacity(1, Source::Output).map_err(|_| ())?
                        < load_cell_occupied_capacity(1, Source::Output).map_err(|_| ())?
                    || load_cell_lock_hash(1, Source::Output)
                        .map_err(|_| ())?
                        .as_slice()
                        != &paid[32..64]
                    || load_cell_type(1, Source::Output).map_err(|_| ())?.is_some()
                    || !load_cell_data(1, Source::Output)
                        .map_err(|_| ())?
                        .is_empty()
                    || load_cell_capacity(1, Source::Input).is_ok()
                    || load_cell_capacity(2, Source::Output).is_ok()
                {
                    return Err(());
                }
            }
            _ => return Err(()),
        }
        Ok(())
    }
}
#[cfg(target_arch = "riscv64")]
ckb_std::entry!(entry);
#[cfg(target_arch = "riscv64")]
ckb_std::default_alloc!();
#[cfg(target_arch = "riscv64")]
fn entry() -> i8 {
    if vm::run().is_ok() { 0 } else { 1 }
}
#[cfg(not(target_arch = "riscv64"))]
fn main() {}
