use super::*;

fn valid_header(
    header: &FactoryMultiAssetStateHeader,
    manifest: &MultiAssetVaultManifest,
) -> Result<()> {
    let entry = manifest.entry(0)?;
    if header.phase() != FactoryPhase::Open
        || header.economic_root().is_none_or(|root| root == [0; 32])
        || header.vault_count() != 1
        || manifest.count() != 1
        || entry.asset.kind != 0
        || manifest.commitment() != header.content_root()
        || header
            .claim_registry_outstanding()
            .is_none_or(|amount| amount > entry.allocation.business_ckb)
    {
        return bad();
    }
    Ok(())
}

pub(super) fn check_vault(
    index: usize,
    source: Source,
    header: &FactoryMultiAssetStateHeader,
    type_hash: &[u8],
    manifest: &MultiAssetVaultManifest,
) -> Result<()> {
    valid_header(header, manifest)?;
    let entry = manifest.entry(0)?;
    let lock = load_cell_lock(index, source).map_err(encoding)?;
    crate::multi_asset::require_immutable_authority_script(lock.as_slice())?;
    let args = lock.args().raw_data();
    if args.len() != 97
        || args[96] != PORTABLE_VAULT_MARKER
        || &args[..32] != header.factory_id()
        || &args[32..64] != type_hash
        || Some(&args[64..96]) != header.economic_root()
        || load_cell_lock_hash(index, source).map_err(encoding)? != entry.lock_hash
        || load_cell_type_hash(index, source)
            .map_err(encoding)?
            .is_some()
        || !load_cell_data(index, source).map_err(encoding)?.is_empty()
        || load_cell_capacity(index, source).map_err(encoding)? != entry.allocation.capacity()?
        || load_cell_capacity(index, source).map_err(encoding)?
            < load_cell_occupied_capacity(index, source).map_err(encoding)?
    {
        return bad();
    }
    Ok(())
}

fn check_bound_vault(
    index: usize,
    old: &FactoryMultiAssetStateHeader,
    type_hash: &[u8],
    manifest: &MultiAssetVaultManifest,
) -> Result<()> {
    check_vault(index, Source::Input, old, type_hash, manifest)?;
    let point = load_input_out_point(index, Source::Input).map_err(encoding)?;
    if old.outpoint_root()
        != multi_asset_outpoint_set_commitment(old.content_root(), 1, point.as_slice())?
    {
        return Err(ScriptError::VaultOutPointMismatch);
    }
    Ok(())
}

fn preserve_state_carrier(index: usize, type_hash: &[u8]) -> Result<()> {
    let lock = load_cell_lock(index, Source::Input).map_err(encoding)?;
    crate::multi_asset::require_immutable_authority_script(lock.as_slice())?;
    if actual_state_index(Source::Input, type_hash)? != index
        || actual_state_index(Source::Output, type_hash)? != index
        || u64::from(load_input(index, Source::Input).map_err(encoding)?.since()) != 0
        || load_cell_lock_hash(index, Source::Input).map_err(encoding)?
            != load_cell_lock_hash(index, Source::Output).map_err(encoding)?
        || load_cell_capacity(index, Source::Input).map_err(encoding)?
            != load_cell_capacity(index, Source::Output).map_err(encoding)?
    {
        return bad();
    }
    check_state_lock(index, Source::Input, type_hash)?;
    check_state_lock(index, Source::Output, type_hash)
}

fn check_fee(input: usize, output: usize) -> Result<()> {
    for (index, source) in [(input, Source::Input), (output, Source::Output)] {
        if load_cell_type_hash(index, source)
            .map_err(encoding)?
            .is_some()
            || !load_cell_data(index, source).map_err(encoding)?.is_empty()
        {
            return bad();
        }
    }
    if u64::from(load_input(input, Source::Input).map_err(encoding)?.since()) != 0
        || load_cell_lock_hash(input, Source::Input).map_err(encoding)?
            != load_cell_lock_hash(output, Source::Output).map_err(encoding)?
        || load_cell_capacity(input, Source::Input).map_err(encoding)?
            <= load_cell_capacity(output, Source::Output).map_err(encoding)?
        || load_cell_capacity(output, Source::Output).map_err(encoding)?
            < load_cell_occupied_capacity(output, Source::Output).map_err(encoding)?
    {
        return bad();
    }
    Ok(())
}

