//! Whole-set CKB execution for the multi-Vault Factory profile. Factory Type
//! owns authorisation; the reserve lock gates spending on that authentic Type.
use crate::factory_multi_asset::*;
use crate::multi_asset::MultiAssetVaultManifest;
use crate::multi_asset::multi_asset_outpoint_set_commitment;
use crate::multi_asset_runtime::verify_vault_manifest_set;
use crate::{FactorySignatureWitness, Result, ScriptError, blake2b256, read_u64};
use alloc::vec::Vec;
use ckb_std::ckb_constants::Source;
use ckb_std::ckb_types::packed::Script;
use ckb_std::ckb_types::prelude::*;
use ckb_std::error::SysError;
use ckb_std::high_level::{
    load_cell_capacity, load_cell_data, load_cell_lock, load_cell_lock_hash,
    load_cell_occupied_capacity, load_cell_type, load_cell_type_hash, load_input,
    load_input_out_point, load_script, load_script_hash, load_transaction, load_tx_hash,
    load_witness_args,
};
use k256::ecdsa::signature::hazmat::PrehashVerifier;
use k256::ecdsa::{Signature, VerifyingKey};
mod portable_payout;
mod succession;
pub use portable_payout::validate_portable_vault_gate;
fn bad<T>() -> Result<T> {
    Err(ScriptError::FactoryMultiAssetPartitionMismatch)
}
fn encoding<T>(_: T) -> ScriptError {
    ScriptError::Encoding
}
fn group_data(source: Source) -> Result<Option<Vec<u8>>> {
    let value = match load_cell_data(0, source) {
        Ok(data) => Some(data),
        Err(SysError::IndexOutOfBound) | Err(SysError::ItemMissing) => None,
        Err(_) => return bad(),
    };
    match load_cell_data(1, source) {
        Err(SysError::IndexOutOfBound) | Err(SysError::ItemMissing) => Ok(value),
        _ => Err(ScriptError::WrongGroupShape),
    }
}
pub fn materialisation_evidence() -> Result<Option<Vec<u8>>> {
    let witness = load_witness_args(0, Source::Input).map_err(encoding)?;
    Ok(witness
        .output_type()
        .to_opt()
        .map(|data| data.raw_data())
        .filter(|data| {
            data.starts_with(FACTORY_MATERIALISATION_MAGIC)
                || (data.starts_with(FACTORY_REDUCED_RELEASE_MAGIC)
                    && data.len() >= 12
                    && crate::read_u16(data, 10) == FactoryTransitionOperation::ReducedChild as u16)
        })
        .map(|data| data.to_vec()))
}
/// Explicit current reduced release; there is no old-frame fallback.
pub fn reduced_release_evidence() -> Result<Option<Vec<u8>>> {
    let witness = load_witness_args(0, Source::Input).map_err(encoding)?;
    Ok(witness
        .output_type()
        .to_opt()
        .map(|data| data.raw_data())
        .filter(|data| data.starts_with(FACTORY_REDUCED_RELEASE_MAGIC))
        .map(|data| data.to_vec()))
}
pub fn succession_evidence() -> Result<Option<Vec<u8>>> {
    let witness = load_witness_args(0, Source::Input).map_err(encoding)?;
    Ok(witness
        .output_type()
        .to_opt()
        .map(|data| data.raw_data())
        .filter(|data| data.starts_with(FACTORY_SUCCESSION_MAGIC))
        .map(|data| data.to_vec()))
}
pub fn claim_recovery_evidence() -> Result<Option<Vec<u8>>> {
    let witness = load_witness_args(0, Source::Input).map_err(encoding)?;
    let Some(data) = witness.input_type().to_opt() else {
        return Ok(None);
    };
    let raw = data.raw_data();
    Ok((raw.starts_with(FACTORY_CLAIM_RECOVERY_MAGIC)
        || raw.starts_with(FACTORY_OWNERSHIP_CLAIM_RECOVERY_MAGIC)
        || raw.starts_with(FACTORY_CLAIM_REGISTRY_RECOVERY_MAGIC)
        || raw.starts_with(FACTORY_ECONOMIC_DOMAIN_RECOVERY_MAGIC)
        || raw.starts_with(FACTORY_ECONOMIC_DOMAIN_TRANSFER_MAGIC))
    .then(|| raw.to_vec()))
}
pub fn claim_exchange_evidence() -> Result<Option<Vec<u8>>> {
    let witness = load_witness_args(0, Source::Input).map_err(encoding)?;
    Ok(witness
        .output_type()
        .to_opt()
        .map(|data| data.raw_data())
        .filter(|data| {
            data.starts_with(FACTORY_CLAIM_EXCHANGE_MAGIC)
                || data.starts_with(FACTORY_POLICY_CLAIM_EXCHANGE_MAGIC)
                || data.starts_with(FACTORY_POLICY_BATCH_EXCHANGE_MAGIC)
        })
        .map(|data| data.to_vec()))
}
fn state_evidence() -> Result<Vec<u8>> {
    Ok(load_witness_args(0, Source::Input)
        .map_err(encoding)?
        .input_type()
        .to_opt()
        .ok_or(ScriptError::ParticipantWitnessMissing)?
        .raw_data()
        .to_vec())
}
fn check_state_lock(index: usize, source: Source, type_hash: &[u8]) -> Result<()> {
    let lock = load_cell_lock(index, source).map_err(encoding)?;
    if lock.args().raw_data().as_ref() != type_hash
        || load_cell_capacity(index, source).map_err(encoding)?
            < load_cell_occupied_capacity(index, source).map_err(encoding)?
    {
        return bad();
    }
    Ok(())
}
fn actual_state_index(source: Source, type_hash: &[u8]) -> Result<usize> {
    let mut result = None;
    for index in 0..=64 {
        match load_cell_type_hash(index, source) {
            Ok(hash) => {
                if index == 64 {
                    return bad();
                }
                if hash.as_ref().map(|hash| hash.as_slice()) == Some(type_hash)
                    && result.replace(index).is_some()
                {
                    return bad();
                }
            }
            Err(SysError::IndexOutOfBound) | Err(SysError::ItemMissing) => {
                return result.ok_or(ScriptError::StateCellMissing);
            }
            Err(_) => return bad(),
        }
    }
    bad()
}
fn check_vault_args(
    manifest: &MultiAssetVaultManifest,
    positions: &[usize; 8],
    source: Source,
    factory: &[u8],
    type_hash: &[u8],
) -> Result<()> {
    for position in positions.iter().take(manifest.count()) {
        let lock = load_cell_lock(*position, source).map_err(encoding)?;
        let args = lock.args().raw_data();
        if (args.len() != 64 && args.len() != 96)
            || &args[..32] != factory
            || &args[32..64] != type_hash
        {
            return bad();
        }
    }
    Ok(())
}
fn no_vault_inputs(manifest: &MultiAssetVaultManifest) -> Result<()> {
    let tx = load_transaction().map_err(encoding)?;
    let lock = manifest.entry(0)?.lock_hash;
    for i in 0..tx.raw().inputs().len() {
        if load_cell_lock_hash(i, Source::Input).map_err(encoding)? == lock {
            return bad();
        }
    }
    Ok(())
}
fn verify_vault_deps(
    proof: &FactoryMultiAssetStateWitness,
    factory: &[u8],
    type_hash: &[u8],
    tx: &ckb_std::ckb_types::packed::Transaction,
    origin: Option<&[u8]>,
    portable_header: Option<&FactoryMultiAssetStateHeader>,
) -> Result<()> {
    let count = proof.manifest().count();
    let deps = tx.raw().cell_deps();
    for (i, point) in proof.points().chunks_exact(36).enumerate() {
        let dep = deps.get(i).ok_or(ScriptError::VaultOutPointMismatch)?;
        if dep.dep_type().as_slice() != [0]
            || dep.out_point().as_slice() != point
            || origin.is_some_and(|hash| &point[..32] != hash)
        {
            return Err(ScriptError::VaultOutPointMismatch);
        }
    }
    for dep in deps.into_iter().skip(count) {
        for point in proof.points().chunks_exact(36) {
            if dep.out_point().as_slice() == point {
                return Err(ScriptError::VaultOutPointMismatch);
            }
        }
    }
    let positions = verify_vault_manifest_set(proof.manifest(), None, Source::CellDep)?;
    for (i, position) in positions.iter().enumerate().take(count) {
        if *position != i {
            return bad();
        }
    }
    if let Some(header) = portable_header {
        return portable_payout::check_vault(positions[0], Source::CellDep, header, type_hash, proof.manifest());
    }
    check_vault_args(
        proof.manifest(),
        &positions,
        Source::CellDep,
        factory,
        type_hash,
    )
}


