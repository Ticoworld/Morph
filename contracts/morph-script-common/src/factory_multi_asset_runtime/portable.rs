//! Research-only transfer of one common-member ReserveClaim between two
//! independently funded phase-versioned Factories. Not a general obligation.
use super::*;
use crate::multi_asset::{MultiAssetId, multi_asset_outpoint_set_commitment};
use crate::{FACTORY_RIGHT_LEN, FactoryRight, FactorySignatureWitness, factory_rights_sparse_root};
use ckb_std::ckb_types::packed::Script;

const MAGIC: &[u8; 8] = b"MRPHPR01";
const SOURCE_DOMAIN: &[u8] = b"CKB_MORPH_RESEARCH_PORTABLE_SOURCE_V1";
const DEST_DOMAIN: &[u8] = b"CKB_MORPH_RESEARCH_PORTABLE_DEST_V1";
const N: usize = 3;
const SIG: usize = 4 + N * 129;
const RIGHTS: usize = N * FACTORY_RIGHT_LEN;

pub fn validate() -> Result<()> {
    let witness = load_witness_args(0, Source::Input).map_err(encoding)?;
    if let Some(raw) = witness.output_type().to_opt().map(|x| x.raw_data())
        && raw.starts_with(MAGIC)
    {
        if witness.input_type().to_opt().is_some() {
            return bad();
        }
        return verify(&raw);
    }
    super::succession::validate()
}

fn type_at(i: usize, src: Source) -> Result<Script> {
    load_cell_type(i, src)
        .map_err(encoding)?
        .ok_or(ScriptError::StateCellMissing)
}
fn lock_at(i: usize, src: Source) -> Result<Script> {
    load_cell_lock(i, src).map_err(encoding)
}
fn plain(i: usize, src: Source) -> Result<u64> {
    if load_cell_type(i, src).map_err(encoding)?.is_some()
        || !load_cell_data(i, src).map_err(encoding)?.is_empty()
    {
        return bad();
    }
    let c = load_cell_capacity(i, src).map_err(encoding)?;
    if c < load_cell_occupied_capacity(i, src).map_err(encoding)? {
        return bad();
    }
    Ok(c)
}
fn same_program(a: &Script, b: &Script) -> bool {
    a.code_hash() == b.code_hash() && a.hash_type() == b.hash_type()
}

