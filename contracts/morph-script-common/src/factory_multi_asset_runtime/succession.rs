//! Experimental native-CKB, single-Vault, voluntary 3-to-2 succession.
use super::*;
use crate::multi_asset::{MultiAssetId, multi_asset_outpoint_set_commitment};
use crate::{FACTORY_RIGHT_LEN, FactoryRight, FactorySignatureWitness, factory_rights_sparse_root};
use ckb_std::ckb_types::packed::{Script, Transaction};

const MAGIC: &[u8; 8] = b"MRPHSU01";
const OLD_DOMAIN: &[u8] = b"CKB_MORPH_RESEARCH_SUCCESSION_RETIRE_V1";
const NEW_DOMAIN: &[u8] = b"CKB_MORPH_RESEARCH_SUCCESSION_RECOVERY_V1";
const RESERVE_FLOOR: u64 = 50_000_000_000;
const CARRIER_FLOOR: u64 = 52_900_000_000;

pub fn validate() -> Result<()> {
    let script = load_script().map_err(encoding)?;
    let args = script.args().raw_data();
    let witness = load_witness_args(0, Source::Input).map_err(encoding)?;
    if let Some(raw) = witness.output_type().to_opt().map(|data| data.raw_data())
        && raw.starts_with(MAGIC)
    {
        if witness.input_type().to_opt().is_some() {
            return bad();
        }
        return verify(&script, &raw);
    }
    match args.len() {
        FACTORY_MULTI_ASSET_TYPE_ARGS_LEN => validate_type(),
        64 => {
            let raw = reduced_release_evidence()?
                .or(materialisation_evidence()?)
                .ok_or(ScriptError::FactoryMultiAssetPartitionMismatch)?;
            validate_vault_gate(&raw, &args[..32], &args[32..])
        }
        _ => bad(),
    }
}

fn type_at(index: usize, source: Source) -> Result<Script> {
    load_cell_type(index, source)
        .map_err(encoding)?
        .ok_or(ScriptError::StateCellMissing)
}

fn same_program(left: &Script, right: &Script) -> bool {
    left.code_hash() == right.code_hash() && left.hash_type() == right.hash_type()
}

fn lock_at(index: usize, source: Source) -> Result<Script> {
    load_cell_lock(index, source).map_err(encoding)
}

fn plain_capacity(index: usize, source: Source) -> Result<u64> {
    if load_cell_type(index, source).map_err(encoding)?.is_some()
        || !load_cell_data(index, source).map_err(encoding)?.is_empty()
    {
        return bad();
    }
    occupied_capacity(index, source)
}

fn occupied_capacity(index: usize, source: Source) -> Result<u64> {
    let amount = load_cell_capacity(index, source).map_err(encoding)?;
    if amount < load_cell_occupied_capacity(index, source).map_err(encoding)? {
        return bad();
    }
    Ok(amount)
}

fn check_shape(tx: &Transaction) -> Result<()> {
    validate_transaction_bounds(tx)?;
    let raw = tx.raw();
    if raw.inputs().len() != 3
        || raw.outputs().len() != 4
        || !raw.header_deps().is_empty()
        || raw
            .inputs()
            .into_iter()
            .any(|input| u64::from(input.since()) != 0)
    {
        return bad();
    }
    Ok(())
}