fn verify_dispute_fees(
    proof: &FactoryMultiAssetStateWitness,
    tx: &ckb_std::ckb_types::packed::Transaction,
) -> Result<()> {
    let reserve = proof.manifest().entry(0)?.lock_hash;
    let state_lock = load_cell_lock_hash(0, Source::Input).map_err(encoding)?;
    for (source, count) in [
        (Source::Input, tx.raw().inputs().len()),
        (Source::Output, tx.raw().outputs().len()),
    ] {
        for i in 1..count {
            let lock = load_cell_lock_hash(i, source).map_err(encoding)?;
            if lock == reserve
                || lock == state_lock
                || load_cell_type_hash(i, source).map_err(encoding)?.is_some()
                || !load_cell_data(i, source).map_err(encoding)?.is_empty()
            {
                return bad();
            }
        }
    }
    Ok(())
}
fn validate_transaction_bounds(
    transaction: &ckb_std::ckb_types::packed::Transaction,
) -> Result<()> {
    if u32::from(transaction.raw().version()) != 0
        || transaction.raw().inputs().is_empty()
        || transaction.raw().inputs().len() > 64
        || transaction.raw().outputs().len() > 64
        || transaction.raw().cell_deps().len() > 64
        || transaction.raw().header_deps().len() > 64
        || transaction.witnesses().len() > transaction.raw().inputs().len()
    {
        return bad();
    }
    Ok(())
}
pub fn validate_type() -> Result<()> {
    let transaction = load_transaction().map_err(encoding)?;
    validate_transaction_bounds(&transaction)?;
    let script = load_script().map_err(encoding)?;
    crate::multi_asset::require_immutable_authority_script(script.as_slice())?;
    let args = script.args().raw_data();
    let profile = FactoryTypeProfile::parse(&args)?;
    let factory = profile.factory_id;
    let type_hash = load_script_hash().map_err(encoding)?;
    let old = group_data(Source::GroupInput)?;
    let new = group_data(Source::GroupOutput)?;
    let witness = load_witness_args(0, Source::Input).map_err(encoding)?;
    let input_type = witness.input_type().to_opt().map(|frame| frame.raw_data());
    if profile.portable_payout {
        if let Some(frame) = witness.output_type().to_opt() {
            let raw = frame.raw_data();
            let exit = raw.starts_with(PORTABLE_RESERVE_EXIT_MAGIC);
            if input_type.is_some() || old.is_none() || new.is_some() == exit {
                return bad();
            }
            return portable_payout::verify_operation(&raw, &script, &transaction);
        }
        if let Some(raw) = input_type.as_deref()
            && raw.starts_with(FACTORY_CLAIM_REGISTRY_RECOVERY_MAGIC)
        {
            if old.is_none() || new.is_none() {
                return bad();
            }
            portable_payout::verify_recovery(raw, &type_hash)?;
            return verify_claim_registry_recovery(raw, &type_hash);
        }
        // Share the core State path only for funding, binding and a
        // claim-preserving roster update.
        let proof = FactoryMultiAssetStateWitness::parse(input_type.as_deref().ok_or(ScriptError::WrongGroupShape)?)?;
        if !matches!(proof.kind(), FACTORY_STATE_WITNESS_ROOT | FACTORY_STATE_WITNESS_ACTIVATE | FACTORY_STATE_WITNESS_UPDATE) {
            return bad();
        }
    }
    let cooperative = input_type
        .as_deref()
        .filter(|raw| !raw.starts_with(FACTORY_RETIREMENT_MAGIC));
    if let Some(raw) = succession_evidence()? {
        if old.is_some() == new.is_some() || witness.input_type().to_opt().is_some() {
            return bad();
        }
        return succession::verify_type(&raw, &script, &transaction);
    }
    if let Some(raw) = claim_exchange_evidence()? {
        if raw.starts_with(FACTORY_POLICY_CLAIM_EXCHANGE_MAGIC) {
            return verify_policy_claim_exchange(&raw, &transaction);
        }
        if raw.starts_with(FACTORY_POLICY_BATCH_EXCHANGE_MAGIC) {
            return verify_policy_batch_exchange(&raw, &transaction);
        }
        return verify_claim_exchange(&raw, &transaction, &script);
    }
    if let Some(raw) = reduced_release_evidence()? {
        if old.is_none() || new.is_none() {
            return bad();
        }
        return verify_reduced_release(&raw, &type_hash, &transaction, cooperative);
    }
    if let Some(raw) = materialisation_evidence()? {
        if old.is_none() {
            return bad();
        }
        return verify_materialisation(&raw, &type_hash, &transaction, cooperative);
    }
    if let Some(raw) = claim_recovery_evidence()? {
        if old.is_none() || new.is_none() || witness.output_type().to_opt().is_some() {
            return bad();
        }
        if raw.starts_with(FACTORY_OWNERSHIP_CLAIM_RECOVERY_MAGIC) {
            return verify_ownership_claim_recovery(&raw, &type_hash);
        }
        if raw.starts_with(FACTORY_ECONOMIC_DOMAIN_RECOVERY_MAGIC) {
            return verify_economic_domain_recovery(&raw, &type_hash);
        }
        if raw.starts_with(FACTORY_ECONOMIC_DOMAIN_TRANSFER_MAGIC) {
            return verify_economic_domain_transfer(&raw, &type_hash);
        }
        if raw.starts_with(FACTORY_CLAIM_REGISTRY_RECOVERY_MAGIC) {
            return verify_claim_registry_recovery(&raw, &type_hash);
        }
        return verify_claim_recovery(&raw, &type_hash);
    }
    if witness.output_type().to_opt().is_some() {
        return bad();
    }
    let raw = state_evidence()?;
    let proof = FactoryMultiAssetStateWitness::parse(&raw)?;
    match (old.as_deref(), new.as_deref()) {
        (None, Some(data)) => {
            let header = FactoryMultiAssetStateHeader::parse(data)?;
            profile.validate_header(&header)?;
            proof.validate_header(&header)?;
            if header.factory_id() != factory
                || header.update_number() != 0
                || header.vaults_are_bound()
                || proof.kind() != FACTORY_STATE_WITNESS_ROOT
            {
                return bad();
            }
            let index = actual_state_index(Source::Output, &type_hash)?;
            check_state_lock(index, Source::Output, &type_hash)?;
            let input = load_input(0, Source::Input).map_err(encoding)?;
            let index = (index as u64).to_le_bytes();
            if blake2b256(&[input.as_slice(), &index]).as_slice() != factory {
                return Err(ScriptError::FactoryIdMismatch);
            }
            header
                .verify_root_signatures(&load_tx_hash().map_err(encoding)?, proof.signatures()?)?;
            let found = verify_vault_manifest_set(proof.manifest(), None, Source::Output)?;
            if profile.portable_payout {
                return portable_payout::check_vault(found[0], Source::Output, &header, &type_hash, proof.manifest());
            }
            check_vault_args(
                proof.manifest(),
                &found,
                Source::Output,
                factory,
                &type_hash,
            )?;
        }
        (Some(before), Some(after)) => {
            let old = FactoryMultiAssetStateHeader::parse(before)?;
            let new = FactoryMultiAssetStateHeader::parse(after)?;
            profile.validate_header(&old)?;
            profile.validate_header(&new)?;
            let economic_vote = proof.kind() == FACTORY_STATE_WITNESS_PUBLISH_VOTE
                && old.claim_registry_root().is_some()
                && old.non_interference_digest() != [11; 32]
                && new.claim_registry_root().is_some();
            if !old.same_identity(&new) && !economic_vote {
                return bad();
            }
            proof.validate_header(&new)?;
            let input_index = actual_state_index(Source::Input, &type_hash)?;
            let output_index = actual_state_index(Source::Output, &type_hash)?;
            let since: u64 = load_input(0, Source::Input)
                .map_err(encoding)?
                .since()
                .unpack();
            if input_index != 0
                || load_cell_capacity(input_index, Source::Input).map_err(encoding)?
                    != load_cell_capacity(output_index, Source::Output).map_err(encoding)?
                || load_cell_lock_hash(input_index, Source::Input).map_err(encoding)?
                    != load_cell_lock_hash(output_index, Source::Output).map_err(encoding)?
            {
                return bad();
            }
            check_state_lock(output_index, Source::Output, &type_hash)?;
            no_vault_inputs(proof.manifest())?;
            if !old.vaults_are_bound() {
                if since != 0
                    || !old.is_activation_to(&new)
                    || proof.kind() != FACTORY_STATE_WITNESS_ACTIVATE
                {
                    return bad();
                }
                let state = load_input_out_point(input_index, Source::Input).map_err(encoding)?;
                verify_vault_deps(
                    &proof,
                    factory,
                    &type_hash,
                    &transaction,
                    Some(state.tx_hash().as_slice()),
                    profile.portable_payout.then_some(&new),
                )?;
            } else if let Some(required_since) = profile.challenge_since {
                if output_index != 0 || !old.same_custody(&new) {
                    return bad();
                }
                match proof.kind() {
                    FACTORY_STATE_WITNESS_BEGIN_DISPUTE
                        if since == 0
                            && old.phase() == FactoryPhase::Open
                            && new.phase() == FactoryPhase::Challenging
                            && old.same_allocation(&new) => {}
                    FACTORY_STATE_WITNESS_PUBLISH_VOTE
                        if since == 0
                            && old.phase() != FactoryPhase::Selected
                            && new.phase() == FactoryPhase::Challenging
                            && old.access_manifest_root() == new.access_manifest_root()
                            && old.non_interference_digest() == new.non_interference_digest()
                            && new.update_number() > old.update_number() =>
                    {
                        if old.claim_registry_root().is_some()
                            && old.non_interference_digest() != [11; 32]
                        {
                            if old.same_custody(&new)
                                && old.same_identity_without_ownership_root(&new)
                                && proof.signatures()?.participants_commitment().as_slice()
                                    == old.non_interference_digest()
                            {
                                crate::verify_factory_signatures_for_digest(
                                    &new.dispute_vote_digest(&type_hash)?,
                                    proof.signatures()?,
                                )?;
                            } else {
                                return bad();
                            }
                        } else {
                            new.verify_dispute_vote(&type_hash, proof.signatures()?)?;
                        }
                    }
                    FACTORY_STATE_WITNESS_SELECT
                        if old.phase() == FactoryPhase::Challenging
                            && new.phase() == FactoryPhase::Selected
                            && old.same_allocation(&new) =>
                    {
                        crate::validate_relative_block_since(since, required_since)?;
                    }
                    _ => return bad(),
                }
                verify_dispute_fees(&proof, &transaction)?;
                verify_vault_deps(&proof, factory, &type_hash, &transaction, None, None)?;
            } else {
                if since != 0
                    || proof.kind() != FACTORY_STATE_WITNESS_UPDATE
                    || !old.same_custody(&new)
                    || new.update_number() <= old.update_number()
                {
                    return bad();
                }
                if profile.portable_payout {
                    // The ordinary signed update may move the governance
                    // state root and sequence only. All economic context and
                    // custody must survive exactly.
                    let mut expected = before.to_vec();
                    expected[68..108].copy_from_slice(&after[68..108]);
                    if output_index != 0 || expected != after {
                        return bad();
                    }
                    verify_dispute_fees(&proof, &transaction)?;
                    verify_vault_deps(&proof, factory, &type_hash, &transaction, None, Some(&new))?;
                }
                new.verify_update_signatures(
                    &load_tx_hash().map_err(encoding)?,
                    proof.signatures()?,
                )?;
            }
        }
        _ => return Err(ScriptError::WrongGroupShape),
    }
    Ok(())
}

fn verify_claim_recovery(raw: &[u8], type_hash: &[u8]) -> Result<()> {
    let claim = FactoryClaimRecoveryWitness::parse(raw)?;
    let transaction = load_transaction().map_err(encoding)?;
    if transaction.raw().inputs().len() != 2 || transaction.raw().outputs().len() != 3 {
        return bad();
    }
    let old_data = load_cell_data(0, Source::Input).map_err(encoding)?;
    let new_data = load_cell_data(0, Source::Output).map_err(encoding)?;
    let old = FactoryMultiAssetStateHeader::parse(&old_data)?;
    let new = FactoryMultiAssetStateHeader::parse(&new_data)?;
    if old.economic_root() != Some(claim.economic_root())
        || new.economic_root() != Some(claim.economic_root())
        || !old.same_identity(&new)
        || old.state_root() != new.state_root()
        || old.access_manifest_root() != new.access_manifest_root()
        || old.non_interference_digest() != new.non_interference_digest()
        || new.update_number()
            != old
                .update_number()
                .checked_add(1)
                .ok_or(ScriptError::NonMonotonicStateNumber)?
        || new.vaults_are_bound()
        || new.phase() != old.phase()
        || load_cell_capacity(0, Source::Input).map_err(encoding)?
            != load_cell_capacity(0, Source::Output).map_err(encoding)?
        || load_cell_type_hash(0, Source::Input)
            .map_err(encoding)?
            .as_ref()
            .map(|v| v.as_slice())
            != Some(type_hash)
        || load_cell_type_hash(0, Source::Output)
            .map_err(encoding)?
            .as_ref()
            .map(|v| v.as_slice())
            != Some(type_hash)
    {
        return bad();
    }
    check_state_lock(0, Source::Input, type_hash)?;
    check_state_lock(0, Source::Output, type_hash)?;
    let old_manifest = claim.old_manifest();
    let new_manifest = claim.new_manifest();
    if old_manifest.count() != 1 || new_manifest.count() != 1 {
        return Err(ScriptError::WrongArgsLength);
    }
    if old_manifest.entry(0)?.asset.kind != 0 || new_manifest.entry(0)?.asset.kind != 0 {
        return Err(ScriptError::MultiAssetEncoding);
    }
    if old_manifest.entry(0)?.lock_hash != new_manifest.entry(0)?.lock_hash {
        return Err(ScriptError::HeaderContextChanged);
    }
    if old_manifest.commitment() != hash32(old.content_root())
        || new_manifest.commitment() != hash32(new.content_root())
    {
        return Err(ScriptError::MultiAssetCommitmentMismatch);
    }
    let old_value = old_manifest.entry(0)?.allocation;
    let new_value = new_manifest.entry(0)?.allocation;
    if new_value.reserve != old_value.reserve
        || new_value.business_ckb
            != old_value
                .business_ckb
                .checked_sub(claim.amount())
                .ok_or(ScriptError::MultiAssetCapacityMismatch)?
        || new_value.amount != 0
        || load_cell_lock_hash(1, Source::Input).map_err(encoding)?
            != old_manifest.entry(0)?.lock_hash
        || load_cell_lock_hash(1, Source::Output).map_err(encoding)?
            != new_manifest.entry(0)?.lock_hash
        || load_cell_capacity(1, Source::Input).map_err(encoding)? != old_value.capacity()?
        || load_cell_capacity(1, Source::Output).map_err(encoding)? != new_value.capacity()?
        || load_cell_occupied_capacity(1, Source::Output).map_err(encoding)?
            > load_cell_capacity(1, Source::Output).map_err(encoding)?
        || load_cell_lock_hash(2, Source::Output).map_err(encoding)?
            != claim.beneficiary_lock_hash()
        || load_cell_capacity(2, Source::Output).map_err(encoding)? != claim.amount()
        || !load_cell_data(2, Source::Output)
            .map_err(encoding)?
            .is_empty()
    {
        return bad();
    }
    if load_cell_occupied_capacity(2, Source::Output).map_err(encoding)? > claim.amount() {
        return bad();
    }
    let key = VerifyingKey::from_sec1_bytes(claim.beneficiary_pubkey())
        .map_err(|_| ScriptError::ParticipantWitnessEncoding)?;
    let signature = Signature::from_slice(claim.signature())
        .map_err(|_| ScriptError::ParticipantWitnessEncoding)?;
    key.verify_prehash(&load_tx_hash().map_err(encoding)?, &signature)
        .map_err(|_| ScriptError::ParticipantWitnessEncoding)
}