fn header_at(index: usize, source: Source) -> Result<Vec<u8>> {
    load_cell_data(index, source).map_err(encoding)
}

fn ensure_zero_since(index: usize) -> Result<()> {
    if u64::from(load_input(index, Source::Input).map_err(encoding)?.since()) != 0 {
        return bad();
    }
    Ok(())
}

fn renewal(
    raw: &[u8],
    tx: &ckb_std::ckb_types::packed::Transaction,
    type_hash: &[u8],
) -> Result<()> {
    if raw.len() <= 8 + PORTABLE_MANIFEST_LEN
        || tx.raw().inputs().len() != 3
        || tx.raw().outputs().len() != 3
    {
        return bad();
    }
    check_fee(2, 2)?;
    ensure_zero_since(1)?;
    preserve_state_carrier(0, type_hash)?;
    let before = header_at(0, Source::Input)?;
    let after = header_at(0, Source::Output)?;
    let old = FactoryMultiAssetStateHeader::parse(&before)?;
    let new = FactoryMultiAssetStateHeader::parse(&after)?;
    let end = 8 + PORTABLE_MANIFEST_LEN;
    let manifest = MultiAssetVaultManifest::parse(&raw[8..end])?;
    check_bound_vault(1, &old, type_hash, &manifest)?;
    check_vault(1, Source::Output, &new, type_hash, &manifest)?;
    let mut expected = before.clone();
    expected[270..302].fill(0);
    if expected != after {
        return bad();
    }
    let auth = FactorySignatureWitness::parse(&raw[end..])?;
    if auth.participants_commitment().as_slice() != old.participants_commitment() {
        return bad();
    }
    crate::verify_factory_signatures_for_digest(
        &portable_renewal_digest(&load_tx_hash().map_err(encoding)?, &raw[8..end]),
        &auth,
    )
}

fn reserve_exit(
    raw: &[u8],
    tx: &ckb_std::ckb_types::packed::Transaction,
    type_hash: &[u8],
) -> Result<()> {
    let outputs = tx.raw().outputs().len();
    let registry_end = 8 + FACTORY_CLAIM_REGISTRY_BYTES_LEN;
    let manifest_end = registry_end + PORTABLE_MANIFEST_LEN;
    if tx.raw().inputs().len() != 3
        || !(2..=18).contains(&outputs)
        || raw.len() <= manifest_end
        || actual_state_index(Source::Input, type_hash)? != 0
    {
        return bad();
    }
    ensure_zero_since(0)?;
    ensure_zero_since(1)?;
    check_state_lock(0, Source::Input, type_hash)?;
    check_fee(2, outputs - 1)?;
    let data = header_at(0, Source::Input)?;
    let old = FactoryMultiAssetStateHeader::parse(&data)?;
    let registry = FactoryClaimRegistry::parse(&raw[8..registry_end])?;
    let manifest = MultiAssetVaultManifest::parse(&raw[registry_end..manifest_end])?;
    check_bound_vault(1, &old, type_hash, &manifest)?;
    let backing = manifest.entry(0)?.allocation;
    if registry.aggregate()? != 0
        || backing.business_ckb != 0
        || old.claim_registry_root() != Some(registry.commitment().as_slice())
        || old.claim_registry_count() != Some(registry.count())
        || old.claim_registry_outstanding() != Some(0)
    {
        return bad();
    }
    let mut total = 0u64;
    for index in 0..outputs - 1 {
        let capacity = load_cell_capacity(index, Source::Output).map_err(encoding)?;
        if load_cell_type_hash(index, Source::Output)
            .map_err(encoding)?
            .is_some()
            || !load_cell_data(index, Source::Output)
                .map_err(encoding)?
                .is_empty()
            || capacity < load_cell_occupied_capacity(index, Source::Output).map_err(encoding)?
        {
            return bad();
        }
        total = total
            .checked_add(capacity)
            .ok_or(ScriptError::MultiAssetCapacityMismatch)?;
    }
    if backing
        .reserve
        .checked_add(load_cell_capacity(0, Source::Input).map_err(encoding)?)
        != Some(total)
    {
        return bad();
    }
    let auth = FactorySignatureWitness::parse(&raw[manifest_end..])?;
    if auth.participants_commitment().as_slice() != old.participants_commitment() {
        return bad();
    }
    crate::verify_factory_signatures_for_digest(
        &portable_reserve_exit_digest(&load_tx_hash().map_err(encoding)?),
        &auth,
    )
}

