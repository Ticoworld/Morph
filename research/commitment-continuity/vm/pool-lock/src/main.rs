#![cfg_attr(target_arch = "riscv64", no_std)]
#![cfg_attr(target_arch = "riscv64", no_main)]

#[cfg(target_arch = "riscv64")]
mod vm {
    use ckb_std::{
        ckb_constants::Source,
        high_level::{
            load_cell_capacity, load_cell_data, load_cell_lock, load_cell_lock_hash,
            load_cell_occupied_capacity, load_cell_type, load_script, load_tx_hash, load_witness,
        },
    };
    use k256::ecdsa::{Signature, VerifyingKey, signature::hazmat::PrehashVerifier};

    const LEN: usize = 106; // presence, id, payout lock hash, amount, beneficiary key
    fn hash(op: u8, tx: &[u8; 32]) -> [u8; 32] {
        let mut h = ckb_hash::new_blake2b();
        h.update(b"MORPH_RESEARCH_POOL_V1");
        h.update(&[op]);
        h.update(tx);
        let mut out = [0; 32];
        h.finalize(&mut out);
        out
    }
    fn signed(key: &[u8], sig: &[u8], digest: &[u8; 32]) -> bool {
        match (
            VerifyingKey::from_sec1_bytes(key),
            Signature::from_slice(sig),
        ) {
            (Ok(k), Ok(s)) => k.verify_prehash(digest, &s).is_ok(),
            _ => false,
        }
    }
    fn valid(data: &[u8]) -> bool {
        if data.len() != LEN {
            return false;
        }
        if data[0] == 0 {
            return data.iter().all(|x| *x == 0);
        }
        data[0] == 1
            && data[1..33].iter().any(|x| *x != 0)
            && data[33..65].iter().any(|x| *x != 0)
            && amount(data) > 0
            && VerifyingKey::from_sec1_bytes(&data[73..106]).is_ok()
    }
    fn amount(data: &[u8]) -> u64 {
        let mut b = [0; 8];
        b.copy_from_slice(&data[65..73]);
        u64::from_le_bytes(b)
    }
    fn pool(
        i: usize,
        s: Source,
    ) -> Result<(ckb_std::ckb_types::packed::Script, alloc::vec::Vec<u8>, u64), ()> {
        let l = load_cell_lock(i, s).map_err(|_| ())?;
        let d = load_cell_data(i, s).map_err(|_| ())?;
        let c = load_cell_capacity(i, s).map_err(|_| ())?;
        if load_cell_type(i, s).map_err(|_| ())?.is_some()
            || !valid(&d)
            || l.args().raw_data().len() != 34
        {
            return Err(());
        }
        if c < load_cell_occupied_capacity(i, s).map_err(|_| ())?
            || (d[0] == 1
                && c.checked_sub(amount(&d)).ok_or(())?
                    < load_cell_occupied_capacity(i, s).map_err(|_| ())?)
        {
            return Err(());
        }
        Ok((l, d, c))
    }
    pub fn run() -> Result<(), ()> {
        let own = load_script().map_err(|_| ())?;
        let witness = load_witness(0, Source::Input).map_err(|_| ())?;
        let op = *witness.first().ok_or(())?;
        let tx = load_tx_hash().map_err(|_| ())?;
        let digest = hash(op, &tx);
        // A distinct 33-byte-args lock is the synthetic beneficiary's wallet.
        // Its payout can be spent only with the beneficiary's exact-TX signature.
        if own.args().raw_data().len() == 33 {
            if op != 4
                || witness.len() != 65
                || load_cell_lock(0, Source::Input).map_err(|_| ())? != own
                || !signed(&own.args().raw_data(), &witness[1..65], &digest)
            {
                return Err(());
            }
            return Ok(());
        }
        let (a, before, ca) = pool(0, Source::Input)?;
        let (ao, after, cao) = pool(0, Source::Output)?;
        if a != ao || own.code_hash() != a.code_hash() || own.hash_type() != a.hash_type() {
            return Err(());
        }
        let owner = a.args().raw_data();
        match op {
            1 => {
                if witness.len() != 129
                    || before[0] != 0
                    || after[0] != 1
                    || ca != cao
                    || !signed(&owner[1..], &witness[1..65], &digest)
                    || !signed(&after[73..106], &witness[65..129], &digest)
                    || load_cell_capacity(1, Source::Input).is_ok()
                    || load_cell_capacity(1, Source::Output).is_ok()
                {
                    return Err(());
                }
            }
            2 => {
                let (b, bb, cb) = pool(1, Source::Input)?;
                let (bo, ba, cbo) = pool(1, Source::Output)?;
                let bargs = b.args().raw_data();
                if witness.len() != 129
                    || a == b
                    || b != bo
                    || own != a && own != b
                    || a.code_hash() != b.code_hash()
                    || a.hash_type() != b.hash_type()
                    || before[0] != 1
                    || after[0] != 0
                    || bb[0] != 0
                    || ba != before
                    || ca != cao
                    || cb != cbo
                    || !signed(&owner[1..], &witness[1..65], &digest)
                    || !signed(&bargs[1..], &witness[65..129], &digest)
                    || load_cell_capacity(2, Source::Input).is_ok()
                    || load_cell_capacity(2, Source::Output).is_ok()
                {
                    return Err(());
                }
            }
            3 => {
                if witness.len() != 1
                    || own != a
                    || before[0] != 1
                    || after[0] != 0
                    || ca.checked_sub(cao) != Some(amount(&before))
                    || load_cell_capacity(1, Source::Output).map_err(|_| ())? != amount(&before)
                    || load_cell_capacity(1, Source::Output).map_err(|_| ())?
                        < load_cell_occupied_capacity(1, Source::Output).map_err(|_| ())?
                    || load_cell_lock_hash(1, Source::Output)
                        .map_err(|_| ())?
                        .as_slice()
                        != &before[33..65]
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
        if op != 2 && own != a {
            return Err(());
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