fn verify_ownership_claim_recovery(raw: &[u8], type_hash: &[u8]) -> Result<()> {
    let claim = FactoryOwnershipClaimRecoveryWitness::parse(raw)?;
    let transaction = load_transaction().map_err(encoding)?;
    if transaction.raw().inputs().len() != 2 || transaction.raw().outputs().len() != 3 {
        return bad();
    }
    let old_data = load_cell_data(0, Source::Input).map_err(encoding)?;
    let new_data = load_cell_data(0, Source::Output).map_err(encoding)?;
    let old = FactoryMultiAssetStateHeader::parse(&old_data)?;
    let new = FactoryMultiAssetStateHeader::parse(&new_data)?;
    if old.economic_root() != Some(claim.economic_root())
        || new.economic_root() != Some(claim.economic_root())
        || !old.same_identity_without_ownership_root(&new)
        || old.ownership_root() != Some(claim.old_ownership_root())
        || new.ownership_root() != Some(claim.new_ownership_root())
        || claim.old_ownership_root().iter().all(|byte| *byte == 0)
        || claim.new_ownership_root().iter().any(|byte| *byte != 0)
        || old.state_root() != new.state_root()
        || old.access_manifest_root() != new.access_manifest_root()
        || old.non_interference_digest() != new.non_interference_digest()
        || new.update_number()
            != old
                .update_number()
                .checked_add(1)
                .ok_or(ScriptError::NonMonotonicStateNumber)?
        || new.vaults_are_bound()
        || new.phase() != old.phase()
        || load_cell_capacity(0, Source::Input).map_err(encoding)?
            != load_cell_capacity(0, Source::Output).map_err(encoding)?
        || load_cell_type_hash(0, Source::Input)
            .map_err(encoding)?
            .as_ref()
            .map(|v| v.as_slice())
            != Some(type_hash)
        || load_cell_type_hash(0, Source::Output)
            .map_err(encoding)?
            .as_ref()
            .map(|v| v.as_slice())
            != Some(type_hash)
    {
        return bad();
    }
    check_state_lock(0, Source::Input, type_hash)?;
    check_state_lock(0, Source::Output, type_hash)?;
    let old_manifest = claim.old_manifest();
    let new_manifest = claim.new_manifest();
    if old_manifest.count() != 1
        || new_manifest.count() != 1
        || old_manifest.entry(0)?.asset.kind != 0
        || new_manifest.entry(0)?.asset.kind != 0
        || old_manifest.entry(0)?.lock_hash != new_manifest.entry(0)?.lock_hash
        || old_manifest.commitment() != hash32(old.content_root())
        || new_manifest.commitment() != hash32(new.content_root())
    {
        return bad();
    }
    let old_value = old_manifest.entry(0)?.allocation;
    let new_value = new_manifest.entry(0)?.allocation;
    if new_value.reserve != old_value.reserve
        || new_value.business_ckb
            != old_value
                .business_ckb
                .checked_sub(claim.amount())
                .ok_or(ScriptError::MultiAssetCapacityMismatch)?
        || new_value.amount != 0
        || load_cell_lock_hash(1, Source::Input).map_err(encoding)?
            != old_manifest.entry(0)?.lock_hash
        || load_cell_lock_hash(1, Source::Output).map_err(encoding)?
            != new_manifest.entry(0)?.lock_hash
        || load_cell_capacity(1, Source::Input).map_err(encoding)? != old_value.capacity()?
        || load_cell_capacity(1, Source::Output).map_err(encoding)? != new_value.capacity()?
        || load_cell_occupied_capacity(1, Source::Output).map_err(encoding)?
            > load_cell_capacity(1, Source::Output).map_err(encoding)?
        || load_cell_lock_hash(2, Source::Output).map_err(encoding)?
            != claim.beneficiary_lock_hash()
        || load_cell_capacity(2, Source::Output).map_err(encoding)? != claim.amount()
        || !load_cell_data(2, Source::Output)
            .map_err(encoding)?
            .is_empty()
    {
        return bad();
    }
    if load_cell_occupied_capacity(2, Source::Output).map_err(encoding)? > claim.amount() {
        return bad();
    }
    let key = VerifyingKey::from_sec1_bytes(claim.beneficiary_pubkey())
        .map_err(|_| ScriptError::ParticipantWitnessEncoding)?;
    let signature = Signature::from_slice(claim.signature())
        .map_err(|_| ScriptError::ParticipantWitnessEncoding)?;
    key.verify_prehash(&load_tx_hash().map_err(encoding)?, &signature)
        .map_err(|_| ScriptError::ParticipantWitnessEncoding)
}

fn verify_claim_registry_recovery(raw: &[u8], type_hash: &[u8]) -> Result<()> {
    let claim = FactoryClaimRegistryRecoveryWitness::parse(raw)?;
    let transaction = load_transaction().map_err(encoding)?;
    if transaction.raw().inputs().len() != 2 || transaction.raw().outputs().len() != 3 {
        return bad();
    }
    let old_data = load_cell_data(0, Source::Input).map_err(encoding)?;
    let new_data = load_cell_data(0, Source::Output).map_err(encoding)?;
    let old = FactoryMultiAssetStateHeader::parse(&old_data)?;
    let new = FactoryMultiAssetStateHeader::parse(&new_data)?;
    let old_registry = claim.old_registry();
    let new_registry = claim.new_registry();
    if old.economic_root() != Some(claim.economic_root())
        || new.economic_root() != Some(claim.economic_root())
    {
        return Err(ScriptError::FactoryIdMismatch);
    }
    if !old.same_identity_without_ownership_root(&new) {
        return Err(ScriptError::HeaderContextChanged);
    }
    if old.claim_registry_root() != Some(old_registry.commitment().as_slice())
        || new.claim_registry_root() != Some(new_registry.commitment().as_slice())
    {
        return Err(ScriptError::MultiAssetCommitmentMismatch);
    }
    if old.claim_registry_outstanding() != Some(old_registry.aggregate()?)
        || new.claim_registry_outstanding() != Some(new_registry.aggregate()?)
        || old.claim_registry_count() != Some(old_registry.count())
        || new.claim_registry_count() != Some(new_registry.count())
    {
        return Err(ScriptError::MultiAssetEncoding);
    }
    if old.claim_registry_outstanding()
        != Some(
            new.claim_registry_outstanding()
                .ok_or(ScriptError::FactoryMultiAssetPartitionMismatch)?
                .checked_add(claim.amount())
                .ok_or(ScriptError::MultiAssetEncoding)?,
        )
    {
        return Err(ScriptError::MultiAssetCapacityMismatch);
    }
    if old.state_root() != new.state_root()
        || old.access_manifest_root() != new.access_manifest_root()
        || old.non_interference_digest() != new.non_interference_digest()
    {
        return Err(ScriptError::HeaderContextChanged);
    }
    if new.update_number()
        != old
            .update_number()
            .checked_add(1)
            .ok_or(ScriptError::NonMonotonicStateNumber)?
        || new.vaults_are_bound()
        || new.phase() != old.phase()
    {
        return Err(ScriptError::NonMonotonicStateNumber);
    }
    if old.economic_root() != Some(claim.economic_root())
        || new.economic_root() != Some(claim.economic_root())
        || !old.same_identity_without_ownership_root(&new)
        || old.claim_registry_root() != Some(old_registry.commitment().as_slice())
        || new.claim_registry_root() != Some(new_registry.commitment().as_slice())
        || old.claim_registry_outstanding() != Some(old_registry.aggregate()?)
        || new.claim_registry_outstanding() != Some(new_registry.aggregate()?)
        || old.claim_registry_count() != Some(old_registry.count())
        || new.claim_registry_count() != Some(new_registry.count())
        || old.claim_registry_outstanding()
            != Some(
                new.claim_registry_outstanding()
                    .ok_or(ScriptError::FactoryMultiAssetPartitionMismatch)?
                    .checked_add(claim.amount())
                    .ok_or(ScriptError::MultiAssetEncoding)?,
            )
        || old.state_root() != new.state_root()
        || old.access_manifest_root() != new.access_manifest_root()
        || old.non_interference_digest() != new.non_interference_digest()
        || new.update_number()
            != old
                .update_number()
                .checked_add(1)
                .ok_or(ScriptError::NonMonotonicStateNumber)?
        || new.vaults_are_bound()
        || new.phase() != old.phase()
        || load_cell_capacity(0, Source::Input).map_err(encoding)?
            != load_cell_capacity(0, Source::Output).map_err(encoding)?
        || load_cell_type_hash(0, Source::Input)
            .map_err(encoding)?
            .as_ref()
            .map(|v| v.as_slice())
            != Some(type_hash)
        || load_cell_type_hash(0, Source::Output)
            .map_err(encoding)?
            .as_ref()
            .map(|v| v.as_slice())
            != Some(type_hash)
    {
        return bad();
    }
    let index = claim.beneficiary_index();
    let old_record = old_registry.record(index)?;
    let new_record = new_registry.record(index)?;
    for position in 0..old_registry.count() {
        if position != index && old_registry.record(position)? != new_registry.record(position)? {
            return bad();
        }
    }
    if old_record[..97] != new_record[..97]
        || read_u64(new_record, 105)
            != read_u64(old_record, 105)
                .checked_add(claim.amount())
                .ok_or(ScriptError::MultiAssetEncoding)?
        || read_u64(new_record, 105) > read_u64(new_record, 97)
        || &old_record[32..64] != claim.beneficiary_lock_hash()
        || &old_record[64..97] != claim.beneficiary_pubkey()
    {
        return bad();
    }
    check_state_lock(0, Source::Input, type_hash)?;
    check_state_lock(0, Source::Output, type_hash)?;
    let old_manifest = claim.old_manifest();
    let new_manifest = claim.new_manifest();
    if old_manifest.count() != 1
        || new_manifest.count() != 1
        || old_manifest.entry(0)?.asset.kind != 0
        || new_manifest.entry(0)?.asset.kind != 0
        || old_manifest.entry(0)?.lock_hash != new_manifest.entry(0)?.lock_hash
        || old_manifest.commitment() != hash32(old.content_root())
        || new_manifest.commitment() != hash32(new.content_root())
    {
        return bad();
    }
    let old_value = old_manifest.entry(0)?.allocation;
    let new_value = new_manifest.entry(0)?.allocation;
    if new_value.reserve != old_value.reserve
        || new_value.business_ckb
            != old_value
                .business_ckb
                .checked_sub(claim.amount())
                .ok_or(ScriptError::MultiAssetCapacityMismatch)?
        || new_value.amount != 0
    {
        return Err(ScriptError::MultiAssetCapacityMismatch);
    }
    if load_cell_lock_hash(1, Source::Input).map_err(encoding)? != old_manifest.entry(0)?.lock_hash
        || load_cell_lock_hash(1, Source::Output).map_err(encoding)?
            != new_manifest.entry(0)?.lock_hash
    {
        return Err(ScriptError::VaultOutPointMismatch);
    }
    if load_cell_capacity(1, Source::Input).map_err(encoding)? != old_value.capacity()?
        || load_cell_capacity(1, Source::Output).map_err(encoding)? != new_value.capacity()?
        || load_cell_occupied_capacity(1, Source::Output).map_err(encoding)?
            > load_cell_capacity(1, Source::Output).map_err(encoding)?
    {
        return Err(ScriptError::MultiAssetCapacityMismatch);
    }
    if load_cell_lock_hash(2, Source::Output).map_err(encoding)? != claim.beneficiary_lock_hash()
        || load_cell_capacity(2, Source::Output).map_err(encoding)? != claim.amount()
        || !load_cell_data(2, Source::Output)
            .map_err(encoding)?
            .is_empty()
        || load_cell_occupied_capacity(2, Source::Output).map_err(encoding)? > claim.amount()
    {
        return Err(ScriptError::ParticipantCommitmentMismatch);
    }
    let key = VerifyingKey::from_sec1_bytes(claim.beneficiary_pubkey())
        .map_err(|_| ScriptError::ParticipantWitnessEncoding)?;
    let signature = Signature::from_slice(claim.signature())
        .map_err(|_| ScriptError::ParticipantWitnessEncoding)?;
    key.verify_prehash(&load_tx_hash().map_err(encoding)?, &signature)
        .map_err(|_| ScriptError::ParticipantWitnessEncoding)
}