struct Leg<'a> {
    sender: &'a [u8],
    recipient: &'a [u8],
}

fn partial_transfer(
    raw: &[u8],
    tx: &ckb_std::ckb_types::packed::Transaction,
    type_hash: &[u8; 32],
) -> Result<()> {
    if raw.len() != PORTABLE_PARTIAL_TRANSFER_WITNESS_LEN
        || tx.raw().inputs().len() != 2
        || tx.raw().outputs().len() != 2
    {
        return bad();
    }
    check_fee(1, 1)?;
    let (terms, signature) = raw.split_at(PORTABLE_PARTIAL_TRANSFER_TERMS_LEN);
    let source = header_at(0, Source::Input)?;
    let old = FactoryMultiAssetStateHeader::parse(&source)?;
    let leg = partial_leg(0, type_hash, &old, &terms[8..], tx)?;
    let digest = portable_partial_transfer_digest(type_hash, &old, terms);
    verify_exchange_owner_signature(leg.sender, signature, &digest)
}

fn partial_leg<'a>(
    index: usize,
    type_hash: &[u8],
    old: &FactoryMultiAssetStateHeader,
    terms: &'a [u8],
    tx: &ckb_std::ckb_types::packed::Transaction,
) -> Result<Leg<'a>> {
    const REG: usize = FACTORY_CLAIM_REGISTRY_BYTES_LEN;
    const START: usize = 2;
    let sender_index = usize::from(terms[0]);
    let recipient_index = usize::from(terms[1]);
    let before = FactoryClaimRegistry::parse(&terms[START..START + REG])?;
    let after = FactoryClaimRegistry::parse(&terms[START + REG..START + 2 * REG])?;
    let manifest = MultiAssetVaultManifest::parse(&terms[START + 2 * REG..])?;
    if old.claim_registry_root() != Some(before.commitment().as_slice())
        || old.claim_registry_count() != Some(before.count())
        || old.claim_registry_outstanding() != Some(before.aggregate()?)
        || after.count() != before.count() + 1
        || after.aggregate()? != before.aggregate()?
    {
        return bad();
    }
    let sender = before.record(sender_index)?;
    let recipient = after.record(recipient_index)?;
    let quantity = read_u64(recipient, 97);
    if read_u64(recipient, 105) != 0 || sender[64..97] == recipient[64..97] || before.count() == 0 {
        return bad();
    }
    VerifyingKey::from_sec1_bytes(&recipient[64..97])
        .map_err(|_| ScriptError::ParticipantWitnessEncoding)?;
    let retained = read_u64(sender, 97)
        .checked_sub(quantity)
        .filter(|amount| *amount > read_u64(sender, 105))
        .ok_or(ScriptError::FactoryMultiAssetPartitionMismatch)?;
    for index in 0..before.count() {
        let prior = before.record(index)?;
        if prior[..32] == recipient[..32] {
            return bad();
        }
        let next = after.record(index + usize::from(index >= recipient_index))?;
        if index == sender_index {
            if prior[..97] != next[..97]
                || prior[105..] != next[105..]
                || read_u64(next, 97) != retained
            {
                return bad();
            }
        } else if prior != next {
            return bad();
        }
    }
    verify_state_only_registry(index, type_hash, old, &manifest, &after, tx)?;
    Ok(Leg { sender, recipient })
}

fn verify_state_only_registry(
    index: usize,
    type_hash: &[u8],
    old: &FactoryMultiAssetStateHeader,
    manifest: &MultiAssetVaultManifest,
    after: &FactoryClaimRegistry,
    tx: &ckb_std::ckb_types::packed::Transaction,
) -> Result<()> {
    preserve_state_carrier(index, type_hash)?;
    no_vault_inputs(manifest)?;
    let dep = tx
        .raw()
        .cell_deps()
        .get(index)
        .ok_or(ScriptError::VaultOutPointMismatch)?;
    if dep.dep_type().as_slice() != [0]
        || old.outpoint_root()
            != multi_asset_outpoint_set_commitment(
                old.content_root(),
                1,
                dep.out_point().as_slice(),
            )?
    {
        return Err(ScriptError::VaultOutPointMismatch);
    }
    check_vault(index, Source::CellDep, old, type_hash, manifest)?;
    let mut fields = old.fields();
    fields.update_number = fields
        .update_number
        .checked_add(1)
        .ok_or(ScriptError::NonMonotonicStateNumber)?;
    let expected = fields.encode_with_claim_registry(
        &hash32(old.economic_root().ok_or(ScriptError::FactoryIdMismatch)?),
        &after.commitment(),
        after.aggregate()?,
        after.count() as u8,
    )?;
    if header_at(index, Source::Output)? != expected {
        return bad();
    }
    Ok(())
}