fn verify(script: &Script, frame: &[u8]) -> Result<()> {
    let tx = load_transaction().map_err(encoding)?;
    check_shape(&tx)?;
    let old_type = type_at(0, Source::Input)?;
    let new_type = type_at(0, Source::Output)?;
    crate::multi_asset::require_immutable_authority_script(old_type.as_slice())?;
    if !same_program(&old_type, &new_type) || old_type == new_type {
        return bad();
    }
    let old_vault = lock_at(1, Source::Input)?;
    let new_vault = lock_at(1, Source::Output)?;
    if !same_program(&old_type, &old_vault) || !same_program(&old_type, &new_vault) {
        return bad();
    }
    let old_args = old_type.args().raw_data();
    let new_args = new_type.args().raw_data();
    let old_id = parse_factory_multi_asset_type_args(&old_args)?;
    let new_id = parse_factory_multi_asset_type_args(&new_args)?;
    let old_hash = blake2b256(&[old_type.as_slice()]);
    let new_hash = blake2b256(&[new_type.as_slice()]);
    if old_vault.args().raw_data().as_ref() != [old_id, old_hash.as_slice()].concat()
        || new_vault.args().raw_data().as_ref() != [new_id, new_hash.as_slice()].concat()
    {
        return bad();
    }
    // The Vault verifies its authenticated old Type is executing. The
    // Type owns signatures and all accounting, once per transaction.
    if *script == old_vault {
        if group_data(Source::GroupInput)?.is_none() {
            return bad();
        }
        return Ok(());
    }
    // Both groups require the same exact source and destination pairing.
    // The fresh Type delegates the full verifier to the old instance of
    // the same immutable program within this transaction.
    if *script == new_type {
        return Ok(());
    }
    if *script != old_type {
        return bad();
    }
    check_state_lock(0, Source::Input, &old_hash)?;
    check_state_lock(0, Source::Output, &new_hash)?;
    if !same_program(&lock_at(0, Source::Input)?, &lock_at(0, Source::Output)?) {
        return bad();
    }

    let prev_raw = load_cell_data(0, Source::Input).map_err(encoding)?;
    let next_raw = load_cell_data(0, Source::Output).map_err(encoding)?;
    let prev = FactoryMultiAssetStateHeader::parse(&prev_raw)?;
    let next = FactoryMultiAssetStateHeader::parse(&next_raw)?;
    let first_input = tx
        .raw()
        .inputs()
        .get(0)
        .ok_or(ScriptError::StateCellMissing)?;
    if prev.factory_id() != old_id
        || next.factory_id() != new_id
        || blake2b256(&[first_input.as_slice(), &0u64.to_le_bytes()]).as_slice() != new_id
        || !prev.is_phase_versioned()
        || prev.phase() != FACTORY_PHASE_RESOLVED
        || !prev.vaults_are_bound()
        || prev.vault_count() != 1
        || next.vault_count() != 1
        || next.is_phase_versioned()
        || next.vaults_are_bound()
        || next.update_number() != 0
        || prev.chain_id() != next.chain_id()
        || prev.challenge_policy_commitment() != next.challenge_policy_commitment()
        || prev.access_manifest_root() != next.access_manifest_root()
        || prev.non_interference_digest() != next.non_interference_digest()
    {
        return bad();
    }

    // Fixed-width frame with two canonical one-entry manifests followed
    // by three complete rights and two ordered signature sets.
    const PREFIX: usize = 12;
    const RIGHTS: usize = 3 * FACTORY_RIGHT_LEN;
    const OLD_SIGS: usize = 4 + 3 * 129;
    const NEW_SIGS: usize = 4 + 2 * 129;
    if frame.len() < PREFIX {
        return bad();
    }
    let old_len = usize::from(crate::read_u16(frame, 8));
    let new_len = usize::from(crate::read_u16(frame, 10));
    let records = PREFIX + old_len + new_len;
    let signatures = records + RIGHTS;
    if frame.len() != signatures + OLD_SIGS + NEW_SIGS {
        return bad();
    }
    let old_manifest = MultiAssetVaultManifest::parse(&frame[PREFIX..PREFIX + old_len])?;
    let new_manifest = MultiAssetVaultManifest::parse(&frame[PREFIX + old_len..records])?;
    let old_point = load_input_out_point(1, Source::Input).map_err(encoding)?;
    let old_entry = old_manifest.entry(0)?;
    let new_entry = new_manifest.entry(0)?;
    if old_manifest.count() != 1
        || new_manifest.count() != 1
        || old_entry.asset != MultiAssetId::CKB
        || new_entry.asset != MultiAssetId::CKB
        || old_entry.lock_hash != blake2b256(&[old_vault.as_slice()])
        || new_entry.lock_hash != blake2b256(&[new_vault.as_slice()])
        || old_manifest.commitment() != prev.content_root()
        || new_manifest.commitment() != next.content_root()
        || multi_asset_outpoint_set_commitment(&old_manifest.commitment(), 1, old_point.as_slice())?
            != prev.outpoint_root()
        || plain_capacity(1, Source::Input)? != old_entry.allocation.capacity()?
        || plain_capacity(1, Source::Output)? != new_entry.allocation.capacity()?
    {
        return bad();
    }

    let old_auth = FactorySignatureWitness::parse(&frame[signatures..signatures + OLD_SIGS])?;
    let new_auth = FactorySignatureWitness::parse(&frame[signatures + OLD_SIGS..])?;
    if old_auth.count() != 3
        || new_auth.count() != 2
        || old_auth.participants_commitment() != prev.participants_commitment()
        || new_auth.participants_commitment() != next.participants_commitment()
    {
        return bad();
    }
    let rights = &frame[records..signatures];
    if factory_rights_sparse_root(rights)? != prev.state_root() {
        return bad();
    }
    let mut surviving = Vec::with_capacity(2 * FACTORY_RIGHT_LEN);
    let mut departing = None;
    let mut survivor_index = 0;
    let mut retained = 0u64;
    for (index, raw) in rights.chunks_exact(FACTORY_RIGHT_LEN).enumerate() {
        let right = FactoryRight::parse(raw)?;
        if right.participant() != old_auth.participant(index)
            || right.kind() != crate::FACTORY_RIGHT_KIND_RESERVE_CLAIM
            || right.subchannel() != [0; 32]
            || right.asset_present() != 0
            || right.asset_type() != [0; 32]
        {
            return bad();
        }
        let amount = u64::try_from(right.quantity()).map_err(encoding)?;
        if survivor_index < 2
            && old_auth.participant(index) == new_auth.participant(survivor_index)
            && old_auth.pubkey(index) == new_auth.pubkey(survivor_index)
        {
            surviving.extend_from_slice(raw);
            retained = retained
                .checked_add(amount)
                .ok_or(ScriptError::MultiAssetCapacityMismatch)?;
            survivor_index += 1;
        } else if departing.replace(amount).is_some() {
            return bad();
        }
    }
    let departing = departing.ok_or(ScriptError::ParticipantCommitmentMismatch)?;
    let old_carrier = occupied_capacity(0, Source::Input)?;
    let new_carrier = occupied_capacity(0, Source::Output)?;
    let payout = plain_capacity(2, Source::Output)?;
    let reserve_refund = old_entry
        .allocation
        .reserve
        .checked_sub(new_entry.allocation.reserve)
        .ok_or(ScriptError::MultiAssetCapacityMismatch)?;
    let carrier_refund = old_carrier
        .checked_sub(new_carrier)
        .ok_or(ScriptError::MultiAssetCapacityMismatch)?;
    if survivor_index != 2
        || factory_rights_sparse_root(&surviving)? != next.state_root()
        || old_entry.allocation.business_ckb.checked_sub(departing)
            != Some(new_entry.allocation.business_ckb)
        || retained > new_entry.allocation.business_ckb
        || new_entry.allocation.reserve < RESERVE_FLOOR
        || new_carrier < CARRIER_FLOOR
        || departing
            .checked_add(reserve_refund)
            .and_then(|sum| sum.checked_add(carrier_refund))
            != Some(payout)
    {
        return bad();
    }

    let fee_input = plain_capacity(2, Source::Input)?;
    let change = plain_capacity(3, Source::Output)?;
    let fee_lock = lock_at(2, Source::Input)?;
    let payout_lock = lock_at(2, Source::Output)?;
    if fee_input <= change
        || fee_lock != lock_at(3, Source::Output)?
        || same_program(&fee_lock, &old_type)
        || same_program(&payout_lock, &old_type)
        || same_program(&fee_lock, &lock_at(0, Source::Input)?)
        || same_program(&payout_lock, &lock_at(0, Source::Input)?)
    {
        return bad();
    }

    let tx_hash = load_tx_hash().map_err(encoding)?;
    let terms = &frame[..signatures];
    verify_factory_signatures_for_digest(&blake2b256(&[OLD_DOMAIN, &tx_hash, terms]), &old_auth)?;
    verify_factory_signatures_for_digest(&blake2b256(&[NEW_DOMAIN, &tx_hash, terms]), &new_auth)
}