fn find_economic_domain_cell(source: Source) -> Result<(usize, Vec<u8>)> {
    let mut found = None;
    for index in 0..64 {
        let data = match load_cell_data(index, source) {
            Ok(data) => data,
            Err(SysError::IndexOutOfBound) | Err(SysError::ItemMissing) => break,
            Err(_) => return Err(ScriptError::Encoding),
        };
        if !data.starts_with(FACTORY_ECONOMIC_DOMAIN_CELL_MAGIC) {
            continue;
        }
        if found.is_some() {
            return bad();
        }
        found = Some((index, data.to_vec()));
    }
    found.ok_or(ScriptError::StateCellMissing)
}

fn verify_economic_domain_recovery(raw: &[u8], type_hash: &[u8]) -> Result<()> {
    let claim = FactoryClaimRegistryRecoveryWitness::parse(raw)?;
    let tx = load_transaction().map_err(encoding)?;
    if tx.raw().inputs().len() != 4 || tx.raw().outputs().len() != 5 {
        return bad();
    }
    let state_input = actual_state_index(Source::Input, type_hash)?;
    let state_output = actual_state_index(Source::Output, type_hash)?;
    let old_state_raw = load_cell_data(state_input, Source::Input).map_err(encoding)?;
    let new_state_raw = load_cell_data(state_output, Source::Output).map_err(encoding)?;
    let old_state = FactoryMultiAssetStateHeader::parse(&old_state_raw)?;
    let new_state = FactoryMultiAssetStateHeader::parse(&new_state_raw)?;
    if old_state.phase() != FactoryPhase::Open
        || new_state.phase() != FactoryPhase::Open
        || !old_state.same_identity_without_ownership_root(&new_state)
        || new_state.update_number() != old_state.update_number().checked_add(1).ok_or(ScriptError::FactoryMultiAssetPartitionMismatch)?
        || new_state.outpoint_root() != [0; 32]
        || old_state.economic_root() != Some(claim.economic_root())
        || old_state.content_root() != claim.old_manifest().commitment().as_slice()
        || new_state.content_root() != claim.new_manifest().commitment().as_slice()
        || old_state.claim_registry_root() != Some(claim.old_registry().commitment().as_slice())
        || new_state.claim_registry_root() != Some(claim.new_registry().commitment().as_slice())
        || old_state.claim_registry_outstanding() != Some(claim.old_registry().aggregate()?)
        || new_state.claim_registry_outstanding() != Some(claim.new_registry().aggregate()?)
        || old_state.claim_registry_count() != Some(claim.old_registry().count())
        || new_state.claim_registry_count() != Some(claim.new_registry().count())
    {
        return bad();
    }
    let (domain_input, old_domain) = find_economic_domain_cell(Source::Input)?;
    let (domain_output, new_domain) = find_economic_domain_cell(Source::Output)?;
    if old_domain.len() != FACTORY_ECONOMIC_DOMAIN_CELL_LEN
        || new_domain.len() != FACTORY_ECONOMIC_DOMAIN_CELL_LEN
        || old_domain[8..40] != new_domain[8..40]
        || old_domain[8..40] != *claim.economic_root()
        || read_u64(&old_domain[72..], 0).checked_add(1) != Some(read_u64(&new_domain[72..], 0))
        || old_domain[40..72] != claim.old_registry().commitment()
        || new_domain[40..72] != claim.new_registry().commitment()
        || load_cell_capacity(domain_input, Source::Input).map_err(encoding)?
            != load_cell_capacity(domain_output, Source::Output).map_err(encoding)?
        || load_cell_lock_hash(domain_input, Source::Input).map_err(encoding)?
            != load_cell_lock_hash(domain_output, Source::Output).map_err(encoding)?
    {
        return bad();
    }
    let (vault_input, vault_args) = find_exchange_vault(type_hash, Source::Input)?;
    let (vault_output, output_args) = find_exchange_vault(type_hash, Source::Output)?;
    if vault_args != output_args
        || load_cell_capacity(vault_input, Source::Input)
            .map_err(encoding)?
            .checked_sub(claim.amount())
            != Some(load_cell_capacity(vault_output, Source::Output).map_err(encoding)?)
        || load_cell_data(vault_input, Source::Input).map_err(encoding)?.len() != 0
        || load_cell_data(vault_output, Source::Output).map_err(encoding)?.len() != 0
    {
        return bad();
    }
    let old_registry = claim.old_registry();
    let new_registry = claim.new_registry();
    if old_registry.count() != new_registry.count()
        || old_registry.aggregate()?
            != new_registry
                .aggregate()?
                .checked_add(claim.amount())
                .ok_or(ScriptError::MultiAssetEncoding)?
    {
        return bad();
    }
    let index = claim.beneficiary_index();
    let old_record = old_registry.record(index)?;
    let new_record = new_registry.record(index)?;
    for position in 0..old_registry.count() {
        if position != index && old_registry.record(position)? != new_registry.record(position)? {
            return bad();
        }
    }
    if old_record[..97] != new_record[..97]
        || read_u64(new_record, 105)
            != read_u64(old_record, 105)
                .checked_add(claim.amount())
                .ok_or(ScriptError::MultiAssetEncoding)?
        || read_u64(new_record, 105) > read_u64(new_record, 97)
        || &old_record[32..64] != claim.beneficiary_lock_hash()
        || &old_record[64..97] != claim.beneficiary_pubkey()
    {
        return bad();
    }
    let output_lock = load_cell_lock_hash(2, Source::Output).map_err(encoding)?;
    if output_lock.as_slice() != claim.beneficiary_lock_hash()
        || load_cell_capacity(2, Source::Output).map_err(encoding)? != claim.amount()
    {
        return bad();
    }
    let key = VerifyingKey::from_sec1_bytes(claim.beneficiary_pubkey())
        .map_err(|_| ScriptError::ParticipantWitnessEncoding)?;
    let signature = Signature::from_slice(claim.signature())
        .map_err(|_| ScriptError::ParticipantWitnessEncoding)?;
    key.verify_prehash(&load_tx_hash().map_err(encoding)?, &signature)
        .map_err(|_| ScriptError::ParticipantWitnessEncoding)
}

fn verify_economic_domain_transfer(raw: &[u8], type_hash: &[u8]) -> Result<()> {
    let claim = FactoryClaimRegistryRecoveryWitness::parse(raw)?;
    let tx = load_transaction().map_err(encoding)?;
    if tx.raw().inputs().len() != 4 || tx.raw().outputs().len() != 4 {
        return bad();
    }
    let state_input = actual_state_index(Source::Input, type_hash)?;
    let state_output = actual_state_index(Source::Output, type_hash)?;
    let old_state_raw = load_cell_data(state_input, Source::Input).map_err(encoding)?;
    let new_state_raw = load_cell_data(state_output, Source::Output).map_err(encoding)?;
    let old_state = FactoryMultiAssetStateHeader::parse(&old_state_raw)?;
    let new_state = FactoryMultiAssetStateHeader::parse(&new_state_raw)?;
    if old_state.phase() != FactoryPhase::Open
        || new_state.phase() != FactoryPhase::Open
        || !old_state.same_identity_without_ownership_root(&new_state)
        || new_state.update_number()
            != old_state
                .update_number()
                .checked_add(1)
                .ok_or(ScriptError::FactoryMultiAssetPartitionMismatch)?
        || new_state.outpoint_root() != [0; 32]
        || old_state.economic_root() != Some(claim.economic_root())
        || old_state.content_root() != claim.old_manifest().commitment().as_slice()
        || new_state.content_root() != claim.new_manifest().commitment().as_slice()
        || old_state.claim_registry_root() != Some(claim.old_registry().commitment().as_slice())
        || new_state.claim_registry_root() != Some(claim.new_registry().commitment().as_slice())
        || old_state.claim_registry_outstanding() != Some(claim.old_registry().aggregate()?)
        || new_state.claim_registry_outstanding() != Some(claim.new_registry().aggregate()?)
        || old_state.claim_registry_count() != Some(claim.old_registry().count())
        || new_state.claim_registry_count() != Some(claim.new_registry().count())
    {
        return bad();
    }
    let (domain_input, old_domain) = find_economic_domain_cell(Source::Input)?;
    let (domain_output, new_domain) = find_economic_domain_cell(Source::Output)?;
    if old_domain.len() != FACTORY_ECONOMIC_DOMAIN_CELL_LEN
        || new_domain.len() != FACTORY_ECONOMIC_DOMAIN_CELL_LEN
        || old_domain[8..40] != new_domain[8..40]
        || old_domain[8..40] != *claim.economic_root()
        || read_u64(&old_domain[72..], 0).checked_add(1) != Some(read_u64(&new_domain[72..], 0))
        || old_domain[40..72] != claim.old_registry().commitment()
        || new_domain[40..72] != claim.new_registry().commitment()
        || load_cell_capacity(domain_input, Source::Input).map_err(encoding)?
            != load_cell_capacity(domain_output, Source::Output).map_err(encoding)?
        || load_cell_lock_hash(domain_input, Source::Input).map_err(encoding)?
            != load_cell_lock_hash(domain_output, Source::Output).map_err(encoding)?
    {
        return bad();
    }
    let (vault_input, vault_args) = find_exchange_vault(type_hash, Source::Input)?;
    let (vault_output, output_args) = find_exchange_vault(type_hash, Source::Output)?;
    if vault_args != output_args
        || load_cell_capacity(vault_input, Source::Input).map_err(encoding)?
            != load_cell_capacity(vault_output, Source::Output).map_err(encoding)?
        || load_cell_data(vault_input, Source::Input).map_err(encoding)?.len() != 0
        || load_cell_data(vault_output, Source::Output).map_err(encoding)?.len() != 0
        || load_cell_lock_hash(vault_input, Source::Input).map_err(encoding)?
            != claim.old_manifest().entry(0)?.lock_hash
        || load_cell_lock_hash(vault_output, Source::Output).map_err(encoding)?
            != claim.new_manifest().entry(0)?.lock_hash
    {
        return bad();
    }
    let old_point = load_input_out_point(vault_input, Source::Input)
        .map_err(encoding)?
        .as_slice()
        .to_vec();
    if old_state.outpoint_root()
        != multi_asset_outpoint_set_commitment(old_state.content_root(), old_state.vault_count(), &old_point)?
            .as_slice()
    {
        return bad();
    }
    let old_registry = claim.old_registry();
    let new_registry = claim.new_registry();
    if old_registry.count() != new_registry.count()
        || old_registry.aggregate()? != new_registry.aggregate()?
    {
        return bad();
    }
    let index = claim.beneficiary_index();
    let old_record = old_registry.record(index)?;
    let new_record = new_registry.record(index)?;
    for position in 0..old_registry.count() {
        if position != index && old_registry.record(position)? != new_registry.record(position)? {
            return bad();
        }
    }
    if old_record[..32] != new_record[..32]
        || read_u64(old_record, 97) != read_u64(new_record, 97)
        || read_u64(old_record, 105) != read_u64(new_record, 105)
        || old_record[32..97] == new_record[32..97]
        || &new_record[32..64] != claim.beneficiary_lock_hash()
        || &new_record[64..97] != claim.beneficiary_pubkey()
        || claim.amount() != read_u64(old_record, 97)
    {
        return bad();
    }
    let key = VerifyingKey::from_sec1_bytes(&old_record[64..97])
        .map_err(|_| ScriptError::ParticipantWitnessEncoding)?;
    let signature = Signature::from_slice(claim.signature())
        .map_err(|_| ScriptError::ParticipantWitnessEncoding)?;
    key.verify_prehash(&load_tx_hash().map_err(encoding)?, &signature)
        .map_err(|_| ScriptError::ParticipantWitnessEncoding)
}

fn hash32(raw: &[u8]) -> [u8; 32] {
    let mut value = [0; 32];
    value.copy_from_slice(raw);
    value
}

fn authorize_source(
    profile: &FactoryTypeProfile,
    live: &FactoryMultiAssetStateHeader,
    cooperative: Option<&[u8]>,
) -> Result<()> {
    match cooperative {
        Some(raw) => {
            validate_factory_cooperative_base(profile, live, &parse_factory_cooperative_base(raw)?)
        }
        None => profile.validate_exact_source(live),
    }
}