fn rights_exchange_leg<'a>(
    index: usize,
    type_hash: &[u8],
    old: &FactoryMultiAssetStateHeader,
    terms: &'a [u8],
    tx: &ckb_std::ckb_types::packed::Transaction,
) -> Result<Leg<'a>> {
    const REG: usize = FACTORY_CLAIM_REGISTRY_BYTES_LEN;
    const MAN: usize = PORTABLE_MANIFEST_LEN;
    let start = 8 + index * (2 * REG + 2 * MAN);
    let before = FactoryClaimRegistry::parse(&terms[start..start + REG])?;
    let after = FactoryClaimRegistry::parse(&terms[start + REG..start + 2 * REG])?;
    let manifest_bytes = &terms[start + 2 * REG..start + 2 * REG + MAN];
    let manifest = MultiAssetVaultManifest::parse(manifest_bytes)?;
    if manifest_bytes != &terms[start + 2 * REG + MAN..start + 2 * REG + 2 * MAN]
        || old.claim_registry_root() != Some(before.commitment().as_slice())
        || old.claim_registry_count() != Some(before.count())
        || old.claim_registry_outstanding() != Some(before.aggregate()?)
    {
        return bad();
    }
    let [(_, sender, recipient)] = exchange_changed_records(&before, &after, false)?
        .try_into()
        .map_err(|_| ScriptError::FactoryMultiAssetPartitionMismatch)?;
    if read_u64(sender, 105) != 0 {
        return bad();
    }
    verify_state_only_registry(index, type_hash, old, &manifest, &after, tx)?;
    Ok(Leg { sender, recipient })
}

fn payout_leg<'a>(
    index: usize,
    type_hash: &[u8],
    old: &FactoryMultiAssetStateHeader,
    terms: &'a [u8],
) -> Result<Leg<'a>> {
    const REG: usize = FACTORY_CLAIM_REGISTRY_BYTES_LEN;
    const MAN: usize = PORTABLE_MANIFEST_LEN;
    let start = 8 + index * (2 * REG + 2 * MAN);
    let old_registry = FactoryClaimRegistry::parse(&terms[start..start + REG])?;
    let new_registry = FactoryClaimRegistry::parse(&terms[start + REG..start + 2 * REG])?;
    let manifest = MultiAssetVaultManifest::parse(&terms[start + 2 * REG..start + 2 * REG + MAN])?;
    let residual =
        MultiAssetVaultManifest::parse(&terms[start + 2 * REG + MAN..start + 2 * REG + 2 * MAN])?;
    preserve_state_carrier(index, type_hash)?;
    ensure_zero_since(index + 2)?;
    check_bound_vault(index + 2, old, type_hash, &manifest)?;
    if old.claim_registry_root() != Some(old_registry.commitment().as_slice())
        || old.claim_registry_count() != Some(old_registry.count())
        || old.claim_registry_outstanding() != Some(old_registry.aggregate()?)
        || old_registry.count() != new_registry.count()
    {
        return bad();
    }
    let mut change = None;
    for i in 0..old_registry.count() {
        let before = old_registry.record(i)?;
        let after = new_registry.record(i)?;
        if before != after && change.replace((before, after)).is_some() {
            return bad();
        }
    }
    let (sender, recipient) = change.ok_or(ScriptError::FactoryMultiAssetPartitionMismatch)?;
    let amount = read_u64(sender, 97);
    if sender[..32] != recipient[..32]
        || sender[32..64] == recipient[32..64]
        || sender[64..97] == recipient[64..97]
        || read_u64(sender, 105) != 0
        || read_u64(recipient, 97) != amount
        || read_u64(recipient, 105) != amount
        || old_registry.aggregate()?.checked_sub(amount) != Some(new_registry.aggregate()?)
    {
        return bad();
    }
    let entry = manifest.entry(0)?;
    let remaining = residual.entry(0)?;
    if entry.lock_hash != remaining.lock_hash
        || entry.allocation.reserve != remaining.allocation.reserve
        || entry.allocation.business_ckb.checked_sub(amount)
            != Some(remaining.allocation.business_ckb)
    {
        return bad();
    }
    let mut expected = old.fields();
    expected.update_number = expected
        .update_number
        .checked_add(1)
        .ok_or(ScriptError::NonMonotonicStateNumber)?;
    expected.content_root = residual.commitment();
    expected.outpoint_root = [0; 32];
    let data = header_at(index, Source::Output)?;
    let new = FactoryMultiAssetStateHeader::parse(&data)?;
    if data
        != expected.encode_with_claim_registry(
            &hash32(old.economic_root().ok_or(ScriptError::FactoryIdMismatch)?),
            &new_registry.commitment(),
            new_registry.aggregate()?,
            new_registry.count() as u8,
        )?
    {
        return bad();
    }
    check_vault(index + 2, Source::Output, &new, type_hash, &residual)?;
    let payout = index + 4;
    if load_cell_lock_hash(payout, Source::Output)
        .map_err(encoding)?
        .as_slice()
        != &recipient[32..64]
        || load_cell_type_hash(payout, Source::Output)
            .map_err(encoding)?
            .is_some()
        || !load_cell_data(payout, Source::Output)
            .map_err(encoding)?
            .is_empty()
        || load_cell_capacity(payout, Source::Output).map_err(encoding)? != amount
        || load_cell_occupied_capacity(payout, Source::Output).map_err(encoding)? > amount
    {
        return bad();
    }
    Ok(Leg { sender, recipient })
}

