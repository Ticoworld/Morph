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
    use morph_script_common::{
        FactoryRight, FactorySignatureWitness, blake2b256,
        factory_multi_asset::FactoryMultiAssetStateHeader,
    };

    const HEADER: usize = 306;
    const RIGHT: usize = 114;
    const RECORD: usize = RIGHT + 32 + 33;
    const SIG: usize = 4 + 2 * 129;
    fn quantity(r: &[u8]) -> Result<u64, ()> {
        u64::try_from(FactoryRight::parse(&r[..RIGHT]).map_err(|_| ())?.quantity()).map_err(|_| ())
    }
    fn list(d: &[u8]) -> Result<Vec<&[u8]>, ()> {
        let n = *d.first().ok_or(())? as usize;
        if n > 4 || d.len() != 1 + n * RECORD {
            return Err(());
        }
        let mut out = Vec::new();
        let mut prev: Option<&[u8]> = None;
        for r in d[1..].chunks_exact(RECORD) {
            let right = FactoryRight::parse(&r[..RIGHT]).map_err(|_| ())?;
            if right.kind() != 1
                || right.asset_present() != 0
                || right.quantity() == 0
                || right.participant() != blake2b256(&[&r[RIGHT + 32..]])
                || right.subchannel() == [0; 32]
                || r[RIGHT..RIGHT + 32] == [0; 32]
                || VerifyingKey::from_sec1_bytes(&r[RIGHT + 32..]).is_err()
                || prev.is_some_and(|p| p >= right.subchannel())
            {
                return Err(());
            }
            prev = Some(right.subchannel());
            out.push(r);
        }
        Ok(out)
    }
    fn remove(d: &[u8], i: usize) -> Result<(Vec<u8>, &[u8]), ()> {
        let rs = list(d)?;
        let selected = *rs.get(i).ok_or(())?;
        let mut out = Vec::new();
        out.push((rs.len() - 1) as u8);
        for (j, r) in rs.iter().enumerate() {
            if j != i {
                out.extend_from_slice(r);
            }
        }
        Ok((out, selected))
    }
    fn pool(
        i: usize,
        src: Source,
    ) -> Result<(ckb_std::ckb_types::packed::Script, Vec<u8>, u64), ()> {
        let l = load_cell_lock(i, src).map_err(|_| ())?;
        let d = load_cell_data(i, src).map_err(|_| ())?;
        let c = load_cell_capacity(i, src).map_err(|_| ())?;
        if l.args().raw_data().len() != 32
            || d.len() <= HEADER
            || load_cell_type(i, src).map_err(|_| ())?.is_some()
        {
            return Err(());
        }
        let h = FactoryMultiAssetStateHeader::parse(&d[..HEADER]).map_err(|_| ())?;
        if h.factory_id() != l.args().raw_data().as_ref()
            || !h.vaults_are_bound()
            || h.state_root() != blake2b256(&[b"RESEARCH_COMMITMENT_LIST_V1", &d[HEADER..]])
        {
            return Err(());
        }
        let sum = list(&d[HEADER..])?
            .iter()
            .try_fold(0u64, |v, r| v.checked_add(quantity(r)?).ok_or(()))?;
        if c.checked_sub(sum).ok_or(())? < load_cell_occupied_capacity(i, src).map_err(|_| ())? {
            return Err(());
        }
        Ok((l, d, c))
    }
    fn successor(before: &[u8], after: &[u8]) -> Result<(), ()> {
        let a = FactoryMultiAssetStateHeader::parse(&before[..HEADER]).map_err(|_| ())?;
        let b = FactoryMultiAssetStateHeader::parse(&after[..HEADER]).map_err(|_| ())?;
        if !a.same_identity(&b)
            || !a.same_custody(&b)
            || a.update_number().checked_add(1) != Some(b.update_number())
            || a.access_manifest_root() != b.access_manifest_root()
            || a.non_interference_digest() != b.non_interference_digest()
        {
            return Err(());
        }
        Ok(())
    }
    fn authorize(after: &[u8], tx: &[u8; 32], witness: &[u8]) -> Result<(), ()> {
        let h = FactoryMultiAssetStateHeader::parse(&after[..HEADER]).map_err(|_| ())?;
        let signatures = FactorySignatureWitness::parse(witness).map_err(|_| ())?;
        if signatures.count() != 2 {
            return Err(());
        }
        let scoped = blake2b256(&[b"RESEARCH_MORPH_ADAPTER_UPDATE_V1", tx]);
        h.verify_update_signatures(&scoped, &signatures)
            .map_err(|_| ())
    }
    fn beneficiary(r: &[u8], tx: &[u8; 32], sig: &[u8]) -> bool {
        let digest = blake2b256(&[b"RESEARCH_COMMITMENT_CONSENT_V1", tx]);
        match (
            VerifyingKey::from_sec1_bytes(&r[RIGHT + 32..]),
            Signature::from_slice(sig),
        ) {
            (Ok(k), Ok(s)) => k.verify_prehash(&digest, &s).is_ok(),
            _ => false,
        }
    }
    pub fn run() -> Result<(), ()> {
        let own = load_script().map_err(|_| ())?;
        let w = load_witness(0, Source::Input).map_err(|_| ())?;
        if w.len() < 3 {
            return Err(());
        }
        let (op, i, j) = (w[0], w[1] as usize, w[2] as usize);
        let tx = load_tx_hash().map_err(|_| ())?;
        let (a, old, ca) = pool(0, Source::Input)?;
        if op == 4 {
            if own != a
                || i != 0
                || j != 0
                || w.len() != 3 + SIG
                || !list(&old[HEADER..])?.is_empty()
                || load_cell_capacity(0, Source::Output).map_err(|_| ())? != ca
                || ca < load_cell_occupied_capacity(0, Source::Output).map_err(|_| ())?
                || load_cell_type(0, Source::Output).map_err(|_| ())?.is_some()
                || !load_cell_data(0, Source::Output)
                    .map_err(|_| ())?
                    .is_empty()
                || load_cell_capacity(1, Source::Input).is_ok()
                || load_cell_capacity(1, Source::Output).is_ok()
            {
                return Err(());
            }
            authorize(&old, &tx, &w[3..])?;
            return Ok(());
        }
        let (ao, new, na) = pool(0, Source::Output)?;
        if a != ao || own.code_hash() != a.code_hash() || own.hash_type() != a.hash_type() {
            return Err(());
        }
        successor(&old, &new)?;
        match op {
            1 => {
                let (rest, added) = remove(&new[HEADER..], i)?;
                if own != a
                    || j != 0
                    || w.len() != 3 + SIG + 64
                    || rest != old[HEADER..]
                    || ca != na
                    || !beneficiary(added, &tx, &w[3 + SIG..])
                    || load_cell_capacity(1, Source::Input).is_ok()
                    || load_cell_capacity(1, Source::Output).is_ok()
                {
                    return Err(());
                }
                authorize(&new, &tx, &w[3..3 + SIG])?;
            }
            2 => {
                let (b, bo, cb) = pool(1, Source::Input)?;
                let (bn, bd, nb) = pool(1, Source::Output)?;
                successor(&bo, &bd)?;
                let (ra, moved) = remove(&old[HEADER..], i)?;
                let (rb, added) = remove(&bd[HEADER..], j)?;
                if w.len() != 3 + 2 * SIG
                    || a == b
                    || b != bn
                    || own != a && own != b
                    || a.code_hash() != b.code_hash()
                    || a.hash_type() != b.hash_type()
                    || ra != new[HEADER..]
                    || rb != bo[HEADER..]
                    || moved != added
                    || ca != na
                    || cb != nb
                    || load_cell_capacity(2, Source::Input).is_ok()
                    || load_cell_capacity(2, Source::Output).is_ok()
                {
                    return Err(());
                }
                authorize(&new, &tx, &w[3..3 + SIG])?;
                authorize(&bd, &tx, &w[3 + SIG..])?;
            }
            3 => {
                let (rest, paid) = remove(&old[HEADER..], i)?;
                let qty = quantity(paid)?;
                if own != a
                    || w.len() != 3
                    || j != 0
                    || rest != new[HEADER..]
                    || ca.checked_sub(na) != Some(qty)
                    || load_cell_capacity(1, Source::Output).map_err(|_| ())? != qty
                    || qty < load_cell_occupied_capacity(1, Source::Output).map_err(|_| ())?
                    || load_cell_lock_hash(1, Source::Output)
                        .map_err(|_| ())?
                        .as_slice()
                        != &paid[RIGHT..RIGHT + 32]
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