/// Terminal retirement is admitted only with the explicit marker carried in
/// the witness-zero input type. The marker is bound to the economic root in
/// the Vault script arguments and does not alter ordinary materialisation
/// authorization, which remains the full Factory signature set in the frame.
pub fn validate_retirement_economic_root(marker: &[u8], root: &[u8]) -> Result<()> {
    if (marker.len() != FACTORY_RETIREMENT_MAGIC.len() + 32
        && marker.len() != FACTORY_RETIREMENT_MAGIC.len() + 64)
        || !marker.starts_with(FACTORY_RETIREMENT_MAGIC)
        || &marker[FACTORY_RETIREMENT_MAGIC.len()..FACTORY_RETIREMENT_MAGIC.len() + 32] != root
    {
        return Err(ScriptError::FactoryMultiAssetPartitionMismatch);
    }
    Ok(())
}

fn validate_retirement_ownership_root(marker: &[u8], ownership_root: Option<&[u8]>) -> Result<()> {
    if marker.len() == FACTORY_RETIREMENT_MAGIC.len() + 32 {
        if ownership_root.is_some() {
            return Err(ScriptError::FactoryMultiAssetPartitionMismatch);
        }
        return Ok(());
    }
    let Some(root) = ownership_root else {
        return Err(ScriptError::FactoryMultiAssetPartitionMismatch);
    };
    if root.iter().any(|byte| *byte != 0)
        || marker[FACTORY_RETIREMENT_MAGIC.len() + 32..]
            .iter()
            .any(|byte| *byte != 0)
    {
        return Err(ScriptError::FactoryMultiAssetPartitionMismatch);
    }
    Ok(())
}

fn validate_retirement_claim_registry(
    marker: &[u8],
    registry_root: Option<&[u8]>,
    outstanding: Option<u64>,
) -> Result<()> {
    let Some(root) = registry_root else {
        return Err(ScriptError::FactoryMultiAssetPartitionMismatch);
    };
    if marker.len() != FACTORY_RETIREMENT_MAGIC.len() + 64
        || outstanding != Some(0)
        || marker[FACTORY_RETIREMENT_MAGIC.len() + 32..] != *root
    {
        return Err(ScriptError::FactoryMultiAssetPartitionMismatch);
    }
    Ok(())
}

fn operation_digest(exact: [u8; 32], cooperative: Option<&[u8]>) -> Result<[u8; 32]> {
    match cooperative {
        Some(raw) => Ok(factory_cooperative_digest(
            &parse_factory_cooperative_base(raw)?,
            &exact,
        )),
        None => Ok(exact),
    }
}

fn authenticate_source(
    intent: &FactoryMaterialisationSource,
    type_hash: &[u8],
    cooperative: Option<&[u8]>,
) -> Result<Vec<u8>> {
    if actual_state_index(Source::Input, type_hash)? != 0
        || load_input_out_point(0, Source::Input)
            .map_err(encoding)?
            .as_slice()
            != intent.old_state_outpoint()
        || load_input(0, Source::Input)
            .map_err(encoding)?
            .since()
            .unpack()
            != 0u64
    {
        return bad();
    }
    let ty = load_cell_type(0, Source::Input)
        .map_err(encoding)?
        .ok_or(ScriptError::StateCellMissing)?;
    crate::multi_asset::require_immutable_authority_script(ty.as_slice())?;
    let args = ty.args().raw_data();
    if parse_factory_multi_asset_type_args(&args)? != intent.factory_id()
        || blake2b256(&[ty.as_slice()]).as_slice() != type_hash
    {
        return bad();
    }
    let data = load_cell_data(0, Source::Input).map_err(encoding)?;
    let old = FactoryMultiAssetStateHeader::parse(&data)?;
    authorize_source(&FactoryTypeProfile::parse(&args)?, &old, cooperative)?;
    if !old.vaults_are_bound()
        || old.chain_id() != intent.chain_id()
        || old.factory_id() != intent.factory_id()
        || old.participants_commitment() != intent.participants_commitment()
        || old.content_root() != intent.source().commitment()
        || old.outpoint_root() != intent.source_outpoint_root()?
        || old.vault_count() != intent.source().count()
        || load_cell_capacity(0, Source::Input).map_err(encoding)?
            != intent.factory_carrier_capacity()
    {
        return bad();
    }
    check_state_lock(0, Source::Input, type_hash)?;
    Ok(data)
}
fn verify_materialisation(
    raw: &[u8],
    type_hash: &[u8],
    tx: &ckb_std::ckb_types::packed::Transaction,
    cooperative: Option<&[u8]>,
) -> Result<()> {
    let proof = FactoryMaterialisationWitness::parse(raw)?;
    let intent = proof.intent();
    if load_tx_hash().map_err(encoding)? != intent.transaction_hash()
        || intent.factory_lock_script()[85..117] != *type_hash
    {
        return bad();
    }
    let old_data = authenticate_source(&intent.source_context(), type_hash, cooperative)?;
    let old = FactoryMultiAssetStateHeader::parse(&old_data)?;
    if let Some(marker) = load_witness_args(0, Source::Input)
        .map_err(encoding)?
        .input_type()
        .to_opt()
        .map(|data| data.raw_data())
        .filter(|data| data.starts_with(FACTORY_RETIREMENT_MAGIC))
    {
        if old.claim_registry_root().is_some() {
            validate_retirement_claim_registry(
                &marker,
                old.claim_registry_root(),
                old.claim_registry_outstanding(),
            )?;
        } else {
            validate_retirement_ownership_root(&marker, old.ownership_root())?;
        }
    }
    proof.verify_digest(&operation_digest(intent.signing_digest(), cooperative)?)?;
    verify_materialisation_cells(intent, &old, type_hash, tx)
}

const FACTORY_CLAIM_EXCHANGE_FACTORY_A_DOMAIN: &[u8] =
    b"CKB_MORPH_FACTORY_CLAIM_EXCHANGE_FACTORY_A_V1";
const FACTORY_CLAIM_EXCHANGE_FACTORY_B_DOMAIN: &[u8] =
    b"CKB_MORPH_FACTORY_CLAIM_EXCHANGE_FACTORY_B_V1";
const FACTORY_CLAIM_EXCHANGE_OWNER_DOMAIN: &[u8] = b"CKB_MORPH_FACTORY_CLAIM_EXCHANGE_OWNER_V1";

fn find_other_exchange_state(type_hash: &[u8]) -> Result<(usize, usize, Vec<u8>)> {
    let mut found = None;
    for index in 0..64 {
        let input_hash = match load_cell_type_hash(index, Source::Input) {
            Ok(Some(hash)) => hash,
            Ok(None) => continue,
            Err(SysError::IndexOutOfBound) | Err(SysError::ItemMissing) => break,
            Err(_) => return Err(ScriptError::Encoding),
        };
        if input_hash.as_slice() == type_hash {
            continue;
        }
        let data = load_cell_data(index, Source::Input).map_err(encoding)?;
        if FactoryMultiAssetStateHeader::parse(&data)
            .ok()
            .and_then(|header| header.claim_registry_root().map(|_| ()))
            .is_none()
        {
            continue;
        }
        if found.is_some() {
            return bad();
        }
        let output = actual_state_index(Source::Output, input_hash.as_slice())?;
        found = Some((index, output, data.to_vec()));
    }
    found.ok_or(ScriptError::StateCellMissing)
}

fn find_exchange_vault(type_hash: &[u8], source: Source) -> Result<(usize, Vec<u8>)> {
    let mut found = None;
    for index in 0..64 {
        let lock = match load_cell_lock(index, source) {
            Ok(lock) => lock,
            Err(SysError::IndexOutOfBound) | Err(SysError::ItemMissing) => break,
            Err(_) => return Err(ScriptError::Encoding),
        };
        let args = lock.args().raw_data();
        if args.len() != 96 || &args[32..64] != type_hash {
            continue;
        }
        if found.is_some() {
            return bad();
        }
        found = Some((index, args[64..96].to_vec()));
    }
    found.ok_or(ScriptError::StateCellMissing)
}

fn exchange_changed_records<'a>(
    old: &FactoryClaimRegistry<'a>,
    new: &FactoryClaimRegistry<'a>,
    allow_empty: bool,
) -> Result<Vec<(usize, &'a [u8], &'a [u8])>> {
    if old.count() != new.count() || old.aggregate()? != new.aggregate()? {
        return bad();
    }
    let mut changed = Vec::new();
    for index in 0..old.count() {
        let before = old.record(index)?;
        let after = new.record(index)?;
        if before == after {
            continue;
        }
        if before[..32] != after[..32]
            || before[97..] != after[97..]
            || before[32..64] == after[32..64]
            || before[64..97] == after[64..97]
        {
            return bad();
        }
        changed.push((index, before, after));
    }
    if (!allow_empty && changed.is_empty()) || changed.len() > FACTORY_POLICY_BATCH_MAX_TRADES {
        return bad();
    }
    Ok(changed)
}

fn verify_exchange_owner_signature(
    record: &[u8],
    signature: &[u8],
    digest: &[u8; 32],
) -> Result<()> {
    let key = VerifyingKey::from_sec1_bytes(&record[64..97])
        .map_err(|_| ScriptError::ParticipantWitnessEncoding)?;
    let signature =
        Signature::from_slice(signature).map_err(|_| ScriptError::ParticipantWitnessEncoding)?;
    key.verify_prehash(digest, &signature)
        .map_err(|_| ScriptError::ParticipantWitnessEncoding)
}

fn verify_exchange_factory(
    old: &FactoryMultiAssetStateHeader,
    new: &FactoryMultiAssetStateHeader,
    old_registry: &FactoryClaimRegistry,
    new_registry: &FactoryClaimRegistry,
    manifest: &MultiAssetVaultManifest,
    type_hash: &[u8],
    state_input: usize,
    state_output: usize,
    factory_domain: Option<&[u8]>,
    governance: Option<&FactorySignatureWitness>,
    allow_multiple: bool,
    allow_empty: bool,
    tx_hash: &[u8; 32],
    terms: &[u8],
) -> Result<Vec<(Vec<u8>, Vec<u8>)>> {
    if old.economic_root() != new.economic_root()
        || !old.same_identity_without_ownership_root(new)
        || old.update_number().checked_add(1) != Some(new.update_number())
        || old.phase() != new.phase()
        || old.claim_registry_root() != Some(old_registry.commitment().as_slice())
        || new.claim_registry_root() != Some(new_registry.commitment().as_slice())
        || old.claim_registry_outstanding() != Some(old_registry.aggregate()?)
        || new.claim_registry_outstanding() != Some(new_registry.aggregate()?)
        || old.claim_registry_count() != Some(old_registry.count())
        || new.claim_registry_count() != Some(new_registry.count())
        || old.content_root() != new.content_root()
        || load_cell_capacity(state_input, Source::Input).map_err(encoding)?
            != load_cell_capacity(state_output, Source::Output).map_err(encoding)?
        || load_cell_lock_hash(state_input, Source::Input).map_err(encoding)?
            != load_cell_lock_hash(state_output, Source::Output).map_err(encoding)?
    {
        return bad();
    }
    check_state_lock(state_input, Source::Input, type_hash)?;
    check_state_lock(state_output, Source::Output, type_hash)?;
    if manifest.count() != 1
        || manifest.entry(0)?.asset.kind != 0
        || manifest.commitment() != hash32(old.content_root())
    {
        return bad();
    }
    let (vault_input, vault_args) = find_exchange_vault(type_hash, Source::Input)?;
    let (vault_output, output_args) = find_exchange_vault(type_hash, Source::Output)?;
    if vault_args != output_args
        || load_cell_capacity(vault_input, Source::Input).map_err(encoding)?
            != load_cell_capacity(vault_output, Source::Output).map_err(encoding)?
        || load_cell_lock_hash(vault_input, Source::Input).map_err(encoding)?
            != manifest.entry(0)?.lock_hash
        || load_cell_lock_hash(vault_output, Source::Output).map_err(encoding)?
            != manifest.entry(0)?.lock_hash
        || !load_cell_data(vault_input, Source::Input)
            .map_err(encoding)?
            .is_empty()
        || !load_cell_data(vault_output, Source::Output)
            .map_err(encoding)?
            .is_empty()
    {
        return bad();
    }
    let old_point = load_input_out_point(vault_input, Source::Input)
        .map_err(encoding)?
        .as_slice()
        .to_vec();
    let old_root = multi_asset_outpoint_set_commitment(old.content_root(), 1, &old_point)?;
    if old.outpoint_root() != old_root.as_slice()
        || (new.vaults_are_bound() && new.outpoint_root().iter().all(|byte| *byte == 0))
        || (!new.vaults_are_bound() && new.outpoint_root().iter().any(|byte| *byte != 0))
    {
        return bad();
    }
    let changed = exchange_changed_records(old_registry, new_registry, allow_empty)?;
    if !allow_empty && !allow_multiple && changed.len() != 1 {
        return bad();
    }
    for (_, before, _) in &changed {
        if !allow_multiple && (read_u64(before, 97) != 10_000_000_000 || read_u64(before, 105) != 0)
        {
            return bad();
        }
    }
    if let Some(governance) = governance {
        if governance.participants_commitment() != old.participants_commitment() {
            return bad();
        }
        let domain = factory_domain.ok_or(ScriptError::FactoryMultiAssetPartitionMismatch)?;
        crate::verify_factory_signatures_for_digest(
            &blake2b256(&[domain, tx_hash, terms]),
            governance,
        )?;
    }
    Ok(changed
        .into_iter()
        .map(|(_, before, after)| (before.to_vec(), after.to_vec()))
        .collect())
}