pub(super) fn verify_operation(
    raw: &[u8],
    script: &Script,
    tx: &ckb_std::ckb_types::packed::Transaction,
) -> Result<()> {
    if raw.starts_with(PORTABLE_RESERVE_EXIT_MAGIC) {
        return reserve_exit(raw, tx, &load_script_hash().map_err(encoding)?);
    }
    if raw.starts_with(PORTABLE_RENEWAL_MAGIC) {
        return renewal(raw, tx, &load_script_hash().map_err(encoding)?);
    }
    if raw.starts_with(PORTABLE_PARTIAL_TRANSFER_MAGIC) {
        return partial_transfer(raw, tx, &load_script_hash().map_err(encoding)?);
    }
    let partial = raw.starts_with(PORTABLE_PARTIAL_EXCHANGE_MAGIC);
    let exchange = raw.starts_with(PORTABLE_RIGHTS_EXCHANGE_MAGIC);
    let (inputs, outputs, terms_len, frame_len) = if partial {
        (
            3,
            3,
            PORTABLE_PARTIAL_EXCHANGE_TERMS_LEN,
            PORTABLE_PARTIAL_EXCHANGE_WITNESS_LEN,
        )
    } else if exchange {
        (3, 3, PORTABLE_PAYOUT_TERMS_LEN, PORTABLE_PAYOUT_WITNESS_LEN)
    } else if raw.starts_with(PORTABLE_PAYOUT_MAGIC) {
        (5, 7, PORTABLE_PAYOUT_TERMS_LEN, PORTABLE_PAYOUT_WITNESS_LEN)
    } else {
        return bad();
    };
    if raw.len() != frame_len
        || tx.raw().inputs().len() != inputs
        || tx.raw().outputs().len() != outputs
    {
        return bad();
    }
    check_fee(inputs - 1, outputs - 1)?;
    let state = |index| {
        load_cell_type(index, Source::Input)
            .map_err(encoding)?
            .ok_or(ScriptError::StateCellMissing)
    };
    let a = state(0)?;
    let b = state(1)?;
    if a == b
        || (script != &a && script != &b)
        || a.code_hash() != b.code_hash()
        || a.hash_type() != b.hash_type()
    {
        return bad();
    }
    let a_args = a.args().raw_data();
    let b_args = b.args().raw_data();
    let pa = FactoryTypeProfile::parse(&a_args)?;
    let pb = FactoryTypeProfile::parse(&b_args)?;
    if !pa.portable_payout || !pb.portable_payout {
        return bad();
    }
    let a_data = header_at(0, Source::Input)?;
    let b_data = header_at(1, Source::Input)?;
    let ha = FactoryMultiAssetStateHeader::parse(&a_data)?;
    let hb = FactoryMultiAssetStateHeader::parse(&b_data)?;
    pa.validate_header(&ha)?;
    pb.validate_header(&hb)?;
    let a_type = blake2b256(&[a.as_slice()]);
    let b_type = blake2b256(&[b.as_slice()]);
    let (terms, signatures) = raw.split_at(terms_len);
    let (leg_a, leg_b) = if partial {
        let (leg_a, leg_b) = terms[8..].split_at(PORTABLE_PARTIAL_LEG_LEN);
        (
            partial_leg(0, &a_type, &ha, leg_a, tx)?,
            partial_leg(1, &b_type, &hb, leg_b, tx)?,
        )
    } else if exchange {
        (
            rights_exchange_leg(0, &a_type, &ha, terms, tx)?,
            rights_exchange_leg(1, &b_type, &hb, terms, tx)?,
        )
    } else {
        (
            payout_leg(0, &a_type, &ha, terms)?,
            payout_leg(1, &b_type, &hb, terms)?,
        )
    };
    if ha.chain_id() != hb.chain_id()
        || leg_a.sender[32..97] != leg_b.recipient[32..97]
        || leg_b.sender[32..97] != leg_a.recipient[32..97]
    {
        return bad();
    }
    let digest = if partial {
        portable_partial_exchange_digest(&[a_type, b_type], [&ha, &hb], terms)
    } else {
        portable_payout_digest(&a_type, &ha, &b_type, &hb, terms)
    };
    verify_exchange_owner_signature(leg_a.sender, &signatures[..64], &digest)?;
    verify_exchange_owner_signature(leg_b.sender, &signatures[64..], &digest)
}