fn verify(frame: &[u8]) -> Result<()> {
    let tx = load_transaction().map_err(encoding)?;
    validate_transaction_bounds(&tx)?;
    let raw = tx.raw();
    if raw.inputs().len() != 3
        || raw.outputs().len() != 3
        || raw.cell_deps().len() < 2
        || !raw.header_deps().is_empty()
        || raw.inputs().into_iter().any(|i| u64::from(i.since()) != 0)
        || frame.len() < 16
    {
        return bad();
    }
    let la = usize::from(crate::read_u16(frame, 8));
    let lb = usize::from(crate::read_u16(frame, 10));
    let ia = frame[12] as usize;
    let ib = frame[13] as usize;
    if frame[14..16] != [0, 0] || ia >= N || ib >= N {
        return bad();
    }
    let records = 16usize
        .checked_add(la)
        .and_then(|x| x.checked_add(lb))
        .ok_or(ScriptError::Encoding)?;
    let sigs = records
        .checked_add(2 * RIGHTS)
        .ok_or(ScriptError::Encoding)?;
    if frame.len() != sigs + 2 * SIG {
        return bad();
    }
    let manifests = [
        MultiAssetVaultManifest::parse(&frame[16..16 + la])?,
        MultiAssetVaultManifest::parse(&frame[16 + la..records])?,
    ];
    let oldrights = [
        &frame[records..records + RIGHTS],
        &frame[records + RIGHTS..sigs],
    ];
    let auth = [
        FactorySignatureWitness::parse(&frame[sigs..sigs + SIG])?,
        FactorySignatureWitness::parse(&frame[sigs + SIG..])?,
    ];
    if auth[0].count() != 3 || auth[1].count() != 3 {
        return bad();
    }
    let types = [type_at(0, Source::Input)?, type_at(1, Source::Input)?];
    let own = load_script().map_err(encoding)?;
    if types[0] == types[1]
        || !same_program(&types[0], &types[1])
        || own != types[0] && own != types[1]
    {
        return bad();
    }
    // Both distinct input Type groups execute the same immutable program.
    // The destination group delegates to the source group, which verifies
    // both complete State/Vault contexts and both signature sets below.
    if own == types[1] {
        return Ok(());
    }
    let chain_a = load_cell_data(0, Source::Input).map_err(encoding)?;
    let chain_b = load_cell_data(1, Source::Input).map_err(encoding)?;
    if FactoryMultiAssetStateHeader::parse(&chain_a)?.chain_id()
        != FactoryMultiAssetStateHeader::parse(&chain_b)?.chain_id()
    {
        return bad();
    }
    let mut new_rights = [oldrights[0].to_vec(), oldrights[1].to_vec()];
    let selected_a =
        FactoryRight::parse(&oldrights[0][ia * FACTORY_RIGHT_LEN..(ia + 1) * FACTORY_RIGHT_LEN])?;
    let selected_b =
        FactoryRight::parse(&oldrights[1][ib * FACTORY_RIGHT_LEN..(ib + 1) * FACTORY_RIGHT_LEN])?;
    if selected_a.quantity() == 0
        || selected_b.quantity() != 0
        || selected_a.participant() != selected_b.participant()
        || auth[0].pubkey(ia) != auth[1].pubkey(ib)
    {
        return bad();
    }
    let value = selected_a.quantity().to_le_bytes();
    let q = FACTORY_RIGHT_LEN - 16;
    new_rights[0][ia * FACTORY_RIGHT_LEN + q..(ia + 1) * FACTORY_RIGHT_LEN].fill(0);
    new_rights[1][ib * FACTORY_RIGHT_LEN + q..(ib + 1) * FACTORY_RIGHT_LEN].copy_from_slice(&value);
    for k in 0..2 {
        crate::multi_asset::require_immutable_authority_script(types[k].as_slice())?;
        if type_at(k, Source::Output)? != types[k] || auth[k].count() != 3 {
            return bad();
        }
        let hash = blake2b256(&[types[k].as_slice()]);
        let id = parse_factory_multi_asset_type_args(&types[k].args().raw_data())?.to_vec();
        check_state_lock(k, Source::Input, &hash)?;
        check_state_lock(k, Source::Output, &hash)?;
        if lock_at(k, Source::Input)? != lock_at(k, Source::Output)?
            || load_cell_capacity(k, Source::Input).map_err(encoding)?
                != load_cell_capacity(k, Source::Output).map_err(encoding)?
        {
            return bad();
        }
        let before = load_cell_data(k, Source::Input).map_err(encoding)?;
        let after = load_cell_data(k, Source::Output).map_err(encoding)?;
        let old = FactoryMultiAssetStateHeader::parse(&before)?;
        let next = FactoryMultiAssetStateHeader::parse(&after)?;
        if !old.is_phase_versioned()
            || !next.is_phase_versioned()
            || old.phase() != FACTORY_PHASE_RESOLVED
            || next.phase() != FACTORY_PHASE_RESOLVED
            || !old.vaults_are_bound()
            || old.factory_id() != id
            || old.vault_count() != 1
            || old.participants_commitment() != auth[k].participants_commitment()
            || before.len() != after.len()
            || before[..68] != after[..68]
            || before[108..] != after[108..]
            || old.update_number().checked_add(1) != Some(next.update_number())
            || factory_rights_sparse_root(oldrights[k])? != old.state_root()
            || factory_rights_sparse_root(&new_rights[k])? != next.state_root()
        {
            return bad();
        }
        let manifest = &manifests[k];
        let entry = manifest.entry(0)?;
        let dep = raw.cell_deps().get(k).ok_or(ScriptError::Encoding)?;
        let vault = lock_at(k, Source::CellDep)?;
        if manifest.count() != 1
            || entry.asset != MultiAssetId::CKB
            || manifest.commitment() != old.content_root()
            || dep.dep_type().as_slice() != [0]
            || !same_program(&vault, &types[k])
            || vault.args().raw_data().as_ref() != [id.as_slice(), hash.as_slice()].concat()
            || blake2b256(&[vault.as_slice()]) != entry.lock_hash
            || multi_asset_outpoint_set_commitment(
                &manifest.commitment(),
                1,
                dep.out_point().as_slice(),
            )? != old.outpoint_root()
            || plain(k, Source::CellDep)? != entry.allocation.capacity()?
        {
            return bad();
        }
        let positions = verify_vault_manifest_set(manifest, None, Source::CellDep)?;
        if positions[0] != k {
            return bad();
        }
        for i in 0..3 {
            if load_cell_lock_hash(i, Source::Input).map_err(encoding)? == entry.lock_hash {
                return bad();
            }
        }
        for snapshot in [oldrights[k], new_rights[k].as_slice()] {
            let mut total = 0u128;
            for (i, r) in snapshot.chunks_exact(FACTORY_RIGHT_LEN).enumerate() {
                let right = FactoryRight::parse(r)?;
                if right.kind() != crate::FACTORY_RIGHT_KIND_RESERVE_CLAIM
                    || right.asset_present() != 0
                    || right.subchannel() != [0; 32]
                    || right.participant() != auth[k].participant(i)
                {
                    return bad();
                }
                total = total
                    .checked_add(right.quantity())
                    .ok_or(ScriptError::MultiAssetCapacityMismatch)?;
            }
            if total > entry.allocation.business_ckb as u128 {
                return bad();
            }
        }
    }
    if plain(2, Source::Input)? <= plain(2, Source::Output)?
        || lock_at(2, Source::Input)? != lock_at(2, Source::Output)?
    {
        return bad();
    }
    for k in 0..2 {
        if same_program(&lock_at(2, Source::Input)?, &types[k])
            || lock_at(2, Source::Input)? == lock_at(k, Source::Input)?
        {
            return bad();
        }
    }
    let txhash = load_tx_hash().map_err(encoding)?;
    let terms = &frame[..sigs];
    crate::verify_factory_signatures_for_digest(
        &blake2b256(&[SOURCE_DOMAIN, &txhash, terms]),
        &auth[0],
    )?;
    crate::verify_factory_signatures_for_digest(
        &blake2b256(&[DEST_DOMAIN, &txhash, terms]),
        &auth[1],
    )
}