fn verify_claim_exchange(
    raw: &[u8],
    transaction: &ckb_std::ckb_types::packed::Transaction,
    script: &Script,
) -> Result<()> {
    let exchange = FactoryClaimExchangeWitness::parse(raw)?;
    if transaction.raw().inputs().len() != 5
        || transaction.raw().outputs().len() != 5
        || transaction.raw().cell_deps().len() > 64
        || transaction.raw().header_deps().len() > 64
    {
        return bad();
    }
    let type_hash = load_script_hash().map_err(encoding)?;
    let own_state_input = actual_state_index(Source::Input, type_hash.as_slice())?;
    let own_state_output = actual_state_index(Source::Output, type_hash.as_slice())?;
    let own_old_raw = load_cell_data(own_state_input, Source::Input).map_err(encoding)?;
    let own_new_raw = load_cell_data(own_state_output, Source::Output).map_err(encoding)?;
    let own_old = FactoryMultiAssetStateHeader::parse(&own_old_raw)?;
    let own_new = FactoryMultiAssetStateHeader::parse(&own_new_raw)?;
    let (other_input, other_output, other_data) = find_other_exchange_state(type_hash.as_slice())?;
    let other_old = FactoryMultiAssetStateHeader::parse(&other_data)?;
    let other_new_raw = load_cell_data(other_output, Source::Output).map_err(encoding)?;
    let other_new = FactoryMultiAssetStateHeader::parse(&other_new_raw)?;
    let a_old = exchange.registry_a_old();
    let a_new = exchange.registry_a_new();
    let b_old = exchange.registry_b_old();
    let b_new = exchange.registry_b_new();
    let own_is_a = own_old.claim_registry_root() == Some(a_old.commitment().as_slice());
    let other_is_a = other_old.claim_registry_root() == Some(a_old.commitment().as_slice());
    if own_is_a == other_is_a {
        return bad();
    }
    let (a_old_state, a_new_state, a_input, a_output, b_old_state, b_new_state, b_input, b_output) =
        if own_is_a {
            (
                &own_old,
                &own_new,
                own_state_input,
                own_state_output,
                &other_old,
                &other_new,
                other_input,
                other_output,
            )
        } else {
            (
                &other_old,
                &other_new,
                other_input,
                other_output,
                &own_old,
                &own_new,
                own_state_input,
                own_state_output,
            )
        };
    let a_type_hash = if own_is_a {
        type_hash.to_vec()
    } else {
        load_cell_type_hash(a_input, Source::Input)
            .map_err(encoding)?
            .ok_or(ScriptError::StateCellMissing)?
            .as_slice()
            .to_vec()
    };
    let governance_a = exchange.governance_a();
    let a_result = verify_exchange_factory(
        a_old_state,
        a_new_state,
        &a_old,
        &a_new,
        &exchange.manifest_a(),
        &a_type_hash,
        a_input,
        a_output,
        Some(FACTORY_CLAIM_EXCHANGE_FACTORY_A_DOMAIN),
        Some(&governance_a),
        false,
        false,
        &load_tx_hash().map_err(encoding)?,
        &raw[..1582],
    )?;
    let b_type_hash = load_cell_type_hash(b_input, Source::Input)
        .map_err(encoding)?
        .ok_or(ScriptError::StateCellMissing)?;
    let governance_b = exchange.governance_b();
    let b_result = verify_exchange_factory(
        b_old_state,
        b_new_state,
        &b_old,
        &b_new,
        &exchange.manifest_b(),
        b_type_hash.as_slice(),
        b_input,
        b_output,
        Some(FACTORY_CLAIM_EXCHANGE_FACTORY_B_DOMAIN),
        Some(&governance_b),
        false,
        false,
        &load_tx_hash().map_err(encoding)?,
        &raw[..1582],
    )?;
    if a_result[0].0[32..97] != b_result[0].1[32..97]
        || b_result[0].0[32..97] != a_result[0].1[32..97]
    {
        return bad();
    }
    let tx_hash = load_tx_hash().map_err(encoding)?;
    let owner_digest = blake2b256(&[FACTORY_CLAIM_EXCHANGE_OWNER_DOMAIN, &tx_hash, &raw[..1582]]);
    verify_exchange_owner_signature(&a_result[0].0, exchange.owner_a_signature(), &owner_digest)?;
    verify_exchange_owner_signature(&b_result[0].0, exchange.owner_b_signature(), &owner_digest)?;
    let _ = script;
    Ok(())
}

fn verify_economic_policy_commitment(policy: &[u8], commitment: &[u8]) -> Result<()> {
    if policy.len() != FACTORY_ECONOMIC_POLICY_TERMS_LEN
        || &policy[..8] != FACTORY_ECONOMIC_POLICY_TERMS_MAGIC
        || blake2b256(&[FACTORY_ECONOMIC_POLICY_DOMAIN, policy]) != hash32(commitment)
    {
        return bad();
    }
    Ok(())
}

fn verify_policy_claim_exchange(
    raw: &[u8],
    transaction: &ckb_std::ckb_types::packed::Transaction,
) -> Result<()> {
    let exchange = FactoryPolicyClaimExchangeWitness::parse(raw)?;
    if transaction.raw().inputs().len() != 5
        || transaction.raw().outputs().len() != 5
        || transaction.raw().cell_deps().len() > 64
        || transaction.raw().header_deps().len() > 64
    {
        return bad();
    }
    let type_hash = load_script_hash().map_err(encoding)?;
    let own_state_input = actual_state_index(Source::Input, type_hash.as_slice())?;
    let own_state_output = actual_state_index(Source::Output, type_hash.as_slice())?;
    let own_old_raw = load_cell_data(own_state_input, Source::Input).map_err(encoding)?;
    let own_new_raw = load_cell_data(own_state_output, Source::Output).map_err(encoding)?;
    let own_old = FactoryMultiAssetStateHeader::parse(&own_old_raw)?;
    let own_new = FactoryMultiAssetStateHeader::parse(&own_new_raw)?;
    let (other_input, other_output, other_data) = find_other_exchange_state(type_hash.as_slice())?;
    let other_old = FactoryMultiAssetStateHeader::parse(&other_data)?;
    let other_new_raw = load_cell_data(other_output, Source::Output).map_err(encoding)?;
    let other_new = FactoryMultiAssetStateHeader::parse(&other_new_raw)?;
    let a_old = exchange.registry_a_old();
    let a_new = exchange.registry_a_new();
    let b_old = exchange.registry_b_old();
    let b_new = exchange.registry_b_new();
    let own_is_a = own_old.claim_registry_root() == Some(a_old.commitment().as_slice());
    let other_is_a = other_old.claim_registry_root() == Some(a_old.commitment().as_slice());
    if own_is_a == other_is_a {
        return bad();
    }
    let (a_old_state, a_new_state, a_input, a_output, b_old_state, b_new_state, b_input, b_output) =
        if own_is_a {
            (
                &own_old,
                &own_new,
                own_state_input,
                own_state_output,
                &other_old,
                &other_new,
                other_input,
                other_output,
            )
        } else {
            (
                &other_old,
                &other_new,
                other_input,
                other_output,
                &own_old,
                &own_new,
                own_state_input,
                own_state_output,
            )
        };
    verify_economic_policy_commitment(
        exchange.policy_a(),
        a_old_state.challenge_policy_commitment(),
    )?;
    verify_economic_policy_commitment(
        exchange.policy_a(),
        a_new_state.challenge_policy_commitment(),
    )?;
    verify_economic_policy_commitment(
        exchange.policy_b(),
        b_old_state.challenge_policy_commitment(),
    )?;
    verify_economic_policy_commitment(
        exchange.policy_b(),
        b_new_state.challenge_policy_commitment(),
    )?;
    if exchange.policy_a()[20..52] != exchange.policy_b()[20..52]
        || read_u64(&exchange.policy_a()[52..], 0) != read_u64(&exchange.policy_b()[52..], 0)
    {
        return bad();
    }
    let a_type_hash = if own_is_a {
        type_hash.to_vec()
    } else {
        load_cell_type_hash(a_input, Source::Input)
            .map_err(encoding)?
            .ok_or(ScriptError::StateCellMissing)?
            .as_slice()
            .to_vec()
    };
    let a_result = verify_exchange_factory(
        a_old_state,
        a_new_state,
        &a_old,
        &a_new,
        &exchange.manifest_a(),
        &a_type_hash,
        a_input,
        a_output,
        None,
        None,
        false,
        false,
        &load_tx_hash().map_err(encoding)?,
        &raw[..1582],
    )?;
    let b_type_hash = load_cell_type_hash(b_input, Source::Input)
        .map_err(encoding)?
        .ok_or(ScriptError::StateCellMissing)?;
    let b_result = verify_exchange_factory(
        b_old_state,
        b_new_state,
        &b_old,
        &b_new,
        &exchange.manifest_b(),
        b_type_hash.as_slice(),
        b_input,
        b_output,
        None,
        None,
        false,
        false,
        &load_tx_hash().map_err(encoding)?,
        &raw[..1582],
    )?;
    if a_result[0].0[32..97] != b_result[0].1[32..97]
        || b_result[0].0[32..97] != a_result[0].1[32..97]
    {
        return bad();
    }
    let tx_hash = load_tx_hash().map_err(encoding)?;
    let owner_digest = blake2b256(&[
        FACTORY_POLICY_CLAIM_EXCHANGE_OWNER_DOMAIN,
        &tx_hash,
        &raw[..1582],
        exchange.policy_a(),
        exchange.policy_b(),
    ]);
    verify_exchange_owner_signature(&a_result[0].0, exchange.owner_a_signature(), &owner_digest)?;
    verify_exchange_owner_signature(&b_result[0].0, exchange.owner_b_signature(), &owner_digest)?;
    Ok(())
}