pub(super) fn verify_recovery(raw: &[u8], type_hash: &[u8]) -> Result<()> {
    let claim = FactoryClaimRegistryRecoveryWitness::parse(raw)?;
    preserve_state_carrier(0, type_hash)?;
    ensure_zero_since(1)?;
    let before = header_at(0, Source::Input)?;
    let after = header_at(0, Source::Output)?;
    let old = FactoryMultiAssetStateHeader::parse(&before)?;
    let new = FactoryMultiAssetStateHeader::parse(&after)?;
    check_bound_vault(1, &old, type_hash, &claim.old_manifest())?;
    check_vault(1, Source::Output, &new, type_hash, &claim.new_manifest())
}

pub fn validate_portable_vault_gate(args: &[u8]) -> Result<()> {
    if args.len() != 97 || args[96] != PORTABLE_VAULT_MARKER {
        return bad();
    }
    let type_hash = &args[32..64];
    let state = actual_state_index(Source::Input, type_hash)?;
    let ty = load_cell_type(state, Source::Input)
        .map_err(encoding)?
        .ok_or(ScriptError::StateCellMissing)?;
    if !FactoryTypeProfile::parse(&ty.args().raw_data())?.portable_payout {
        return bad();
    }
    let witness = load_witness_args(0, Source::Input).map_err(encoding)?;
    let frame = witness.output_type().to_opt().map(|raw| raw.raw_data());
    let exit = frame
        .as_deref()
        .is_some_and(|raw| raw.starts_with(PORTABLE_RESERVE_EXIT_MAGIC));
    if !exit && actual_state_index(Source::Output, type_hash)? != state {
        return bad();
    }
    for source in [Source::Input, Source::Output]
        .into_iter()
        .take(if exit { 1 } else { 2 })
    {
        let data = header_at(state, source)?;
        let header = FactoryMultiAssetStateHeader::parse(&data)?;
        if header.factory_id() != &args[..32] || header.economic_root() != Some(&args[64..96]) {
            return bad();
        }
    }
    let vault = if frame
        .as_deref()
        .is_some_and(|raw| raw.starts_with(PORTABLE_PAYOUT_MAGIC))
    {
        if state > 1 {
            return bad();
        }
        state + 2
    } else {
        if state != 0 {
            return bad();
        }
        1
    };
    if load_input_out_point(0, Source::GroupInput).map_err(encoding)?
        != load_input_out_point(vault, Source::Input).map_err(encoding)?
        || !matches!(
            load_input_out_point(1, Source::GroupInput),
            Err(SysError::IndexOutOfBound)
        )
        || (!exit
            && load_cell_lock_hash(vault, Source::Output).map_err(encoding)?
                != load_script_hash().map_err(encoding)?)
    {
        return bad();
    }
    Ok(())
}