fn verify_policy_batch_exchange(
    raw: &[u8],
    transaction: &ckb_std::ckb_types::packed::Transaction,
) -> Result<()> {
    let exchange = FactoryPolicyBatchExchangeWitness::parse(raw)?;
    if transaction.raw().inputs().len() != 5
        || transaction.raw().outputs().len() != 5
        || transaction.raw().cell_deps().len() > 64
        || transaction.raw().header_deps().len() > 64
    {
        return bad();
    }
    let type_hash = load_script_hash().map_err(encoding)?;
    let own_state_input = actual_state_index(Source::Input, type_hash.as_slice())?;
    let own_state_output = actual_state_index(Source::Output, type_hash.as_slice())?;
    let own_old_raw = load_cell_data(own_state_input, Source::Input).map_err(encoding)?;
    let own_new_raw = load_cell_data(own_state_output, Source::Output).map_err(encoding)?;
    let own_old = FactoryMultiAssetStateHeader::parse(&own_old_raw)?;
    let own_new = FactoryMultiAssetStateHeader::parse(&own_new_raw)?;
    let (other_input, other_output, other_data) = find_other_exchange_state(type_hash.as_slice())?;
    let other_old = FactoryMultiAssetStateHeader::parse(&other_data)?;
    let other_new_raw = load_cell_data(other_output, Source::Output).map_err(encoding)?;
    let other_new = FactoryMultiAssetStateHeader::parse(&other_new_raw)?;
    let a_old = exchange.registry_a_old();
    let a_new = exchange.registry_a_new();
    let b_old = exchange.registry_b_old();
    let b_new = exchange.registry_b_new();
    let own_is_a = own_old.claim_registry_root() == Some(a_old.commitment().as_slice());
    let other_is_a = other_old.claim_registry_root() == Some(a_old.commitment().as_slice());
    if own_is_a == other_is_a {
        return bad();
    }
    let (a_old_state, a_new_state, a_input, a_output, b_old_state, b_new_state, b_input, b_output) =
        if own_is_a {
            (
                &own_old,
                &own_new,
                own_state_input,
                own_state_output,
                &other_old,
                &other_new,
                other_input,
                other_output,
            )
        } else {
            (
                &other_old,
                &other_new,
                other_input,
                other_output,
                &own_old,
                &own_new,
                own_state_input,
                own_state_output,
            )
        };
    let joint = exchange.is_joint_settlement();
    if joint {
        if a_old_state.phase() != FactoryPhase::Selected
            || b_old_state.phase() != FactoryPhase::Selected
            || a_new_state.phase() != FactoryPhase::Selected
            || b_new_state.phase() != FactoryPhase::Selected
            || a_old_state.state_root() != b_old_state.state_root()
            || a_new_state.state_root() != b_new_state.state_root()
            || a_old_state.state_root() != a_new_state.state_root()
            || a_old_state.claim_registry_root() != a_new_state.claim_registry_root()
            || b_old_state.claim_registry_root() != b_new_state.claim_registry_root()
            || a_old_state.non_interference_digest() == [11; 32]
            || b_old_state.non_interference_digest() == [11; 32]
        {
            return bad();
        }
    } else {
        verify_economic_policy_commitment(
            exchange.policy_a(),
            a_old_state.challenge_policy_commitment(),
        )?;
        verify_economic_policy_commitment(
            exchange.policy_a(),
            a_new_state.challenge_policy_commitment(),
        )?;
        verify_economic_policy_commitment(
            exchange.policy_b(),
            b_old_state.challenge_policy_commitment(),
        )?;
        verify_economic_policy_commitment(
            exchange.policy_b(),
            b_new_state.challenge_policy_commitment(),
        )?;
        if exchange.policy_a()[20..52] != exchange.policy_b()[20..52]
            || read_u64(&exchange.policy_a()[52..], 0) != read_u64(&exchange.policy_b()[52..], 0)
        {
            return bad();
        }
        let a_changes = exchange_changed_records(&a_old, &a_new, false)?;
        let b_changes = exchange_changed_records(&b_old, &b_new, false)?;
        if a_changes.len() != b_changes.len()
            || a_changes.len() < 2
            || a_changes.len() > FACTORY_POLICY_BATCH_MAX_TRADES
        {
            return bad();
        }
        let max_amount = read_u64(&exchange.policy_a()[52..], 0);
        for (_, before, _) in a_changes.iter().chain(b_changes.iter()) {
            if read_u64(before, 97) > max_amount || read_u64(before, 105) != 0 {
                return bad();
            }
        }
    }
    let a_type_hash = if own_is_a {
        type_hash.to_vec()
    } else {
        load_cell_type_hash(a_input, Source::Input)
            .map_err(encoding)?
            .ok_or(ScriptError::StateCellMissing)?
            .as_slice()
            .to_vec()
    };
    let a_result = verify_exchange_factory(
        a_old_state,
        a_new_state,
        &a_old,
        &a_new,
        &exchange.manifest_a(),
        &a_type_hash,
        a_input,
        a_output,
        None,
        None,
        !joint,
        joint,
        &load_tx_hash().map_err(encoding)?,
        &raw[..1582],
    )?;
    let b_type_hash = load_cell_type_hash(b_input, Source::Input)
        .map_err(encoding)?
        .ok_or(ScriptError::StateCellMissing)?;
    let b_result = verify_exchange_factory(
        b_old_state,
        b_new_state,
        &b_old,
        &b_new,
        &exchange.manifest_b(),
        b_type_hash.as_slice(),
        b_input,
        b_output,
        None,
        None,
        !joint,
        joint,
        &load_tx_hash().map_err(encoding)?,
        &raw[..1582],
    )?;
    if !joint && a_result.len() != b_result.len() {
        return bad();
    }
    for index in 0..a_result.len() {
        if a_result[index].0[32..97] != b_result[index].1[32..97]
            || b_result[index].0[32..97] != a_result[index].1[32..97]
        {
            return bad();
        }
    }
    let tx_hash = load_tx_hash().map_err(encoding)?;
    let owner_digest = blake2b256(&[
        FACTORY_POLICY_BATCH_EXCHANGE_OWNER_DOMAIN,
        &tx_hash,
        &raw[..1582],
        exchange.policy_a(),
        exchange.policy_b(),
    ]);
    if joint {
        for (index, record) in [
            a_old.record(0)?,
            b_old.record(0)?,
            a_old.record(1)?,
            b_old.record(1)?,
        ]
        .into_iter()
        .enumerate()
        {
            verify_exchange_owner_signature(
                record,
                exchange.owner_signature(index)?,
                &owner_digest,
            )?;
        }
        return Ok(());
    }
    for index in 0..a_result.len() {
        verify_exchange_owner_signature(
            &a_result[index].0,
            exchange.owner_signature(index * 2)?,
            &owner_digest,
        )?;
        verify_exchange_owner_signature(
            &b_result[index].0,
            exchange.owner_signature(index * 2 + 1)?,
            &owner_digest,
        )?;
    }
    Ok(())
}

fn verify_materialisation_cells(
    intent: &FactoryMaterialisationIntent,
    old: &FactoryMultiAssetStateHeader,
    type_hash: &[u8],
    tx: &ckb_std::ckb_types::packed::Transaction,
) -> Result<()> {
    let inputs = tx.raw().inputs().len();
    let outputs = tx.raw().outputs().len();
    if inputs > 64
        || outputs > 64
        || inputs < 1 + intent.source().count()
        || outputs == 0
        || tx.raw().cell_deps().len() > 64
        || tx.raw().header_deps().len() > 64
    {
        return bad();
    }
    let positions =
        verify_vault_manifest_set(intent.source(), Some(intent.source_points()), Source::Input)?;
    for (i, position) in positions.iter().enumerate().take(intent.source().count()) {
        if *position != i + 1
            || load_input(*position, Source::Input)
                .map_err(encoding)?
                .since()
                .unpack()
                != 0u64
        {
            return bad();
        }
    }
    let state_lock = load_cell_lock_hash(0, Source::Input).map_err(encoding)?;
    let mut protected = [false; 64];
    protected[0] = true;
    if let Some(retained) = intent.retained() {
        let data = load_cell_data(0, Source::Output).map_err(encoding)?;
        let new = FactoryMultiAssetStateHeader::parse(&data)?;
        if !old.same_identity(&new)
            || old.phase() != new.phase()
            || new.update_number()
                != old
                    .update_number()
                    .checked_add(1)
                    .ok_or(ScriptError::NonMonotonicStateNumber)?
            || new.vaults_are_bound()
            || new.content_root() != retained.commitment()
            || new.vault_count() != retained.count()
            || load_cell_type_hash(0, Source::Output)
                .map_err(encoding)?
                .as_ref()
                .map(|hash| hash.as_slice())
                != Some(type_hash)
            || load_cell_lock_hash(0, Source::Output).map_err(encoding)? != state_lock
            || load_cell_capacity(0, Source::Output).map_err(encoding)?
                != intent.factory_carrier_capacity()
        {
            return bad();
        }
        check_state_lock(0, Source::Output, type_hash)?;
        let positions = verify_vault_manifest_set(retained, None, Source::Output)?;
        for (i, position) in positions.iter().enumerate().take(retained.count()) {
            if *position != i + 1 {
                return bad();
            }
            protected[*position] = true;
        }
    } else {
        if load_cell_capacity(0, Source::Output).map_err(encoding)?
            != intent.factory_carrier_capacity()
            || load_cell_type_hash(0, Source::Output)
                .map_err(encoding)?
                .is_some()
            || !load_cell_data(0, Source::Output)
                .map_err(encoding)?
                .is_empty()
            || load_cell_lock(0, Source::Output)
                .map_err(encoding)?
                .as_slice()
                != intent.refund_script()
        {
            return bad();
        }
    }
    let mut external_inputs = 0u64;
    let mut external_outputs = 0u64;
    for i in 1 + intent.source().count()..inputs {
        if load_cell_type_hash(i, Source::Input)
            .map_err(encoding)?
            .is_some()
            || !load_cell_data(i, Source::Input)
                .map_err(encoding)?
                .is_empty()
            || intent.is_custody_lock(&load_cell_lock_hash(i, Source::Input).map_err(encoding)?)?
            || load_cell_lock_hash(i, Source::Input).map_err(encoding)? == state_lock
        {
            return bad();
        }
        external_inputs = external_inputs
            .checked_add(load_cell_capacity(i, Source::Input).map_err(encoding)?)
            .ok_or(ScriptError::MultiAssetCapacityMismatch)?;
    }
    for i in 0..intent.child_count() {
        let child = intent.child(i)?;
        let scripts = child.evidence.scripts();
        let state = child.state_output_index;
        if state >= outputs
            || load_cell_data(state, Source::Output)
                .map_err(encoding)?
                .as_slice()
                != child.creation_header()?
            || load_cell_capacity(state, Source::Output).map_err(encoding)?
                != child.carrier_capacity
            || load_cell_lock(state, Source::Output)
                .map_err(encoding)?
                .as_slice()
                != scripts.script(5)?
            || load_cell_type(state, Source::Output)
                .map_err(encoding)?
                .as_ref()
                .map(|script| script.as_slice())
                != Some(scripts.script(4)?)
        {
            return bad();
        }
        protected[state] = true;
        for role in 0..3 {
            if blake2b256(&[scripts.script(role)?]) == state_lock {
                return bad();
            }
        }
        let found = verify_vault_manifest_set(child.evidence.manifest(), None, Source::Output)?;
        for (j, position) in found
            .iter()
            .enumerate()
            .take(child.evidence.manifest().count())
        {
            let point = child.evidence.outpoint(j)?;
            if *position != crate::read_u32(point, 32) as usize {
                return bad();
            }
            protected[*position] = true;
        }
    }
    for (i, is_protected) in protected.iter().enumerate().take(outputs) {
        if load_cell_capacity(i, Source::Output).map_err(encoding)?
            < load_cell_occupied_capacity(i, Source::Output).map_err(encoding)?
        {
            return bad();
        }
        let lock = load_cell_lock_hash(i, Source::Output).map_err(encoding)?;
        let ty = load_cell_type_hash(i, Source::Output).map_err(encoding)?;
        let expected_parent = intent.retained().is_some() && i == 0;
        if (ty.as_ref().map(|hash| hash.as_slice()) == Some(type_hash) || lock == state_lock)
            && !expected_parent
        {
            return bad();
        }
        for child_index in 0..intent.child_count() {
            let child = intent.child(child_index)?;
            if (ty == Some(child.state_type_hash()) || lock == child.state_lock_hash())
                && i != child.state_output_index
            {
                return bad();
            }
        }
        if !is_protected {
            if ty.is_some()
                || !load_cell_data(i, Source::Output)
                    .map_err(encoding)?
                    .is_empty()
                || intent.is_custody_lock(&lock)?
            {
                return bad();
            }
            external_outputs = external_outputs
                .checked_add(load_cell_capacity(i, Source::Output).map_err(encoding)?)
                .ok_or(ScriptError::MultiAssetCapacityMismatch)?;
        }
    }
    if external_inputs
        < external_outputs
            .checked_add(intent.external_carrier_contribution())
            .ok_or(ScriptError::MultiAssetCapacityMismatch)?
    {
        return Err(ScriptError::SponsorFeeMismatch);
    }
    Ok(())
}

/// Fast reserve gate: the exact Factory Type on input zero must execute the
/// complete verifier. Both scripts consume the same global witness-zero frame;
/// a group witness or another source cell cannot supply delegated authority.
/// Bounds and the actual raw transaction hash are checked here as well, without
/// repeating the Type's signatures, rights proofs or physical conservation.
pub fn validate_vault_gate(raw: &[u8], factory: &[u8], type_hash: &[u8]) -> Result<()> {
    let transaction = load_transaction().map_err(encoding)?;
    validate_transaction_bounds(&transaction)?;
    let witness = load_witness_args(0, Source::Input).map_err(encoding)?;
    if witness
        .output_type()
        .to_opt()
        .as_ref()
        .map(|frame| frame.raw_data().as_ref() == raw)
        != Some(true)
    {
        return bad();
    }
    let transaction_hash = load_tx_hash().map_err(encoding)?;
    let input_type = witness.input_type().to_opt().map(|frame| frame.raw_data());
    let cooperative = input_type
        .as_deref()
        .filter(|raw| !raw.starts_with(FACTORY_RETIREMENT_MAGIC));
    if raw.starts_with(FACTORY_SUCCESSION_MAGIC) {
        if cooperative.is_some() {
            return bad();
        }
        return succession::verify_vault(raw, factory, type_hash);
    }
    if raw.starts_with(FACTORY_REDUCED_RELEASE_MAGIC) {
        if raw.len() >= 12
            && crate::read_u16(raw, 10) == FactoryTransitionOperation::ReducedChild as u16
        {
            let view = factory_reduced_child_view(raw)?;
            let source = view.source_context()?;
            if transaction_hash.as_slice() != &raw[72..104]
                || transaction_hash != view.transaction_hash()
                || cooperative.is_some()
                || source.factory_id() != factory
                || load_script_hash().map_err(encoding)? != source.source().entry(0)?.lock_hash
            {
                return bad();
            }
            authenticate_source(&source, type_hash, None)?;
            return Ok(());
        }
        let proof = FactoryReducedReleaseWitness::parse(raw)?;
        if transaction_hash.as_slice() != proof.transaction_hash()
            || proof.before().factory_id() != factory
            || load_script_hash().map_err(encoding)? != proof.source().entry(0)?.lock_hash
        {
            return bad();
        }
        authenticate_reduced_source(&proof, type_hash, cooperative)?;
        return Ok(());
    }
    let view = FactoryMaterialisationView::parse(raw)?;
    let source = view.source_context()?;
    if transaction_hash != view.transaction_hash()
        || source.factory_id() != factory
        || load_script_hash().map_err(encoding)? != source.source().entry(0)?.lock_hash
    {
        return bad();
    }
    authenticate_source(&source, type_hash, cooperative)?;
    Ok(())
}
pub fn verify_child_creation<'a>(
    raw: &'a [u8],
    header: &crate::multi_asset::MultiAssetStateHeader,
    state_type_hash: &[u8],
    factory_origin: &[u8],
) -> Result<FactoryMaterialisationChild<'a>> {
    if load_cell_type_hash(0, Source::Input)
        .map_err(encoding)?
        .as_ref()
        .map(|hash| hash.as_slice())
        != Some(factory_origin)
    {
        return bad();
    }
    let parent = load_cell_data(0, Source::Input).map_err(encoding)?;
    let parent = FactoryMultiAssetStateHeader::parse(&parent)?;
    let parent_type = load_cell_type(0, Source::Input)
        .map_err(encoding)?
        .ok_or(ScriptError::StateCellMissing)?;
    let parent_args = parent_type.args().raw_data();
    if parse_factory_multi_asset_type_args(&parent_args)? != parent.factory_id()
        || !parent.vaults_are_bound()
    {
        return bad();
    }
    let view = if raw.starts_with(FACTORY_REDUCED_RELEASE_MAGIC) {
        factory_reduced_child_view(raw)?
    } else {
        FactoryMaterialisationView::parse(raw)?
    };
    let source = view.source_context()?;
    if source.old_state_outpoint()
        != load_input_out_point(0, Source::Input)
            .map_err(encoding)?
            .as_slice()
        || source.factory_id() != parent.factory_id()
        || load_tx_hash().map_err(encoding)? != view.transaction_hash()
    {
        return bad();
    }
    let child = view.child_by_anchor(header.funding_anchor())?;
    if child.state_output_index >= 64 {
        return bad();
    }
    let input = load_input(0, Source::Input).map_err(encoding)?;
    if input.since().unpack() != 0u64
        || blake2b256(&[
            input.as_slice(),
            &(child.state_output_index as u64).to_le_bytes(),
        ])
        .as_slice()
            != header.funding_anchor()
    {
        return bad();
    }
    if header.as_bytes() != child.creation_header()?
        || child.evidence.scripts().script(4)?.len() != 125
        || child.evidence.scripts().script(4)?[85..117] != *factory_origin
        || child.state_type_hash().as_slice() != state_type_hash
    {
        return bad();
    }
    Ok(child)
}

fn authenticate_reduced_source(
    proof: &FactoryReducedReleaseWitness,
    type_hash: &[u8],
    cooperative: Option<&[u8]>,
) -> Result<()> {
    if actual_state_index(Source::Input, type_hash)? != 0
        || load_input_out_point(0, Source::Input)
            .map_err(encoding)?
            .as_slice()
            != proof.old_state_outpoint()
        || load_input(0, Source::Input)
            .map_err(encoding)?
            .since()
            .unpack()
            != 0u64
        || load_cell_data(0, Source::Input)
            .map_err(encoding)?
            .as_slice()
            != proof.before().as_bytes()
        || load_cell_capacity(0, Source::Input).map_err(encoding)? != proof.carrier_capacity()
    {
        return bad();
    }
    let ty = load_cell_type(0, Source::Input)
        .map_err(encoding)?
        .ok_or(ScriptError::StateCellMissing)?;
    crate::multi_asset::require_immutable_authority_script(ty.as_slice())?;
    if cooperative.is_some() && !proof.operation().is_full() {
        return bad();
    }
    authorize_source(
        &FactoryTypeProfile::parse(&ty.args().raw_data())?,
        proof.before(),
        cooperative,
    )?;
    if blake2b256(&[ty.as_slice()]).as_slice() != type_hash
        || proof.factory_lock_script()[85..117] != *type_hash
    {
        return bad();
    }
    check_state_lock(0, Source::Input, type_hash)
}

fn verify_reduced_release(
    raw: &[u8],
    type_hash: &[u8],
    tx: &ckb_std::ckb_types::packed::Transaction,
    cooperative: Option<&[u8]>,
) -> Result<()> {
    let proof = FactoryReducedReleaseWitness::parse(raw)?;
    authenticate_reduced_source(&proof, type_hash, cooperative)?;
    if load_tx_hash().map_err(encoding)?.as_slice() != proof.transaction_hash()
        || actual_state_index(Source::Output, type_hash)? != 0
        || load_cell_data(0, Source::Output)
            .map_err(encoding)?
            .as_slice()
            != proof.after().as_bytes()
        || load_cell_capacity(0, Source::Output).map_err(encoding)? != proof.carrier_capacity()
        || load_cell_lock_hash(0, Source::Input).map_err(encoding)?
            != load_cell_lock_hash(0, Source::Output).map_err(encoding)?
    {
        return bad();
    }
    check_state_lock(0, Source::Output, type_hash)?;
    proof.verify_digest(&operation_digest(proof.signing_digest(), cooperative)?)?;
    if let Some(intent) = proof.child_intent() {
        return verify_materialisation_cells(intent, proof.before(), type_hash, tx);
    }
    if !proof.operation().moves_custody() {
        no_vault_inputs(proof.source())?;
        return verify_factory_external_contributions(&proof, tx, 1, 1);
    }
    let inputs = tx.raw().inputs().len();
    let outputs = tx.raw().outputs().len();
    let input_end = 1 + proof.source().count();
    let protected_end = 1 + proof.retained().count() + proof.payout_count();
    if inputs < input_end || outputs < protected_end {
        return bad();
    }
    let source_positions =
        verify_vault_manifest_set(proof.source(), Some(proof.source_points()), Source::Input)?;
    let retained_positions = verify_vault_manifest_set(proof.retained(), None, Source::Output)?;
    for (i, position) in source_positions
        .iter()
        .enumerate()
        .take(proof.source().count())
    {
        if *position != i + 1
            || load_input(*position, Source::Input)
                .map_err(encoding)?
                .since()
                .unpack()
                != 0u64
        {
            return bad();
        }
    }
    for (i, position) in retained_positions
        .iter()
        .enumerate()
        .take(proof.retained().count())
    {
        if *position != i + 1 {
            return bad();
        }
    }
    check_vault_args(
        proof.source(),
        &source_positions,
        Source::Input,
        proof.before().factory_id(),
        type_hash,
    )?;
    check_vault_args(
        proof.retained(),
        &retained_positions,
        Source::Output,
        proof.before().factory_id(),
        type_hash,
    )?;
    for i in 0..proof.payout_count() {
        let payout = proof.payout(i)?;
        let index = payout.output_index;
        let ty = load_cell_type(index, Source::Output).map_err(encoding)?;
        let data = load_cell_data(index, Source::Output).map_err(encoding)?;
        if load_cell_capacity(index, Source::Output).map_err(encoding)?
            != payout.allocation.capacity()?
            || load_cell_lock(index, Source::Output)
                .map_err(encoding)?
                .as_slice()
                != payout.lock_script
            || ty.as_ref().map(|script| script.as_slice()) != proof.type_script(payout.asset)?
            || (payout.asset.kind == 0 && !data.is_empty())
            || (payout.asset.kind == 1 && data.as_slice() != payout.allocation.amount.to_le_bytes())
        {
            return bad();
        }
    }
    verify_factory_external_contributions(&proof, tx, input_end, protected_end)
}

/// External wallets fund only the explicitly derived deposit and fees. Vault
/// value and the State carrier always conserve independently. Every Type has
/// a separate quantity equation; unrelated typed inputs/outputs are rejected.
fn verify_factory_external_contributions(
    proof: &FactoryReducedReleaseWitness,
    tx: &ckb_std::ckb_types::packed::Transaction,
    input_start: usize,
    protected_end: usize,
) -> Result<()> {
    let inputs = tx.raw().inputs().len();
    let outputs = tx.raw().outputs().len();
    let custody_lock = proof.source().entry(0)?.lock_hash;
    let state_lock = load_cell_lock_hash(0, Source::Input).map_err(encoding)?;
    let (assets, count) = proof.assets()?;
    let mut tokens_in = [0u128; 16];
    let mut tokens_out = [0u128; 16];
    let mut capacity_in = 0u64;
    let mut capacity_out = 0u64;
    for (source, start, end, amounts, capacity) in [
        (
            Source::Input,
            input_start,
            inputs,
            &mut tokens_in,
            &mut capacity_in,
        ),
        (
            Source::Output,
            protected_end,
            outputs,
            &mut tokens_out,
            &mut capacity_out,
        ),
    ] {
        for i in start..end {
            let lock = load_cell_lock_hash(i, source).map_err(encoding)?;
            if lock == custody_lock || lock == state_lock {
                return bad();
            }
            let data = load_cell_data(i, source).map_err(encoding)?;
            match load_cell_type_hash(i, source).map_err(encoding)? {
                None => {
                    if !data.is_empty() {
                        return bad();
                    }
                }
                Some(hash) => {
                    let j = assets[..count]
                        .iter()
                        .position(|asset| asset.kind == 1 && asset.type_hash == hash)
                        .ok_or(ScriptError::FactoryMultiAssetPartitionMismatch)?;
                    if data.len() != 16 {
                        return bad();
                    }
                    amounts[j] = amounts[j]
                        .checked_add(crate::read_u128(&data, 0))
                        .ok_or(ScriptError::MultiAssetConservationMismatch)?;
                }
            }
            *capacity = capacity
                .checked_add(load_cell_capacity(i, source).map_err(encoding)?)
                .ok_or(ScriptError::MultiAssetCapacityMismatch)?;
        }
    }
    let deposited_capacity = proof
        .deposited_value(crate::multi_asset::MultiAssetId::CKB)?
        .capacity()?;
    for (j, asset) in assets.iter().enumerate().take(count) {
        let deposit = proof.deposited_value(*asset)?;
        if asset.kind == 1
            && tokens_in[j]
                != tokens_out[j]
                    .checked_add(deposit.amount)
                    .ok_or(ScriptError::MultiAssetConservationMismatch)?
        {
            return Err(ScriptError::MultiAssetConservationMismatch);
        }
    }
    if capacity_in
        < capacity_out
            .checked_add(deposited_capacity)
            .ok_or(ScriptError::MultiAssetCapacityMismatch)?
    {
        return Err(ScriptError::SponsorFeeMismatch);
    }
    for i in 0..outputs {
        if load_cell_capacity(i, Source::Output).map_err(encoding)?
            < load_cell_occupied_capacity(i, Source::Output).map_err(encoding)?
        {
            return bad();
        }
        if i != 0 && load_cell_lock_hash(i, Source::Output).map_err(encoding)? == state_lock {
            return bad();
        }
    }
    Ok(())
}
