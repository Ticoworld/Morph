use super::*;
use morph_core::{
    ExperimentalClaim, ExperimentalOwnershipLedger, FactoryMultiAssetChild,
    FactoryMultiAssetMaterialisation, FactoryParticipantSignature,
    encode_factory_all_participant_signatures, encode_factory_materialisation_public_witness,
    encode_factory_multi_asset_state_witness,
};
use morph_script_common::factory_multi_asset as factory;

#[path = "factory_preauthorized_completion.rs"]
mod preauthorized_completion;
#[path = "factory_portable_payout.rs"]
mod portable_payout;
#[path = "factory_succession.rs"]
mod succession;

fn factory_auth(digest: &[u8; 32], n: u8) -> Vec<FactoryParticipantSignature> {
    (1..=n)
        .map(|seed| {
            let key = signing_key(seed);
            FactoryParticipantSignature {
                participant: [seed; 32],
                pubkey_sec1: pubkey(&key).to_vec(),
                signature: signature(&key, digest).to_vec(),
            }
        })
        .collect()
}

fn factory_auth_at(digest: &[u8; 32], n: u8, first: u8) -> Vec<FactoryParticipantSignature> {
    (0..n)
        .map(|offset| {
            let seed = first + offset;
            let key = signing_key(seed);
            FactoryParticipantSignature {
                participant: [seed; 32],
                pubkey_sec1: pubkey(&key).to_vec(),
                signature: signature(&key, digest).to_vec(),
            }
        })
        .collect()
}
fn members(n: u8) -> [u8; 32] {
    members_at(n, 1)
}
fn members_at(n: u8, first: u8) -> [u8; 32] {
    let auth = factory_auth_at(&[1; 32], n, first);
    morph_script_common::FactorySignatureWitness::parse(
        &encode_factory_all_participant_signatures(&auth).unwrap(),
    )
    .unwrap()
    .participants_commitment()
}

fn claim_registry_record(
    id: [u8; 32],
    lock_hash: [u8; 32],
    key: &SigningKey,
    amount: u64,
    settled: u64,
) -> [u8; factory::FACTORY_CLAIM_REGISTRY_RECORD_LEN] {
    let mut record = [0; factory::FACTORY_CLAIM_REGISTRY_RECORD_LEN];
    record[..32].copy_from_slice(&id);
    record[32..64].copy_from_slice(&lock_hash);
    record[64..97].copy_from_slice(&pubkey(key));
    record[97..105].copy_from_slice(&amount.to_le_bytes());
    record[105..113].copy_from_slice(&settled.to_le_bytes());
    record
}

fn claim_registry_fixture(
    locks: [[u8; 32]; 3],
    keys: [&SigningKey; 3],
    settled: [u64; 3],
) -> Vec<u8> {
    let records = [
        claim_registry_record([0x11; 32], locks[0], keys[0], 10_000_000_000, settled[0]),
        claim_registry_record([0x22; 32], locks[1], keys[1], 15_000_000_000, settled[1]),
        claim_registry_record([0x33; 32], locks[2], keys[2], 25_000_000_000, settled[2]),
    ];
    factory::encode_claim_registry(&records).unwrap()
}

fn claim_registry_two(
    first_id: [u8; 32],
    first_lock: [u8; 32],
    first_key: &SigningKey,
    first_amount: u64,
    second_id: [u8; 32],
    second_lock: [u8; 32],
    second_key: &SigningKey,
    second_amount: u64,
) -> Vec<u8> {
    factory::encode_claim_registry(&[
        claim_registry_record(first_id, first_lock, first_key, first_amount, 0),
        claim_registry_record(second_id, second_lock, second_key, second_amount, 0),
    ])
    .unwrap()
}

fn claim_registry_two_settled(
    first_id: [u8; 32],
    first_lock: [u8; 32],
    first_key: &SigningKey,
    first_amount: u64,
    first_settled: u64,
    second_id: [u8; 32],
    second_lock: [u8; 32],
    second_key: &SigningKey,
    second_amount: u64,
    second_settled: u64,
) -> Vec<u8> {
    let first = claim_registry_record(first_id, first_lock, first_key, first_amount, first_settled);
    let second = claim_registry_record(
        second_id,
        second_lock,
        second_key,
        second_amount,
        second_settled,
    );
    factory::encode_claim_registry(&[first, second]).unwrap()
}

fn economic_policy_terms(
    transfer_domain: [u8; 32],
    nonce: u64,
    max_amount: u64,
) -> [u8; factory::FACTORY_ECONOMIC_POLICY_TERMS_LEN] {
    let mut terms = [0; factory::FACTORY_ECONOMIC_POLICY_TERMS_LEN];
    terms[..8].copy_from_slice(factory::FACTORY_ECONOMIC_POLICY_TERMS_MAGIC);
    terms[8..10].copy_from_slice(&1u16.to_le_bytes());
    terms[10..12].copy_from_slice(&1u16.to_le_bytes());
    terms[12..20].copy_from_slice(&nonce.to_le_bytes());
    terms[20..52].copy_from_slice(&transfer_domain);
    terms[52..60].copy_from_slice(&max_amount.to_le_bytes());
    terms
}

fn economic_policy_commitment(
    terms: &[u8; factory::FACTORY_ECONOMIC_POLICY_TERMS_LEN],
) -> [u8; 32] {
    blake2b256(&[factory::FACTORY_ECONOMIC_POLICY_DOMAIN, terms])
}
fn fs_witness(
    kind: u16,
    manifest: &MultiAssetManifest,
    points: &[MultiAssetOutPoint],
    auth: &[FactoryParticipantSignature],
) -> Bytes {
    WitnessArgs::new_builder()
        .input_type(
            Some(Bytes::from(
                encode_factory_multi_asset_state_witness(kind, manifest, points, auth).unwrap(),
            ))
            .pack(),
        )
        .build()
        .as_bytes()
}
fn state_cell(capacity: u64, lock: &Script, ty: &Script) -> CellOutput {
    CellOutput::new_builder()
        .capacity(capacity)
        .lock(lock.clone())
        .type_(Some(ty.clone()).pack())
        .build()
}
fn manifest_outputs(
    mut tx: TransactionBuilder,
    manifest: &MultiAssetManifest,
    lock: &Script,
    types: &[Option<Script>],
) -> TransactionBuilder {
    for (vault, ty) in manifest.vaults.iter().zip(types) {
        tx = tx
            .output(
                CellOutput::new_builder()
                    .capacity(vault.value.capacity().unwrap())
                    .lock(lock.clone())
                    .type_(ty.clone().pack())
                    .build(),
            )
            .output_data(
                if ty.is_some() {
                    xudt_amount_data(vault.value.amount)
                } else {
                    Bytes::new()
                }
                .pack(),
            );
    }
    tx
}
struct FactoryFixture {
    template: Fixture,
    factory_type: Script,
    factory_state_lock: Script,
    factory_vault_lock: Script,
    header: factory::FactoryMultiAssetHeaderFields,
    root: TransactionView,
    active: TransactionView,
    materialisation: TransactionView,
    plan: FactoryMultiAssetMaterialisation,
    n: u8,
    roster_first: u8,
}
fn build_factory_profile(
    typed: usize,
    plain: bool,
    child_count: usize,
    retain: bool,
    n: u8,
    maximum_scripts: bool,
) -> FactoryFixture {
    build_factory_profile_with_delay(typed, plain, child_count, retain, n, maximum_scripts, None)
}

fn build_factory_profile_with_delay(
    typed: usize,
    plain: bool,
    child_count: usize,
    retain: bool,
    n: u8,
    maximum_scripts: bool,
    dispute_since: Option<u64>,
) -> FactoryFixture {
    build_factory_profile_with_delay_and_claim(
        typed,
        plain,
        child_count,
        retain,
        n,
        maximum_scripts,
        dispute_since,
        None,
        None,
        None,
        None,
        None,
        false,
        1,
    )
}

fn build_factory_profile_with_claim_root(
    typed: usize,
    plain: bool,
    child_count: usize,
    retain: bool,
    n: u8,
    maximum_scripts: bool,
    economic_root: [u8; 32],
) -> FactoryFixture {
    build_factory_profile_with_delay_and_claim(
        typed,
        plain,
        child_count,
        retain,
        n,
        maximum_scripts,
        None,
        Some(economic_root),
        None,
        None,
        None,
        None,
        false,
        1,
    )
}

fn build_factory_profile_with_ownership_root(
    typed: usize,
    plain: bool,
    child_count: usize,
    retain: bool,
    n: u8,
    maximum_scripts: bool,
    economic_root: [u8; 32],
    ownership_root: [u8; 32],
) -> FactoryFixture {
    build_factory_profile_with_delay_and_claim(
        typed,
        plain,
        child_count,
        retain,
        n,
        maximum_scripts,
        None,
        Some(economic_root),
        Some(ownership_root),
        None,
        None,
        None,
        false,
        1,
    )
}

fn build_factory_profile_with_claim_registry(
    typed: usize,
    plain: bool,
    child_count: usize,
    retain: bool,
    n: u8,
    maximum_scripts: bool,
    economic_root: [u8; 32],
    registry: Vec<u8>,
    outstanding: u64,
    count: u8,
) -> FactoryFixture {
    build_factory_profile_with_claim_registry_at(
        typed,
        plain,
        child_count,
        retain,
        n,
        maximum_scripts,
        economic_root,
        registry,
        outstanding,
        count,
        1,
    )
}

fn build_factory_profile_with_claim_registry_at(
    typed: usize,
    plain: bool,
    child_count: usize,
    retain: bool,
    n: u8,
    maximum_scripts: bool,
    economic_root: [u8; 32],
    registry: Vec<u8>,
    outstanding: u64,
    count: u8,
    roster_first: u8,
) -> FactoryFixture {
    build_factory_profile_with_delay_and_claim(
        typed,
        plain,
        child_count,
        retain,
        n,
        maximum_scripts,
        None,
        Some(economic_root),
        None,
        Some((registry, outstanding, count)),
        None,
        None,
        false,
        roster_first,
    )
}

fn build_factory_profile_with_claim_registry_policy_at(
    typed: usize,
    plain: bool,
    child_count: usize,
    retain: bool,
    n: u8,
    maximum_scripts: bool,
    economic_root: [u8; 32],
    registry: Vec<u8>,
    outstanding: u64,
    count: u8,
    policy_commitment: [u8; 32],
    roster_first: u8,
) -> FactoryFixture {
    build_factory_profile_with_delay_and_claim(
        typed,
        plain,
        child_count,
        retain,
        n,
        maximum_scripts,
        None,
        Some(economic_root),
        None,
        Some((registry, outstanding, count)),
        Some(policy_commitment),
        None,
        false,
        roster_first,
    )
}

fn build_factory_profile_with_claim_registry_economic_dispute_at(
    typed: usize,
    plain: bool,
    child_count: usize,
    retain: bool,
    n: u8,
    maximum_scripts: bool,
    dispute_since: u64,
    economic_root: [u8; 32],
    registry: Vec<u8>,
    outstanding: u64,
    count: u8,
    economic_owner_commitment: [u8; 32],
    roster_first: u8,
) -> FactoryFixture {
    build_factory_profile_with_delay_and_claim(
        typed,
        plain,
        child_count,
        retain,
        n,
        maximum_scripts,
        Some(dispute_since),
        Some(economic_root),
        None,
        Some((registry, outstanding, count)),
        None,
        Some(economic_owner_commitment),
        false,
        roster_first,
    )
}

fn recover_registry_claim(
    fixture: &mut FactoryFixture,
    state_source: &TransactionView,
    state_index: usize,
    vault_source: &TransactionView,
    vault_index: usize,
    economic_root: [u8; 32],
    registry_old: &[u8],
    registry_new: &[u8],
    manifest_old: &MultiAssetManifest,
    manifest_new: &MultiAssetManifest,
    beneficiary_index: u16,
    beneficiary: &Script,
    beneficiary_key: &SigningKey,
    amount: u64,
) -> TransactionView {
    build_registry_withdrawal(
        &mut fixture.template.context,
        &fixture.factory_vault_lock,
        (state_source, state_index),
        (vault_source, vault_index),
        economic_root,
        registry_old,
        registry_new,
        manifest_old,
        manifest_new,
        beneficiary_index,
        beneficiary,
        beneficiary_key,
        amount,
    )
}

fn build_registry_withdrawal(
    context: &mut Context,
    vault_lock: &Script,
    (state_source, state_index): (&TransactionView, usize),
    (vault_source, vault_index): (&TransactionView, usize),
    economic_root: [u8; 32],
    registry_old: &[u8],
    registry_new: &[u8],
    manifest_old: &MultiAssetManifest,
    manifest_new: &MultiAssetManifest,
    beneficiary_index: u16,
    beneficiary: &Script,
    beneficiary_key: &SigningKey,
    amount: u64,
) -> TransactionView {
    let old_data = state_source
        .outputs_data()
        .get(state_index)
        .unwrap()
        .raw_data();
    let old_header = factory::FactoryMultiAssetStateHeader::parse(&old_data).unwrap();
    let registry = factory::FactoryClaimRegistry::parse(registry_new).unwrap();
    let mut fields = old_header.fields();
    fields.update_number += 1;
    fields.content_root = manifest_new.commitment().unwrap();
    fields.outpoint_root = [0; 32];
    let new_state = fields
        .encode_with_claim_registry(
            &economic_root,
            &registry.commitment(),
            registry.aggregate().unwrap(),
            registry.count() as u8,
        )
        .unwrap();
    let unsigned = context.complete_tx(
        TransactionBuilder::default()
            .input(
                CellInput::new_builder()
                    .previous_output(point(state_source, state_index))
                    .build(),
            )
            .input(
                CellInput::new_builder()
                    .previous_output(point(vault_source, vault_index))
                    .build(),
            )
            .output(state_source.outputs().get(state_index).unwrap())
            .output_data(Bytes::from(new_state).pack())
            .output(
                CellOutput::new_builder()
                    .capacity(manifest_new.vaults[0].value.capacity().unwrap())
                    .lock(vault_lock.clone())
                    .build(),
            )
            .output_data(Bytes::new().pack())
            .output(
                CellOutput::new_builder()
                    .capacity(amount)
                    .lock(beneficiary.clone())
                    .build(),
            )
            .output_data(Bytes::new().pack())
            .build(),
    );
    let mut frame = vec![0; factory::FACTORY_CLAIM_REGISTRY_RECOVERY_LEN];
    frame[..8].copy_from_slice(factory::FACTORY_CLAIM_REGISTRY_RECOVERY_MAGIC);
    frame[8..10].copy_from_slice(&1u16.to_le_bytes());
    frame[12..14].copy_from_slice(&beneficiary_index.to_le_bytes());
    frame[14..46].copy_from_slice(beneficiary.calc_script_hash().as_slice());
    frame[46..79].copy_from_slice(&pubkey(beneficiary_key));
    frame[143..175].copy_from_slice(&economic_root);
    frame[175..183].copy_from_slice(&amount.to_le_bytes());
    frame[183..525].copy_from_slice(registry_old);
    frame[525..867].copy_from_slice(registry_new);
    frame[867..968].copy_from_slice(&manifest_old.encode().unwrap());
    frame[968..1069].copy_from_slice(&manifest_new.encode().unwrap());
    frame[79..143].copy_from_slice(&signature(beneficiary_key, &unsigned.hash().unpack()));
    unsigned
        .as_advanced_builder()
        .set_witnesses(vec![
            WitnessArgs::new_builder()
                .input_type(Some(Bytes::from(frame)).pack())
                .build()
                .as_bytes()
                .pack(),
        ])
        .build()
}

fn transfer_registry_claim(
    fixture: &mut FactoryFixture,
    state_source: &TransactionView,
    vault_source: &TransactionView,
    domain_source: &TransactionView,
    economic_root: [u8; 32],
    registry_old: &[u8],
    registry_new: &[u8],
    manifest: &MultiAssetManifest,
    beneficiary: &Script,
    beneficiary_key: &SigningKey,
    owner_key: &SigningKey,
    amount: u64,
) -> TransactionView {
    let old_data = state_source.outputs_data().get(0).unwrap().raw_data();
    let old_header = factory::FactoryMultiAssetStateHeader::parse(&old_data).unwrap();
    let registry = factory::FactoryClaimRegistry::parse(registry_new).unwrap();
    let mut fields = old_header.fields();
    fields.update_number += 1;
    fields.content_root = manifest.commitment().unwrap();
    fields.outpoint_root = [0; 32];
    let new_state = fields
        .encode_with_claim_registry(
            &economic_root,
            &registry.commitment(),
            registry.aggregate().unwrap(),
            registry.count() as u8,
        )
        .unwrap();
    let fee = fixture.template.context.create_cell(
        CellOutput::new_builder()
            .capacity(CELL_CAPACITY + 10_000)
            .lock(fixture.template.locks[0].clone())
            .build(),
        Bytes::new(),
    );
    let domain_new = [
        factory::FACTORY_ECONOMIC_DOMAIN_CELL_MAGIC.as_slice(),
        &economic_root,
        &factory::claim_registry_commitment(registry_new).unwrap(),
        &2u64.to_le_bytes(),
    ]
    .concat();
    let domain_old_point = point(domain_source, 3);
    let domain_old_output = domain_source.outputs().get(3).unwrap();
    let unsigned = fixture.template.context.complete_tx(
        TransactionBuilder::default()
            .input(CellInput::new_builder().previous_output(point(state_source, 0)).build())
            .input(CellInput::new_builder().previous_output(point(vault_source, 1)).build())
            .input(CellInput::new_builder().previous_output(domain_old_point).build())
            .input(CellInput::new_builder().previous_output(fee).build())
            .output(state_source.outputs().get(0).unwrap())
            .output_data(Bytes::from(new_state).pack())
            .output(vault_source.outputs().get(1).unwrap())
            .output_data(Bytes::new().pack())
            .output(domain_old_output)
            .output_data(Bytes::from(domain_new).pack())
            .output(CellOutput::new_builder().capacity(CELL_CAPACITY).lock(fixture.template.locks[0].clone()).build())
            .output_data(Bytes::new().pack())
            .build(),
    );
    let mut frame = vec![0; factory::FACTORY_CLAIM_REGISTRY_RECOVERY_LEN];
    frame[..8].copy_from_slice(factory::FACTORY_ECONOMIC_DOMAIN_TRANSFER_MAGIC);
    frame[8..10].copy_from_slice(&1u16.to_le_bytes());
    frame[12..14].copy_from_slice(&1u16.to_le_bytes());
    frame[14..46].copy_from_slice(beneficiary.calc_script_hash().as_slice());
    frame[46..79].copy_from_slice(&pubkey(beneficiary_key));
    frame[143..175].copy_from_slice(&economic_root);
    frame[175..183].copy_from_slice(&amount.to_le_bytes());
    frame[183..525].copy_from_slice(registry_old);
    frame[525..867].copy_from_slice(registry_new);
    frame[867..968].copy_from_slice(&manifest.encode().unwrap());
    frame[968..1069].copy_from_slice(&manifest.encode().unwrap());
    frame[79..143].copy_from_slice(&signature(owner_key, &unsigned.hash().unpack()));
    unsigned
        .as_advanced_builder()
        .set_witnesses(vec![
            WitnessArgs::new_builder()
                .input_type(Some(Bytes::from(frame)).pack())
                .build()
                .as_bytes()
                .pack(),
        ])
        .build()
}

fn activate_registry_factory(
    fixture: &mut FactoryFixture,
    recovery: &TransactionView,
    manifest: &MultiAssetManifest,
) -> TransactionView {
    let mut state_data = recovery.outputs_data().get(0).unwrap().raw_data().to_vec();
    let vault_point = MultiAssetOutPoint {
        tx_hash: recovery.hash().unpack(),
        index: 1,
    };
    state_data[270..302].copy_from_slice(
        &multi_asset_outpoint_commitment(manifest, &[vault_point.clone()]).unwrap(),
    );
    fixture.template.context.complete_tx(
        TransactionBuilder::default()
            .input(
                CellInput::new_builder()
                    .previous_output(point(recovery, 0))
                    .build(),
            )
            .output(recovery.outputs().get(0).unwrap())
            .output_data(Bytes::from(state_data).pack())
            .witness(fs_witness(
                factory::FACTORY_STATE_WITNESS_ACTIVATE,
                manifest,
                &[vault_point],
                &[],
            ))
            .cell_dep(CellDep::new_builder().out_point(point(recovery, 1)).build())
            .build(),
    )
}

fn governance_registry_factory(
    fixture: &mut FactoryFixture,
    source: &TransactionView,
    manifest: &MultiAssetManifest,
    registry: &[u8],
    economic_root: [u8; 32],
    roster_first: u8,
    state_root: [u8; 32],
    vault_point: MultiAssetOutPoint,
) -> TransactionView {
    let source_raw = source.outputs_data().get(0).unwrap().raw_data();
    let header = factory::FactoryMultiAssetStateHeader::parse(&source_raw).unwrap();
    let registry_view = factory::FactoryClaimRegistry::parse(registry).unwrap();
    let mut fields = header.fields();
    fields.update_number += 1;
    fields.state_root = state_root;
    let state_data = fields
        .encode_with_claim_registry(
            &economic_root,
            &registry_view.commitment(),
            registry_view.aggregate().unwrap(),
            registry_view.count() as u8,
        )
        .unwrap();
    let unsigned = fixture.template.context.complete_tx(
        TransactionBuilder::default()
            .input(
                CellInput::new_builder()
                    .previous_output(point(source, 0))
                    .build(),
            )
            .output(source.outputs().get(0).unwrap())
            .output_data(Bytes::from(state_data.clone()).pack())
            .witness(fs_witness(
                factory::FACTORY_STATE_WITNESS_UPDATE,
                manifest,
                &[vault_point.clone()],
                &factory_auth_at(
                    &factory::FactoryMultiAssetStateHeader::parse(&state_data)
                        .unwrap()
                        .signing_digest(),
                    3,
                    roster_first,
                ),
            ))
            .build(),
    );
    let digest = factory::FactoryMultiAssetStateHeader::parse(&state_data)
        .unwrap()
        .update_signing_digest(&unsigned.hash().unpack())
        .unwrap();
    unsigned
        .as_advanced_builder()
        .set_witnesses(vec![
            fs_witness(
                factory::FACTORY_STATE_WITNESS_UPDATE,
                manifest,
                &[vault_point],
                &factory_auth_at(&digest, 3, roster_first),
            )
            .pack(),
        ])
        .build()
}

fn build_factory_profile_with_delay_and_claim(
    typed: usize,
    plain: bool,
    child_count: usize,
    retain: bool,
    n: u8,
    maximum_scripts: bool,
    dispute_since: Option<u64>,
    economic_root: Option<[u8; 32]>,
    ownership_root: Option<[u8; 32]>,
    claim_registry: Option<(Vec<u8>, u64, u8)>,
    economic_policy: Option<[u8; 32]>,
    economic_owner_commitment: Option<[u8; 32]>,
    portable_payout: bool,
    roster_first: u8,
) -> FactoryFixture {
    let mut template = build_profile(typed, false, plain, maximum_scripts);
    if claim_registry.is_some() {
        let business = claim_registry.as_ref().unwrap().1;
        template.package.manifest.vaults[0].value.business_ckb = business;
        template.package.settlement.payouts[0].values[0].business_ckb = business / 2;
        template.package.settlement.payouts[0].values[1].business_ckb = business - business / 2;
        template
            .package
            .state
            .header
            .settlement_descriptor_commitment = template.package.settlement.commitment().unwrap();
    }
    if maximum_scripts {
        let mut types = (0..typed)
            .map(|i| {
                deploy_always_success_with_args(
                    &mut template.context,
                    Bytes::from(vec![100 + i as u8; 459]),
                )
            })
            .collect::<Vec<_>>();
        types.sort_by_key(Script::calc_script_hash);
        for (i, ty) in types.iter().enumerate() {
            let index = i + usize::from(plain);
            let id = VaultAsset::Xudt(ty.calc_script_hash().unpack());
            template.package.manifest.vaults[index].asset = id.clone();
            template.package.settlement.payouts[index].asset = id;
        }
        template.package.scripts.type_scripts = types
            .iter()
            .map(|ty| MultiAssetTypeScript {
                type_hash: ty.calc_script_hash().unpack(),
                script: ty.as_slice().to_vec(),
            })
            .collect();
        template.vault_types = if plain { vec![None] } else { vec![] };
        template.vault_types.extend(types.iter().cloned().map(Some));
        template.types = types;
        template.package.state.header.asset_registry_commitment =
            asset_registry_commitment(&template.package.manifest.registry().unwrap());
        template
            .package
            .state
            .header
            .settlement_descriptor_commitment = template.package.settlement.commitment().unwrap();
    }
    let wallet = template.locks[0].clone();
    let count = template.package.manifest.vaults.len();
    let scale = child_count as u64 + u64::from(retain);
    let root_wallet = template.context.create_cell(
        CellOutput::new_builder()
            .capacity(
                2 * CELL_CAPACITY
                    + if plain {
                        template.package.manifest.vaults[0]
                            .value
                            .capacity()
                            .unwrap()
                            * scale
                    } else {
                        0
                    }
                    + 10_000,
            )
            .lock(wallet.clone())
            .build(),
        Bytes::new(),
    );
    let first = CellInput::new_builder()
        .previous_output(root_wallet)
        .build();
    let id = derived_funding_anchor(&first, 0);
    let type_args = match dispute_since {
        None if portable_payout => factory::encode_factory_portable_payout_type_args(&id)
            .unwrap().to_vec(),
        Some(since) => factory::encode_factory_dispute_type_args(&id, since)
            .unwrap()
            .to_vec(),
        None => factory::encode_factory_multi_asset_type_args(&id)
            .unwrap()
            .to_vec(),
    };
    let factory_type = deploy_contract(&mut template.context, "morph-factory-type", type_args);
    let factory_state_lock = deploy_contract(
        &mut template.context,
        "morph-state-lock",
        factory_type.calc_script_hash().as_slice().to_vec(),
    );
    let mut args = id.to_vec();
    args.extend_from_slice(factory_type.calc_script_hash().as_slice());
    if let Some(root) = economic_root {
        args.extend_from_slice(&root);
    }
    if portable_payout {
        args.push(factory::PORTABLE_VAULT_MARKER);
    }
    let factory_vault_lock =
        deploy_contract(&mut template.context, "morph-factory-vault-lock", args);
    let mut source = template.package.manifest.clone();
    for vault in &mut source.vaults {
        vault.lock_hash = factory_vault_lock.calc_script_hash().unpack();
        vault.value.reserve *= scale;
        vault.value.business_ckb *= scale;
        vault.value.amount *= scale as u128;
    }
    let mut header = factory::FactoryMultiAssetHeaderFields {
        chain_id: [1; 32],
        factory_id: id,
        update_number: 0,
        state_root: [9; 32],
        participants_commitment: members_at(n, roster_first),
        access_manifest_root: [10; 32],
        non_interference_digest: economic_owner_commitment.unwrap_or([11; 32]),
        challenge_policy_commitment: economic_policy
            .or_else(|| dispute_since.map(factory::factory_dispute_policy_commitment))
            .unwrap_or([12; 32]),
        content_root: source.commitment().unwrap(),
        outpoint_root: [0; 32],
        vault_count: count as u16,
        phase: factory::FactoryPhase::Open,
    };
    let encode_header = |header: &factory::FactoryMultiAssetHeaderFields| match (
        economic_root,
        ownership_root,
        &claim_registry,
    ) {
        (Some(economic), None, Some((registry, outstanding, count))) => header
            .encode_with_claim_registry(
                &economic,
                &factory::claim_registry_commitment(registry).unwrap(),
                *outstanding,
                *count,
            )
            .unwrap(),
        (Some(economic), Some(ownership), None) => header
            .encode_with_ownership_root(&economic, &ownership)
            .unwrap(),
        (Some(economic), None, None) => header.encode_with_economic_root(&economic).unwrap(),
        (None, None, None) => header.encode().unwrap().to_vec(),
        _ => panic!("invalid Factory root profile"),
    };
    let mut root = TransactionBuilder::default()
        .input(first)
        .output(state_cell(
            CELL_CAPACITY,
            &factory_state_lock,
            &factory_type,
        ))
        .output_data(Bytes::from(encode_header(&header)).pack());
    for (vault, ty) in source.vaults.iter().zip(&template.vault_types) {
        if let Some(ty) = ty {
            let point = template.context.create_cell(
                CellOutput::new_builder()
                    .capacity(vault.value.capacity().unwrap())
                    .lock(wallet.clone())
                    .type_(Some(ty.clone()).pack())
                    .build(),
                xudt_amount_data(vault.value.amount),
            );
            root = root.input(CellInput::new_builder().previous_output(point).build());
        }
    }
    root = manifest_outputs(root, &source, &factory_vault_lock, &template.vault_types)
        .output(
            CellOutput::new_builder()
                .capacity(CELL_CAPACITY)
                .lock(wallet.clone())
                .build(),
        )
        .output_data(Bytes::new().pack());
    let root = template
        .context
        .complete_tx(root.witness(Bytes::new()).build());
    let digest = factory::FactoryMultiAssetStateHeader::parse(&encode_header(&header))
        .unwrap()
        .root_funding_signing_digest(&root.hash().unpack())
        .unwrap();
    let root = root
        .as_advanced_builder()
        .set_witnesses(vec![
            fs_witness(
                factory::FACTORY_STATE_WITNESS_ROOT,
                &source,
                &[],
                &factory_auth_at(&digest, n, roster_first),
            )
            .pack(),
        ])
        .build();
    materialise(&mut template.context, &root);
    let source_points = (0..count)
        .map(|i| MultiAssetOutPoint {
            tx_hash: root.hash().unpack(),
            index: i as u32 + 1,
        })
        .collect::<Vec<_>>();
    header.outpoint_root = multi_asset_outpoint_commitment(&source, &source_points).unwrap();
    let fee = template.context.create_cell(
        CellOutput::new_builder()
            .capacity(CELL_CAPACITY + 10_000)
            .lock(wallet.clone())
            .build(),
        Bytes::new(),
    );
    let mut active = TransactionBuilder::default()
        .input(
            CellInput::new_builder()
                .previous_output(point(&root, 0))
                .build(),
        )
        .input(CellInput::new_builder().previous_output(fee).build())
        .output(state_cell(
            CELL_CAPACITY,
            &factory_state_lock,
            &factory_type,
        ))
        .output_data(Bytes::from(encode_header(&header)).pack())
        .output(
            CellOutput::new_builder()
                .capacity(CELL_CAPACITY)
                .lock(wallet.clone())
                .build(),
        )
        .output_data(Bytes::new().pack());
    for i in 0..count {
        active = active.cell_dep(
            CellDep::new_builder()
                .out_point(point(&root, i + 1))
                .build(),
        );
    }
    let active = template.context.complete_tx(
        active
            .witness(fs_witness(
                factory::FACTORY_STATE_WITNESS_ACTIVATE,
                &source,
                &source_points,
                &[],
            ))
            .build(),
    );
    materialise(&mut template.context, &active);
    let old_state = point(&active, 0);
    let retained = if retain {
        let mut m = template.package.manifest.clone();
        for vault in &mut m.vaults {
            vault.lock_hash = factory_vault_lock.calc_script_hash().unpack();
        }
        Some(m)
    } else {
        None
    };
    let mut children = Vec::new();
    for i in 0..child_count {
        let state_index = (if retain { 1 + count } else { 1 }) + i * (count + 1);
        let mut package = template.package.clone();
        let first = CellInput::new_builder()
            .previous_output(old_state.clone())
            .build();
        let anchor = derived_funding_anchor(&first, state_index as u64);
        let mut child_args = anchor.to_vec();
        child_args.extend_from_slice(factory_type.calc_script_hash().as_slice());
        child_args.extend_from_slice(&template.since.to_le_bytes());
        let ty = deploy_contract(&mut template.context, "morph-state-type", child_args);
        let lock = deploy_contract(
            &mut template.context,
            "morph-state-lock",
            ty.calc_script_hash().as_slice().to_vec(),
        );
        let args = wire::encode_multi_asset_vault_args(
            &anchor,
            template.since,
            &ty.calc_script_hash().unpack(),
            &lock.calc_script_hash().unpack(),
        )
        .unwrap();
        let vault = deploy_contract(&mut template.context, "morph-vault-lock", args.to_vec());
        package.scripts.state_type = ty.as_slice().to_vec();
        package.scripts.state_lock = lock.as_slice().to_vec();
        package.scripts.vault_lock = vault.as_slice().to_vec();
        for entry in &mut package.manifest.vaults {
            entry.lock_hash = vault.calc_script_hash().unpack();
        }
        package.state.header.funding_anchor = anchor;
        package.state.header.channel_id = blake2b256(&[&anchor]);
        package.state.header.phase = Phase::Active;
        package.state.header.state_number = 0;
        package.state.vault_content_set_root = package.manifest.commitment().unwrap();
        package.state.vault_outpoint_set_root = [0; 32];
        package.outpoints.clear();
        children.push(FactoryMultiAssetChild {
            state_output_index: state_index as u32,
            recovery: package,
        });
    }
    let fee = template.context.create_cell(
        CellOutput::new_builder()
            .capacity((child_count as u64 + 1) * CELL_CAPACITY + 10_000)
            .lock(wallet.clone())
            .build(),
        Bytes::new(),
    );
    let mut tx = TransactionBuilder::default().input(
        CellInput::new_builder()
            .previous_output(old_state.clone())
            .build(),
    );
    for i in 0..count {
        tx = tx.input(
            CellInput::new_builder()
                .previous_output(point(&root, i + 1))
                .build(),
        );
    }
    tx = tx.input(CellInput::new_builder().previous_output(fee).build());
    if let Some(retained) = &retained {
        let mut next = header;
        next.update_number = 1;
        next.state_root = [13; 32];
        next.content_root = retained.commitment().unwrap();
        next.outpoint_root = [0; 32];
        tx = tx
            .output(state_cell(
                CELL_CAPACITY,
                &factory_state_lock,
                &factory_type,
            ))
            .output_data(Bytes::from(encode_header(&next)).pack());
        tx = manifest_outputs(tx, retained, &factory_vault_lock, &template.vault_types);
    } else {
        tx = tx
            .output(
                CellOutput::new_builder()
                    .capacity(CELL_CAPACITY)
                    .lock(wallet.clone())
                    .build(),
            )
            .output_data(Bytes::new().pack());
    }
    for child in &children {
        let package = &child.recovery;
        let ty = Script::from_slice(&package.scripts.state_type).unwrap();
        let lock = Script::from_slice(&package.scripts.state_lock).unwrap();
        let vault = Script::from_slice(&package.scripts.vault_lock).unwrap();
        tx = tx
            .output(state_cell(CELL_CAPACITY, &lock, &ty))
            .output_data(Bytes::from(package.state.encode().unwrap().to_vec()).pack());
        tx = manifest_outputs(tx, &package.manifest, &vault, &template.vault_types);
    }
    tx = tx
        .output(
            CellOutput::new_builder()
                .capacity(CELL_CAPACITY)
                .lock(wallet.clone())
                .build(),
        )
        .output_data(Bytes::new().pack());
    let tx = template
        .context
        .complete_tx(tx.witness(Bytes::new()).build());
    for child in &mut children {
        let package = &mut child.recovery;
        package.state.header.phase = Phase::Settling;
        package.state.header.state_number = 1;
        package.outpoints = (0..count)
            .map(|j| MultiAssetOutPoint {
                tx_hash: tx.hash().unpack(),
                index: child.state_output_index + 1 + j as u32,
            })
            .collect();
        package.state.vault_outpoint_set_root =
            multi_asset_outpoint_commitment(&package.manifest, &package.outpoints).unwrap();
        signed(package);
    }
    let plan = FactoryMultiAssetMaterialisation {
        chain_id: [1; 32],
        factory_id: id,
        participants_commitment: members_at(n, roster_first),
        old_state: MultiAssetOutPoint {
            tx_hash: active.hash().unpack(),
            index: 0,
        },
        transaction_hash: tx.hash().unpack(),
        source,
        source_outpoints: source_points,
        factory_vault_lock: factory_vault_lock.as_slice().to_vec(),
        type_scripts: template.package.scripts.type_scripts.clone(),
        retained,
        factory_carrier_capacity: CELL_CAPACITY,
        external_carrier_contribution: child_count as u64 * CELL_CAPACITY,
        carrier_refund_lock: if retain {
            vec![]
        } else {
            wallet.as_slice().to_vec()
        },
        children,
    };
    let materialisation = if portable_payout {
        // This profile has no legacy materialisation path.
        tx
    } else {
        let witness = plan
            .encode_witness(
                &members_at(n, roster_first),
                &factory_auth_at(&plan.signing_digest().unwrap(), n, roster_first),
            )
            .unwrap();
        let args = WitnessArgs::new_builder()
            .output_type(Some(Bytes::from(witness)).pack())
            .build();
        tx.as_advanced_builder()
            .set_witnesses(vec![args.as_bytes().pack()])
            .build()
    };
    FactoryFixture {
        template,
        factory_type,
        factory_state_lock,
        factory_vault_lock,
        header,
        root,
        active,
        materialisation,
        plan,
        n,
        roster_first,
    }
}

#[test]
#[ignore = "requires make build-contracts"]
fn factory_multi_asset_root_activation_and_materialisation_execute_in_vm() {
    for (typed, plain, children, retained, n) in [
        (2, false, 1, false, 2),
        (7, true, 1, true, 3),
        (8, false, 4, true, 16),
    ] {
        let fixture = build_factory_profile(typed, plain, children, retained, n, false);
        fixture
            .template
            .context
            .verify_tx(&fixture.root, MAX_CYCLES)
            .expect("Factory root");
        fixture
            .template
            .context
            .verify_tx(&fixture.active, MAX_CYCLES)
            .expect("Factory activation");
        let cycles = fixture
            .template
            .context
            .verify_tx(&fixture.materialisation, 70_000_000)
            .expect("Factory materialisation");
        eprintln!(
            "Factory assets={} children={children} participants={n} cycles={cycles}",
            typed + usize::from(plain)
        );
    }
}

#[test]
#[ignore = "requires make build-contracts"]
fn factory_extended_economic_root_binds_shared_vault_materialisation() {
    let economic_root = [0xA1; 32];
    let mut fixture =
        build_factory_profile_with_claim_root(0, true, 1, true, 3, false, economic_root);
    let root_cycles = fixture
        .template
        .context
        .verify_tx(&fixture.root, MAX_CYCLES)
        .expect("extended Factory root");
    let activation_cycles = fixture
        .template
        .context
        .verify_tx(&fixture.active, MAX_CYCLES)
        .expect("extended Factory activation");
    let materialisation_cycles = fixture
        .template
        .context
        .verify_tx(&fixture.materialisation, 70_000_000)
        .expect("extended Factory materialisation");
    materialise(&mut fixture.template.context, &fixture.materialisation);
    let manifest = fixture.plan.retained.as_ref().unwrap();
    let mut active_data = fixture
        .materialisation
        .outputs_data()
        .get(0)
        .unwrap()
        .raw_data()
        .to_vec();
    let points = (0..manifest.vaults.len())
        .map(|i| MultiAssetOutPoint {
            tx_hash: fixture.materialisation.hash().unpack(),
            index: 1 + i as u32,
        })
        .collect::<Vec<_>>();
    active_data[270..302]
        .copy_from_slice(&multi_asset_outpoint_commitment(manifest, &points).unwrap());
    let mut reactivation = TransactionBuilder::default()
        .input(
            CellInput::new_builder()
                .previous_output(point(&fixture.materialisation, 0))
                .build(),
        )
        .output(fixture.materialisation.outputs().get(0).unwrap())
        .output_data(Bytes::from(active_data).pack())
        .witness(fs_witness(
            factory::FACTORY_STATE_WITNESS_ACTIVATE,
            manifest,
            &points,
            &[],
        ));
    for i in 0..points.len() {
        reactivation = reactivation.cell_dep(
            CellDep::new_builder()
                .out_point(point(&fixture.materialisation, 1 + i))
                .build(),
        );
    }
    let reactivation = fixture.template.context.complete_tx(reactivation.build());
    let reactivation_cycles = fixture
        .template
        .context
        .verify_tx(&reactivation, MAX_CYCLES)
        .expect("extended Factory reactivation");
    materialise(&mut fixture.template.context, &reactivation);

    let payout_amount = 10_000_000_000u64;
    let beneficiary_key = signing_key(7);
    let beneficiary =
        deploy_always_success_with_args(&mut fixture.template.context, Bytes::from(vec![0xB7]));
    let mut new_manifest = manifest.clone();
    new_manifest.vaults[0].value.business_ckb -= payout_amount;
    let old_manifest_raw = manifest.encode().unwrap();
    let new_manifest_raw = new_manifest.encode().unwrap();
    let old_state_raw = reactivation.outputs_data().get(0).unwrap().raw_data();
    let old_header = factory::FactoryMultiAssetStateHeader::parse(&old_state_raw).unwrap();
    let mut new_fields = old_header.fields();
    new_fields.update_number += 1;
    new_fields.content_root = new_manifest.commitment().unwrap();
    new_fields.outpoint_root = [0; 32];
    let new_state_raw = new_fields
        .encode_with_economic_root(&economic_root)
        .unwrap();
    let recovery_unsigned = fixture.template.context.complete_tx(
        TransactionBuilder::default()
            .input(
                CellInput::new_builder()
                    .previous_output(point(&reactivation, 0))
                    .build(),
            )
            .input(
                CellInput::new_builder()
                    .previous_output(point(&fixture.materialisation, 1))
                    .build(),
            )
            .output(fixture.materialisation.outputs().get(0).unwrap())
            .output_data(Bytes::from(new_state_raw.clone()).pack())
            .output(
                CellOutput::new_builder()
                    .capacity(new_manifest.vaults[0].value.capacity().unwrap())
                    .lock(fixture.factory_vault_lock.clone())
                    .build(),
            )
            .output_data(Bytes::new().pack())
            .output(
                CellOutput::new_builder()
                    .capacity(payout_amount)
                    .lock(beneficiary.clone())
                    .build(),
            )
            .output_data(Bytes::new().pack())
            .build(),
    );
    let mut claim_frame = vec![0; factory::FACTORY_CLAIM_RECOVERY_LEN];
    claim_frame[..8].copy_from_slice(factory::FACTORY_CLAIM_RECOVERY_MAGIC);
    claim_frame[8..10].copy_from_slice(&1u16.to_le_bytes());
    claim_frame[12..44].copy_from_slice(beneficiary.calc_script_hash().as_slice());
    claim_frame[44..77].copy_from_slice(&pubkey(&beneficiary_key));
    claim_frame[141..173].copy_from_slice(&economic_root);
    claim_frame[173..181].copy_from_slice(&payout_amount.to_le_bytes());
    claim_frame[181..282].copy_from_slice(&old_manifest_raw);
    claim_frame[282..383].copy_from_slice(&new_manifest_raw);
    claim_frame[77..141].copy_from_slice(&signature(
        &beneficiary_key,
        &recovery_unsigned.hash().unpack(),
    ));
    let recovery = recovery_unsigned
        .as_advanced_builder()
        .set_witnesses(vec![
            WitnessArgs::new_builder()
                .input_type(Some(Bytes::from(claim_frame.clone())).pack())
                .build()
                .as_bytes()
                .pack(),
        ])
        .build();
    let recovery_cycles = fixture
        .template
        .context
        .verify_tx(&recovery, 70_000_000)
        .expect("beneficiary recovers from shared Vault");
    let mut invalid_frame = claim_frame;
    invalid_frame[140] ^= 1;
    let invalid_recovery = recovery
        .as_advanced_builder()
        .set_witnesses(vec![
            WitnessArgs::new_builder()
                .input_type(Some(Bytes::from(invalid_frame)).pack())
                .build()
                .as_bytes()
                .pack(),
        ])
        .build();
    assert!(
        fixture
            .template
            .context
            .verify_tx(&invalid_recovery, 70_000_000)
            .is_err()
    );
    materialise(&mut fixture.template.context, &recovery);
    let mut resumed_data = recovery.outputs_data().get(0).unwrap().raw_data().to_vec();
    let resumed_point = MultiAssetOutPoint {
        tx_hash: recovery.hash().unpack(),
        index: 1,
    };
    resumed_data[270..302].copy_from_slice(
        &multi_asset_outpoint_commitment(&new_manifest, &[resumed_point.clone()]).unwrap(),
    );
    let resumed = fixture.template.context.complete_tx(
        TransactionBuilder::default()
            .input(
                CellInput::new_builder()
                    .previous_output(point(&recovery, 0))
                    .build(),
            )
            .output(recovery.outputs().get(0).unwrap())
            .output_data(Bytes::from(resumed_data).pack())
            .witness(fs_witness(
                factory::FACTORY_STATE_WITNESS_ACTIVATE,
                &new_manifest,
                &[resumed_point.clone()],
                &[],
            ))
            .cell_dep(
                CellDep::new_builder()
                    .out_point(point(&recovery, 1))
                    .build(),
            )
            .build(),
    );
    let resumed_cycles = fixture
        .template
        .context
        .verify_tx(&resumed, MAX_CYCLES)
        .expect("Factory continues after beneficiary recovery");
    materialise(&mut fixture.template.context, &resumed);
    let resumed_raw = resumed.outputs_data().get(0).unwrap().raw_data();
    let resumed_header = factory::FactoryMultiAssetStateHeader::parse(&resumed_raw).unwrap();
    let mut governance_fields = resumed_header.fields();
    governance_fields.update_number += 1;
    governance_fields.state_root = [0xB3; 32];
    let governance_raw = governance_fields
        .encode_with_economic_root(&economic_root)
        .unwrap();
    let governance_digest = factory::FactoryMultiAssetStateHeader::parse(&governance_raw)
        .unwrap()
        .signing_digest();
    let governance_unsigned = fixture.template.context.complete_tx(
        TransactionBuilder::default()
            .input(
                CellInput::new_builder()
                    .previous_output(point(&resumed, 0))
                    .build(),
            )
            .output(resumed.outputs().get(0).unwrap())
            .output_data(Bytes::from(governance_raw.clone()).pack())
            .witness(fs_witness(
                factory::FACTORY_STATE_WITNESS_UPDATE,
                &new_manifest,
                &[resumed_point.clone()],
                &factory_auth(&governance_digest, fixture.n),
            ))
            .build(),
    );
    let governance_digest = factory::FactoryMultiAssetStateHeader::parse(&governance_raw)
        .unwrap()
        .update_signing_digest(&governance_unsigned.hash().unpack())
        .unwrap();
    let governance = governance_unsigned
        .as_advanced_builder()
        .set_witnesses(vec![
            fs_witness(
                factory::FACTORY_STATE_WITNESS_UPDATE,
                &new_manifest,
                &[resumed_point.clone()],
                &factory_auth(&governance_digest, fixture.n),
            )
            .pack(),
        ])
        .build();
    let governance_cycles = fixture
        .template
        .context
        .verify_tx(&governance, MAX_CYCLES)
        .expect("ordinary governance update preserves economic root");

    // A terminal materialisation is intentionally attempted first. The
    // economic-root extension keeps the Factory Vault tied to a live Factory
    // State on both sides, so a terminal output with no Factory State must be
    // rejected by the VM rather than weakening that custody guarantee.
    let child_state_input = CellInput::new_builder()
        .previous_output(point(&resumed, 0))
        .build();
    let child_anchor = derived_funding_anchor(&child_state_input, 1);
    let mut child_type_args = child_anchor.to_vec();
    child_type_args.extend_from_slice(fixture.factory_type.calc_script_hash().as_slice());
    child_type_args.extend_from_slice(&fixture.template.since.to_le_bytes());
    let child_state_type = deploy_contract(
        &mut fixture.template.context,
        "morph-state-type",
        child_type_args,
    );
    let child_state_lock = deploy_contract(
        &mut fixture.template.context,
        "morph-state-lock",
        child_state_type.calc_script_hash().as_slice().to_vec(),
    );
    let child_vault_args = wire::encode_multi_asset_vault_args(
        &child_anchor,
        fixture.template.since,
        &child_state_type.calc_script_hash().unpack(),
        &child_state_lock.calc_script_hash().unpack(),
    )
    .unwrap();
    let child_vault_lock = deploy_contract(
        &mut fixture.template.context,
        "morph-vault-lock",
        child_vault_args.to_vec(),
    );
    let mut child = fixture.template.package.clone();
    child.scripts.state_type = child_state_type.as_slice().to_vec();
    child.scripts.state_lock = child_state_lock.as_slice().to_vec();
    child.scripts.vault_lock = child_vault_lock.as_slice().to_vec();
    child.manifest = new_manifest.clone();
    child.manifest.vaults[0].lock_hash = child_vault_lock.calc_script_hash().unpack();
    child.settlement.payouts[0].values[0].reserve = 20_000_000_000;
    child.settlement.payouts[0].values[0].business_ckb = 0;
    child.settlement.payouts[0].values[1].reserve = 20_000_000_000;
    child.settlement.payouts[0].values[1].business_ckb = 0;
    child.state.header.funding_anchor = child_anchor;
    child.state.header.channel_id = blake2b256(&[&child_anchor]);
    child.state.header.phase = Phase::Active;
    child.state.header.state_number = 0;
    child.state.header.settlement_descriptor_commitment = child.settlement.commitment().unwrap();
    child.state.vault_content_set_root = child.manifest.commitment().unwrap();
    child.state.vault_outpoint_set_root = [0; 32];
    child.outpoints.clear();
    let fee = fixture.template.context.create_cell(
        CellOutput::new_builder()
            .capacity(2 * CELL_CAPACITY + 10_000)
            .lock(fixture.template.locks[0].clone())
            .build(),
        Bytes::new(),
    );
    let post_unsigned = fixture.template.context.complete_tx(
        TransactionBuilder::default()
            .input(child_state_input)
            .input(
                CellInput::new_builder()
                    .previous_output(point(&recovery, 1))
                    .build(),
            )
            .input(CellInput::new_builder().previous_output(fee).build())
            .output(
                CellOutput::new_builder()
                    .capacity(CELL_CAPACITY)
                    .lock(fixture.template.locks[0].clone())
                    .build(),
            )
            .output_data(Bytes::new().pack())
            .output(
                CellOutput::new_builder()
                    .capacity(CELL_CAPACITY)
                    .lock(child_state_lock.clone())
                    .type_(Some(child_state_type.clone()).pack())
                    .build(),
            )
            .output_data(Bytes::from(child.state.encode().unwrap().to_vec()).pack())
            .output(
                CellOutput::new_builder()
                    .capacity(child.manifest.vaults[0].value.capacity().unwrap())
                    .lock(child_vault_lock.clone())
                    .build(),
            )
            .output_data(Bytes::new().pack())
            .output(
                CellOutput::new_builder()
                    .capacity(CELL_CAPACITY)
                    .lock(fixture.template.locks[0].clone())
                    .build(),
            )
            .output_data(Bytes::new().pack())
            .build(),
    );
    child.state.header.phase = Phase::Settling;
    child.state.header.state_number = 1;
    child.outpoints = vec![MultiAssetOutPoint {
        tx_hash: post_unsigned.hash().unpack(),
        index: 2,
    }];
    child.state.vault_outpoint_set_root =
        multi_asset_outpoint_commitment(&child.manifest, &child.outpoints).unwrap();
    signed(&mut child);
    let post_plan = FactoryMultiAssetMaterialisation {
        chain_id: [1; 32],
        factory_id: fixture.header.factory_id,
        participants_commitment: members(fixture.n),
        old_state: MultiAssetOutPoint {
            tx_hash: resumed.hash().unpack(),
            index: 0,
        },
        transaction_hash: post_unsigned.hash().unpack(),
        source: new_manifest.clone(),
        factory_vault_lock: fixture.factory_vault_lock.as_slice().to_vec(),
        type_scripts: fixture.template.package.scripts.type_scripts.clone(),
        source_outpoints: vec![resumed_point.clone()],
        retained: None,
        factory_carrier_capacity: CELL_CAPACITY,
        external_carrier_contribution: CELL_CAPACITY,
        carrier_refund_lock: fixture.template.locks[0].as_slice().to_vec(),
        children: vec![FactoryMultiAssetChild {
            state_output_index: 1,
            recovery: child,
        }],
    };
    let retirement_marker = [
        factory::FACTORY_RETIREMENT_MAGIC.as_slice(),
        economic_root.as_slice(),
    ]
    .concat();
    let intent = post_plan.encode_intent().unwrap();
    let child_keys = post_plan
        .children
        .iter()
        .map(|child| {
            [
                child.recovery.authorization.signatures[0]
                    .pubkey_sec1
                    .clone(),
                child.recovery.authorization.signatures[1]
                    .pubkey_sec1
                    .clone(),
            ]
        })
        .collect::<Vec<_>>();
    let post_frame = encode_factory_materialisation_public_witness(
        &intent,
        &factory_auth(&post_plan.signing_digest().unwrap(), fixture.n),
        &child_keys,
    )
    .unwrap();
    let post_unsigned = post_unsigned
        .as_advanced_builder()
        .set_witnesses(vec![
            WitnessArgs::new_builder()
                .input_type(Some(Bytes::from(retirement_marker)).pack())
                .output_type(Some(Bytes::from(post_frame)).pack())
                .build()
                .as_bytes()
                .pack(),
        ])
        .build();
    let post_materialisation_cycles = fixture
        .template
        .context
        .verify_tx(&post_unsigned, 70_000_000)
        .expect("cooperative terminal materialisation retires the economic-root Factory");
    materialise(&mut fixture.template.context, &post_unsigned);
    let child = post_plan.children[0].recovery.clone();
    let mut child_active = child.clone();
    child_active.state.header.phase = Phase::Active;
    child_active.state.header.state_number = 0;
    let child_activation = fixture.template.context.complete_tx(
        TransactionBuilder::default()
            .input(
                CellInput::new_builder()
                    .previous_output(point(&post_unsigned, 1))
                    .build(),
            )
            .output(post_unsigned.outputs().get(1).unwrap())
            .output_data(Bytes::from(child_active.state.encode().unwrap().to_vec()).pack())
            .witness(evidence(&child_active, false))
            .cell_dep(
                CellDep::new_builder()
                    .out_point(point(&post_unsigned, 2))
                    .build(),
            )
            .build(),
    );
    let child_activation_cycles = fixture
        .template
        .context
        .verify_tx(&child_activation, MAX_CYCLES)
        .expect("cooperative-retired child activates");
    materialise(&mut fixture.template.context, &child_activation);
    let child_publication = fixture.template.context.complete_tx(
        TransactionBuilder::default()
            .input(
                CellInput::new_builder()
                    .previous_output(point(&child_activation, 0))
                    .build(),
            )
            .output(child_activation.outputs().get(0).unwrap())
            .output_data(Bytes::from(child.state.encode().unwrap().to_vec()).pack())
            .witness(evidence(&child, true))
            .build(),
    );
    let child_publication_cycles = fixture
        .template
        .context
        .verify_tx(&child_publication, MAX_CYCLES)
        .expect("cooperative-retired child publishes its exit");
    materialise(&mut fixture.template.context, &child_publication);
    fixture.template.state_type = Script::from_slice(&child.scripts.state_type).unwrap();
    fixture.template.state_lock = Script::from_slice(&child.scripts.state_lock).unwrap();
    fixture.template.vault_lock = Script::from_slice(&child.scripts.vault_lock).unwrap();
    fixture.template.package = child;
    fixture.template.supersede = child_publication.clone();
    let child_exit = finalise(&mut fixture.template);
    let child_exit_cycles = fixture
        .template
        .context
        .verify_tx(&child_exit, MAX_CYCLES)
        .expect("remaining members recover all reserve through cooperative retirement");
    let mut replay_outputs: Vec<_> = recovery.outputs().into_iter().collect();
    replay_outputs[2] = replay_outputs[2]
        .clone()
        .as_builder()
        .capacity(payout_amount - 1)
        .build();
    let replay = recovery
        .as_advanced_builder()
        .set_outputs(replay_outputs)
        .build();
    assert!(
        fixture
            .template
            .context
            .verify_tx(&replay, 70_000_000)
            .is_err()
    );
    let root_data = fixture.root.outputs_data().get(0).unwrap().raw_data();
    let root_header = factory::FactoryMultiAssetStateHeader::parse(&root_data).unwrap();
    assert_eq!(root_header.economic_root(), Some(economic_root.as_slice()));
    assert_eq!(fixture.factory_vault_lock.args().raw_data().len(), 96);
    let mut outputs_data: Vec<_> = fixture.materialisation.outputs_data().into_iter().collect();
    let mut altered_state = outputs_data[0].raw_data().to_vec();
    altered_state[314..346].fill(0xA2);
    outputs_data[0] = Bytes::from(altered_state).pack();
    let altered = reauthorise(
        &fixture,
        fixture
            .materialisation
            .as_advanced_builder()
            .set_outputs_data(outputs_data)
            .build(),
    );
    assert!(
        fixture
            .template
            .context
            .verify_tx(&altered, 70_000_000)
            .is_err()
    );
    eprintln!(
        "extended shared-vault root_bytes={} active_bytes={} materialisation_bytes={} reactivation_bytes={} recovery_bytes={} resumed_bytes={} governance_bytes={} cooperative_retirement_bytes={} child_activation_bytes={} child_publication_bytes={} child_exit_bytes={} cycles={{root:{root_cycles},active:{activation_cycles},materialisation:{materialisation_cycles},reactivation:{reactivation_cycles},recovery:{recovery_cycles},resumed:{resumed_cycles},governance:{governance_cycles},cooperative_retirement:{post_materialisation_cycles},child_activation:{child_activation_cycles},child_publication:{child_publication_cycles},child_exit:{child_exit_cycles}}} economic_root_bytes=32",
        fixture.root.data().as_slice().len(),
        fixture.active.data().as_slice().len(),
        fixture.materialisation.data().as_slice().len(),
        reactivation.data().as_slice().len(),
        recovery.data().as_slice().len(),
        resumed.data().as_slice().len(),
        governance.data().as_slice().len(),
        post_unsigned.data().as_slice().len(),
        child_activation.data().as_slice().len(),
        child_publication.data().as_slice().len(),
        child_exit.data().as_slice().len(),
    );
}

#[test]
#[ignore = "requires make build-contracts"]
fn factory_member_first_cooperative_retirement_preserves_child_recovery() {
    let economic_root = [0xA2; 32];
    let mut fixture =
        build_factory_profile_with_claim_root(0, true, 1, false, 3, false, economic_root);
    fixture
        .template
        .context
        .verify_tx(&fixture.root, MAX_CYCLES)
        .expect("member-first Factory root");
    fixture
        .template
        .context
        .verify_tx(&fixture.active, MAX_CYCLES)
        .expect("member-first Factory activation");
    let marker = [
        factory::FACTORY_RETIREMENT_MAGIC.as_slice(),
        economic_root.as_slice(),
    ]
    .concat();
    let witness = WitnessArgs::from_slice(
        &fixture
            .materialisation
            .witnesses()
            .get(0)
            .unwrap()
            .raw_data(),
    )
    .unwrap();
    fixture.materialisation = fixture
        .materialisation
        .as_advanced_builder()
        .set_witnesses(vec![
            WitnessArgs::new_builder()
                .input_type(Some(Bytes::from(marker.clone())).pack())
                .output_type(witness.output_type())
                .build()
                .as_bytes()
                .pack(),
        ])
        .build();
    let mut wrong_marker = marker.clone();
    let last = wrong_marker.len() - 1;
    wrong_marker[last] ^= 1;
    let wrong_retirement = fixture
        .materialisation
        .as_advanced_builder()
        .set_witnesses(vec![
            WitnessArgs::new_builder()
                .input_type(Some(Bytes::from(wrong_marker)).pack())
                .output_type(witness.output_type())
                .build()
                .as_bytes()
                .pack(),
        ])
        .build();
    assert!(
        fixture
            .template
            .context
            .verify_tx(&wrong_retirement, 70_000_000)
            .is_err()
    );
    let retirement_cycles = fixture
        .template
        .context
        .verify_tx(&fixture.materialisation, 70_000_000)
        .expect("member-first cooperative retirement");
    verify_child_private_exit(&mut fixture);
    let mut replay_outputs: Vec<_> = fixture.materialisation.outputs().into_iter().collect();
    replay_outputs[0] = replay_outputs[0]
        .clone()
        .as_builder()
        .capacity(CELL_CAPACITY - 1)
        .build();
    replay_outputs[3] = replay_outputs[3]
        .clone()
        .as_builder()
        .capacity(CELL_CAPACITY + 1)
        .build();
    let replay = fixture
        .materialisation
        .as_advanced_builder()
        .set_outputs(replay_outputs)
        .build();
    assert!(
        fixture
            .template
            .context
            .verify_tx(&replay, 70_000_000)
            .is_err()
    );
    eprintln!(
        "member-first cooperative retirement_bytes={} child_recovery_cycles={} retirement_cycles={} economic_root_bytes=32",
        fixture.materialisation.data().as_slice().len(),
        retirement_cycles,
        retirement_cycles,
    );
}

fn cooperative_retire_and_close_child(
    fixture: &mut FactoryFixture,
    economic_root: [u8; 32],
    ownership_root: Option<[u8; 32]>,
) -> u64 {
    let mut marker = [
        factory::FACTORY_RETIREMENT_MAGIC.as_slice(),
        economic_root.as_slice(),
    ]
    .concat();
    if let Some(root) = ownership_root {
        marker.extend_from_slice(&root);
    }
    let witness = WitnessArgs::from_slice(
        &fixture
            .materialisation
            .witnesses()
            .get(0)
            .unwrap()
            .raw_data(),
    )
    .unwrap();
    fixture.materialisation = fixture
        .materialisation
        .as_advanced_builder()
        .set_witnesses(vec![
            WitnessArgs::new_builder()
                .input_type(Some(Bytes::from(marker)).pack())
                .output_type(witness.output_type())
                .build()
                .as_bytes()
                .pack(),
        ])
        .build();
    let cycles = fixture
        .template
        .context
        .verify_tx(&fixture.materialisation, 70_000_000)
        .expect("ownership-preserving cooperative retirement");
    verify_child_private_exit(fixture);
    cycles
}

fn terminal_retire_reduced_factory(
    fixture: &mut FactoryFixture,
    source_state: &TransactionView,
    source_vault: MultiAssetOutPoint,
    source_manifest: &MultiAssetManifest,
    economic_root: [u8; 32],
    ownership_marker: [u8; 32],
    member_reserve: u64,
    expect_success: bool,
) -> u64 {
    let child_state_input = CellInput::new_builder()
        .previous_output(point(source_state, 0))
        .build();
    let child_anchor = derived_funding_anchor(&child_state_input, 1);
    let mut child_type_args = child_anchor.to_vec();
    child_type_args.extend_from_slice(fixture.factory_type.calc_script_hash().as_slice());
    child_type_args.extend_from_slice(&fixture.template.since.to_le_bytes());
    let child_state_type = deploy_contract(
        &mut fixture.template.context,
        "morph-state-type",
        child_type_args,
    );
    let child_state_lock = deploy_contract(
        &mut fixture.template.context,
        "morph-state-lock",
        child_state_type.calc_script_hash().as_slice().to_vec(),
    );
    let child_vault_args = wire::encode_multi_asset_vault_args(
        &child_anchor,
        fixture.template.since,
        &child_state_type.calc_script_hash().unpack(),
        &child_state_lock.calc_script_hash().unpack(),
    )
    .unwrap();
    let child_vault_lock = deploy_contract(
        &mut fixture.template.context,
        "morph-vault-lock",
        child_vault_args.to_vec(),
    );
    let mut child = fixture.template.package.clone();
    child.scripts.state_type = child_state_type.as_slice().to_vec();
    child.scripts.state_lock = child_state_lock.as_slice().to_vec();
    child.scripts.vault_lock = child_vault_lock.as_slice().to_vec();
    child.manifest = source_manifest.clone();
    child.manifest.vaults[0].lock_hash = child_vault_lock.calc_script_hash().unpack();
    child.settlement.payouts[0].values[0].reserve = member_reserve;
    child.settlement.payouts[0].values[0].business_ckb = 0;
    child.settlement.payouts[0].values[1].reserve = member_reserve;
    child.settlement.payouts[0].values[1].business_ckb = 0;
    child.state.header.funding_anchor = child_anchor;
    child.state.header.channel_id = blake2b256(&[&child_anchor]);
    child.state.header.phase = Phase::Active;
    child.state.header.state_number = 0;
    child.state.header.settlement_descriptor_commitment = child.settlement.commitment().unwrap();
    child.state.vault_content_set_root = child.manifest.commitment().unwrap();
    child.state.vault_outpoint_set_root = [0; 32];
    child.outpoints.clear();
    let fee = fixture.template.context.create_cell(
        CellOutput::new_builder()
            .capacity(2 * CELL_CAPACITY + 10_000)
            .lock(fixture.template.locks[0].clone())
            .build(),
        Bytes::new(),
    );
    let post_unsigned = fixture.template.context.complete_tx(
        TransactionBuilder::default()
            .input(child_state_input)
            .input(
                CellInput::new_builder()
                    .previous_output(OutPoint::new(
                        source_vault.tx_hash.pack(),
                        source_vault.index,
                    ))
                    .build(),
            )
            .input(CellInput::new_builder().previous_output(fee).build())
            .output(
                CellOutput::new_builder()
                    .capacity(CELL_CAPACITY)
                    .lock(fixture.template.locks[0].clone())
                    .build(),
            )
            .output_data(Bytes::new().pack())
            .output(
                CellOutput::new_builder()
                    .capacity(CELL_CAPACITY)
                    .lock(child_state_lock.clone())
                    .type_(Some(child_state_type.clone()).pack())
                    .build(),
            )
            .output_data(Bytes::from(child.state.encode().unwrap().to_vec()).pack())
            .output(
                CellOutput::new_builder()
                    .capacity(child.manifest.vaults[0].value.capacity().unwrap())
                    .lock(child_vault_lock.clone())
                    .build(),
            )
            .output_data(Bytes::new().pack())
            .output(
                CellOutput::new_builder()
                    .capacity(CELL_CAPACITY)
                    .lock(fixture.template.locks[0].clone())
                    .build(),
            )
            .output_data(Bytes::new().pack())
            .build(),
    );
    child.state.header.phase = Phase::Settling;
    child.state.header.state_number = 1;
    child.outpoints = vec![MultiAssetOutPoint {
        tx_hash: post_unsigned.hash().unpack(),
        index: 2,
    }];
    child.state.vault_outpoint_set_root =
        multi_asset_outpoint_commitment(&child.manifest, &child.outpoints).unwrap();
    signed(&mut child);
    let plan = FactoryMultiAssetMaterialisation {
        chain_id: [1; 32],
        factory_id: fixture.header.factory_id,
        participants_commitment: members_at(fixture.n, fixture.roster_first),
        old_state: MultiAssetOutPoint {
            tx_hash: source_state.hash().unpack(),
            index: 0,
        },
        transaction_hash: post_unsigned.hash().unpack(),
        source: source_manifest.clone(),
        factory_vault_lock: fixture.factory_vault_lock.as_slice().to_vec(),
        type_scripts: fixture.template.package.scripts.type_scripts.clone(),
        source_outpoints: vec![source_vault],
        retained: None,
        factory_carrier_capacity: CELL_CAPACITY,
        external_carrier_contribution: CELL_CAPACITY,
        carrier_refund_lock: fixture.template.locks[0].as_slice().to_vec(),
        children: vec![FactoryMultiAssetChild {
            state_output_index: 1,
            recovery: child,
        }],
    };
    let intent = plan.encode_intent().unwrap();
    let child_keys = plan
        .children
        .iter()
        .map(|child| {
            [
                child.recovery.authorization.signatures[0]
                    .pubkey_sec1
                    .clone(),
                child.recovery.authorization.signatures[1]
                    .pubkey_sec1
                    .clone(),
            ]
        })
        .collect::<Vec<_>>();
    let frame = encode_factory_materialisation_public_witness(
        &intent,
        &factory_auth_at(
            &plan.signing_digest().unwrap(),
            fixture.n,
            fixture.roster_first,
        ),
        &child_keys,
    )
    .unwrap();
    let mut marker = [
        factory::FACTORY_RETIREMENT_MAGIC.as_slice(),
        economic_root.as_slice(),
    ]
    .concat();
    marker.extend_from_slice(&ownership_marker);
    fixture.materialisation = post_unsigned
        .as_advanced_builder()
        .set_witnesses(vec![
            WitnessArgs::new_builder()
                .input_type(Some(Bytes::from(marker)).pack())
                .output_type(Some(Bytes::from(frame)).pack())
                .build()
                .as_bytes()
                .pack(),
        ])
        .build();
    fixture.plan = plan;
    let result = fixture
        .template
        .context
        .verify_tx(&fixture.materialisation, 70_000_000);
    if !expect_success {
        assert!(
            result.is_err(),
            "outstanding ownership root must block retirement"
        );
        return 0;
    }
    let cycles = result.expect("settled ownership root permits terminal retirement");
    verify_child_private_exit(fixture);
    cycles
}

#[test]
#[ignore = "requires make build-contracts"]
fn factory_shared_vault_ownership_root_preserves_claim_through_recovery_and_retirement() {
    let economic_root = [0xF1; 32];
    let ownership_root = [0xF2; 32];
    let zero_root = [0; 32];
    let mut fixture = build_factory_profile_with_ownership_root(
        0,
        true,
        1,
        false,
        3,
        false,
        economic_root,
        ownership_root,
    );
    fixture
        .template
        .context
        .verify_tx(&fixture.root, MAX_CYCLES)
        .expect("ownership Factory root");
    fixture
        .template
        .context
        .verify_tx(&fixture.active, MAX_CYCLES)
        .expect("ownership Factory activation");
    let manifest = fixture.plan.source.clone();
    let payout_amount = 10_000_000_000u64;
    let beneficiary_key = signing_key(7);
    let beneficiary =
        deploy_always_success_with_args(&mut fixture.template.context, Bytes::from(vec![0x78]));
    let mut new_manifest = manifest.clone();
    new_manifest.vaults[0].value.business_ckb -= payout_amount;
    let old_state_data = fixture.active.outputs_data().get(0).unwrap().raw_data();
    let old_header = factory::FactoryMultiAssetStateHeader::parse(&old_state_data).unwrap();
    let mut fields = old_header.fields();
    fields.update_number += 1;
    fields.content_root = new_manifest.commitment().unwrap();
    fields.outpoint_root = [0; 32];
    let new_state_raw = fields
        .encode_with_ownership_root(&economic_root, &zero_root)
        .unwrap();
    let recovery_unsigned = fixture.template.context.complete_tx(
        TransactionBuilder::default()
            .input(
                CellInput::new_builder()
                    .previous_output(point(&fixture.active, 0))
                    .build(),
            )
            .input(
                CellInput::new_builder()
                    .previous_output(point(&fixture.root, 1))
                    .build(),
            )
            .output(fixture.active.outputs().get(0).unwrap())
            .output_data(Bytes::from(new_state_raw).pack())
            .output(
                CellOutput::new_builder()
                    .capacity(new_manifest.vaults[0].value.capacity().unwrap())
                    .lock(fixture.factory_vault_lock.clone())
                    .build(),
            )
            .output_data(Bytes::new().pack())
            .output(
                CellOutput::new_builder()
                    .capacity(payout_amount)
                    .lock(beneficiary.clone())
                    .build(),
            )
            .output_data(Bytes::new().pack())
            .build(),
    );
    let mut frame = vec![0; factory::FACTORY_OWNERSHIP_CLAIM_RECOVERY_LEN];
    frame[..8].copy_from_slice(factory::FACTORY_OWNERSHIP_CLAIM_RECOVERY_MAGIC);
    frame[8..10].copy_from_slice(&1u16.to_le_bytes());
    frame[12..44].copy_from_slice(beneficiary.calc_script_hash().as_slice());
    frame[44..77].copy_from_slice(&pubkey(&beneficiary_key));
    frame[141..173].copy_from_slice(&economic_root);
    frame[173..181].copy_from_slice(&payout_amount.to_le_bytes());
    frame[181..282].copy_from_slice(&manifest.encode().unwrap());
    frame[282..383].copy_from_slice(&new_manifest.encode().unwrap());
    frame[383..415].copy_from_slice(&ownership_root);
    frame[415..447].copy_from_slice(&zero_root);
    frame[77..141].copy_from_slice(&signature(
        &beneficiary_key,
        &recovery_unsigned.hash().unpack(),
    ));
    let recovery = recovery_unsigned
        .as_advanced_builder()
        .set_witnesses(vec![
            WitnessArgs::new_builder()
                .input_type(Some(Bytes::from(frame)).pack())
                .build()
                .as_bytes()
                .pack(),
        ])
        .build();
    fixture
        .template
        .context
        .verify_tx(&recovery, 70_000_000)
        .expect("ownership-root beneficiary recovery");
    materialise(&mut fixture.template.context, &recovery);
    let mut resumed_data = recovery.outputs_data().get(0).unwrap().raw_data().to_vec();
    let resumed_point = MultiAssetOutPoint {
        tx_hash: recovery.hash().unpack(),
        index: 1,
    };
    resumed_data[270..302].copy_from_slice(
        &multi_asset_outpoint_commitment(&new_manifest, &[resumed_point.clone()]).unwrap(),
    );
    let resumed = fixture.template.context.complete_tx(
        TransactionBuilder::default()
            .input(
                CellInput::new_builder()
                    .previous_output(point(&recovery, 0))
                    .build(),
            )
            .output(recovery.outputs().get(0).unwrap())
            .output_data(Bytes::from(resumed_data).pack())
            .witness(fs_witness(
                factory::FACTORY_STATE_WITNESS_ACTIVATE,
                &new_manifest,
                &[resumed_point.clone()],
                &[],
            ))
            .cell_dep(
                CellDep::new_builder()
                    .out_point(point(&recovery, 1))
                    .build(),
            )
            .build(),
    );
    fixture
        .template
        .context
        .verify_tx(&resumed, MAX_CYCLES)
        .expect("ownership-root resumed activation");
    materialise(&mut fixture.template.context, &resumed);
    let _blocked = terminal_retire_reduced_factory(
        &mut fixture,
        &resumed,
        resumed_point.clone(),
        &new_manifest,
        economic_root,
        ownership_root,
        20_000_000_000,
        false,
    );
    let retirement_cycles = terminal_retire_reduced_factory(
        &mut fixture,
        &resumed,
        resumed_point,
        &new_manifest,
        economic_root,
        zero_root,
        20_000_000_000,
        true,
    );
    eprintln!(
        "shared_vault_ownership_root recovery_bytes={} retirement_cycles={} ownership_root_before=32 ownership_root_after=0",
        recovery.data().as_slice().len(),
        retirement_cycles,
    );
}

#[test]
#[ignore = "requires make build-contracts"]
fn factory_retained_shared_vault_allows_member_recovery_while_claim_remains_outstanding() {
    let economic_root = [0xF3; 32];
    let ownership_root = [0xF4; 32];
    let zero_root = [0; 32];
    let mut fixture = build_factory_profile_with_ownership_root(
        0,
        true,
        1,
        false,
        3,
        false,
        economic_root,
        ownership_root,
    );
    fixture
        .template
        .context
        .verify_tx(&fixture.root, MAX_CYCLES)
        .expect("retained ownership Factory root");
    fixture
        .template
        .context
        .verify_tx(&fixture.active, MAX_CYCLES)
        .expect("retained ownership Factory activation");
    let source = fixture.plan.source.clone();
    let mut retained = source.clone();
    retained.vaults[0].value.reserve = 20_000_000_000;
    retained.vaults[0].value.business_ckb = 10_000_000_000;
    let mut child_manifest = source.clone();
    child_manifest.vaults[0].value.reserve = 20_000_000_000;
    child_manifest.vaults[0].value.business_ckb = 0;
    let child_state_input = CellInput::new_builder()
        .previous_output(point(&fixture.active, 0))
        .build();
    let child_anchor = derived_funding_anchor(&child_state_input, 2);
    let mut child_type_args = child_anchor.to_vec();
    child_type_args.extend_from_slice(fixture.factory_type.calc_script_hash().as_slice());
    child_type_args.extend_from_slice(&fixture.template.since.to_le_bytes());
    let child_state_type = deploy_contract(
        &mut fixture.template.context,
        "morph-state-type",
        child_type_args,
    );
    let child_state_lock = deploy_contract(
        &mut fixture.template.context,
        "morph-state-lock",
        child_state_type.calc_script_hash().as_slice().to_vec(),
    );
    let child_vault_args = wire::encode_multi_asset_vault_args(
        &child_anchor,
        fixture.template.since,
        &child_state_type.calc_script_hash().unpack(),
        &child_state_lock.calc_script_hash().unpack(),
    )
    .unwrap();
    let child_vault_lock = deploy_contract(
        &mut fixture.template.context,
        "morph-vault-lock",
        child_vault_args.to_vec(),
    );
    child_manifest.vaults[0].lock_hash = child_vault_lock.calc_script_hash().unpack();
    let mut child = fixture.template.package.clone();
    child.scripts.state_type = child_state_type.as_slice().to_vec();
    child.scripts.state_lock = child_state_lock.as_slice().to_vec();
    child.scripts.vault_lock = child_vault_lock.as_slice().to_vec();
    child.manifest = child_manifest.clone();
    child.settlement.payouts[0].values[0].reserve = 10_000_000_000;
    child.settlement.payouts[0].values[0].business_ckb = 0;
    child.settlement.payouts[0].values[1].reserve = 10_000_000_000;
    child.settlement.payouts[0].values[1].business_ckb = 0;
    child.state.header.funding_anchor = child_anchor;
    child.state.header.channel_id = blake2b256(&[&child_anchor]);
    child.state.header.phase = Phase::Active;
    child.state.header.state_number = 0;
    child.state.header.settlement_descriptor_commitment = child.settlement.commitment().unwrap();
    child.state.vault_content_set_root = child.manifest.commitment().unwrap();
    child.state.vault_outpoint_set_root = [0; 32];
    child.outpoints.clear();
    let old_state_data = fixture.active.outputs_data().get(0).unwrap().raw_data();
    let old_header = factory::FactoryMultiAssetStateHeader::parse(&old_state_data).unwrap();
    let mut next = old_header.fields();
    next.update_number += 1;
    next.content_root = retained.commitment().unwrap();
    next.outpoint_root = [0; 32];
    let retained_state_data = next
        .encode_with_ownership_root(&economic_root, &ownership_root)
        .unwrap();
    let fee = fixture.template.context.create_cell(
        CellOutput::new_builder()
            .capacity(2 * CELL_CAPACITY + 10_000)
            .lock(fixture.template.locks[0].clone())
            .build(),
        Bytes::new(),
    );
    let child_tx_unsigned = fixture.template.context.complete_tx(
        TransactionBuilder::default()
            .input(
                CellInput::new_builder()
                    .previous_output(point(&fixture.active, 0))
                    .build(),
            )
            .input(
                CellInput::new_builder()
                    .previous_output(point(&fixture.root, 1))
                    .build(),
            )
            .input(CellInput::new_builder().previous_output(fee).build())
            .output(fixture.active.outputs().get(0).unwrap())
            .output_data(Bytes::from(retained_state_data).pack())
            .output(
                CellOutput::new_builder()
                    .capacity(retained.vaults[0].value.capacity().unwrap())
                    .lock(fixture.factory_vault_lock.clone())
                    .build(),
            )
            .output_data(Bytes::new().pack())
            .output(
                CellOutput::new_builder()
                    .capacity(CELL_CAPACITY)
                    .lock(child_state_lock.clone())
                    .type_(Some(child_state_type.clone()).pack())
                    .build(),
            )
            .output_data(Bytes::from(child.state.encode().unwrap().to_vec()).pack())
            .output(
                CellOutput::new_builder()
                    .capacity(child_manifest.vaults[0].value.capacity().unwrap())
                    .lock(child_vault_lock.clone())
                    .build(),
            )
            .output_data(Bytes::new().pack())
            .output(
                CellOutput::new_builder()
                    .capacity(CELL_CAPACITY)
                    .lock(fixture.template.locks[0].clone())
                    .build(),
            )
            .output_data(Bytes::new().pack())
            .build(),
    );
    child.state.header.phase = Phase::Settling;
    child.state.header.state_number = 1;
    child.outpoints = vec![MultiAssetOutPoint {
        tx_hash: child_tx_unsigned.hash().unpack(),
        index: 3,
    }];
    child.state.vault_outpoint_set_root =
        multi_asset_outpoint_commitment(&child.manifest, &child.outpoints).unwrap();
    signed(&mut child);
    let plan = FactoryMultiAssetMaterialisation {
        chain_id: [1; 32],
        factory_id: fixture.header.factory_id,
        participants_commitment: members(fixture.n),
        old_state: MultiAssetOutPoint {
            tx_hash: fixture.active.hash().unpack(),
            index: 0,
        },
        transaction_hash: child_tx_unsigned.hash().unpack(),
        source: source.clone(),
        factory_vault_lock: fixture.factory_vault_lock.as_slice().to_vec(),
        type_scripts: fixture.template.package.scripts.type_scripts.clone(),
        source_outpoints: vec![MultiAssetOutPoint {
            tx_hash: fixture.root.hash().unpack(),
            index: 1,
        }],
        retained: Some(retained.clone()),
        factory_carrier_capacity: CELL_CAPACITY,
        external_carrier_contribution: CELL_CAPACITY,
        carrier_refund_lock: vec![],
        children: vec![FactoryMultiAssetChild {
            state_output_index: 2,
            recovery: child,
        }],
    };
    let intent = plan.encode_intent().unwrap();
    let child_keys = plan
        .children
        .iter()
        .map(|child| {
            [
                child.recovery.authorization.signatures[0]
                    .pubkey_sec1
                    .clone(),
                child.recovery.authorization.signatures[1]
                    .pubkey_sec1
                    .clone(),
            ]
        })
        .collect::<Vec<_>>();
    let frame = encode_factory_materialisation_public_witness(
        &intent,
        &factory_auth(&plan.signing_digest().unwrap(), fixture.n),
        &child_keys,
    )
    .unwrap();
    fixture.materialisation = child_tx_unsigned
        .as_advanced_builder()
        .set_witnesses(vec![
            WitnessArgs::new_builder()
                .output_type(Some(Bytes::from(frame)).pack())
                .build()
                .as_bytes()
                .pack(),
        ])
        .build();
    fixture
        .template
        .context
        .verify_tx(&fixture.materialisation, 70_000_000)
        .expect("retained shared Vault preserves outstanding claim backing");
    fixture.plan = plan;
    verify_child_private_exit(&mut fixture);

    let beneficiary_key = signing_key(7);
    let beneficiary =
        deploy_always_success_with_args(&mut fixture.template.context, Bytes::from(vec![0x79]));
    let mut recovered_manifest = retained.clone();
    recovered_manifest.vaults[0].value.business_ckb = 0;
    let retained_state_data = fixture
        .materialisation
        .outputs_data()
        .get(0)
        .unwrap()
        .raw_data();
    let retained_header =
        factory::FactoryMultiAssetStateHeader::parse(&retained_state_data).unwrap();
    let mut recovered_fields = retained_header.fields();
    recovered_fields.update_number += 1;
    recovered_fields.content_root = recovered_manifest.commitment().unwrap();
    recovered_fields.outpoint_root = [0; 32];
    let recovered_state = recovered_fields
        .encode_with_ownership_root(&economic_root, &zero_root)
        .unwrap();
    let recovery_unsigned = fixture.template.context.complete_tx(
        TransactionBuilder::default()
            .input(
                CellInput::new_builder()
                    .previous_output(point(&fixture.materialisation, 0))
                    .build(),
            )
            .input(
                CellInput::new_builder()
                    .previous_output(point(&fixture.materialisation, 1))
                    .build(),
            )
            .output(fixture.materialisation.outputs().get(0).unwrap())
            .output_data(Bytes::from(recovered_state).pack())
            .output(
                CellOutput::new_builder()
                    .capacity(recovered_manifest.vaults[0].value.capacity().unwrap())
                    .lock(fixture.factory_vault_lock.clone())
                    .build(),
            )
            .output_data(Bytes::new().pack())
            .output(
                CellOutput::new_builder()
                    .capacity(10_000_000_000)
                    .lock(beneficiary.clone())
                    .build(),
            )
            .output_data(Bytes::new().pack())
            .build(),
    );
    let mut claim_frame = vec![0; factory::FACTORY_OWNERSHIP_CLAIM_RECOVERY_LEN];
    claim_frame[..8].copy_from_slice(factory::FACTORY_OWNERSHIP_CLAIM_RECOVERY_MAGIC);
    claim_frame[8..10].copy_from_slice(&1u16.to_le_bytes());
    claim_frame[12..44].copy_from_slice(beneficiary.calc_script_hash().as_slice());
    claim_frame[44..77].copy_from_slice(&pubkey(&beneficiary_key));
    claim_frame[141..173].copy_from_slice(&economic_root);
    claim_frame[173..181].copy_from_slice(&10_000_000_000u64.to_le_bytes());
    claim_frame[181..282].copy_from_slice(&retained.encode().unwrap());
    claim_frame[282..383].copy_from_slice(&recovered_manifest.encode().unwrap());
    claim_frame[383..415].copy_from_slice(&ownership_root);
    claim_frame[415..447].copy_from_slice(&zero_root);
    claim_frame[77..141].copy_from_slice(&signature(
        &beneficiary_key,
        &recovery_unsigned.hash().unpack(),
    ));
    let recovery = recovery_unsigned
        .as_advanced_builder()
        .set_witnesses(vec![
            WitnessArgs::new_builder()
                .input_type(Some(Bytes::from(claim_frame)).pack())
                .build()
                .as_bytes()
                .pack(),
        ])
        .build();
    fixture
        .template
        .context
        .verify_tx(&recovery, 70_000_000)
        .expect("beneficiary settles retained shared-Vault claim");
    materialise(&mut fixture.template.context, &recovery);
    let mut resumed_data = recovery.outputs_data().get(0).unwrap().raw_data().to_vec();
    let resumed_point = MultiAssetOutPoint {
        tx_hash: recovery.hash().unpack(),
        index: 1,
    };
    resumed_data[270..302].copy_from_slice(
        &multi_asset_outpoint_commitment(&recovered_manifest, &[resumed_point.clone()]).unwrap(),
    );
    let resumed = fixture.template.context.complete_tx(
        TransactionBuilder::default()
            .input(
                CellInput::new_builder()
                    .previous_output(point(&recovery, 0))
                    .build(),
            )
            .output(recovery.outputs().get(0).unwrap())
            .output_data(Bytes::from(resumed_data).pack())
            .witness(fs_witness(
                factory::FACTORY_STATE_WITNESS_ACTIVATE,
                &recovered_manifest,
                &[resumed_point.clone()],
                &[],
            ))
            .cell_dep(
                CellDep::new_builder()
                    .out_point(point(&recovery, 1))
                    .build(),
            )
            .build(),
    );
    fixture
        .template
        .context
        .verify_tx(&resumed, MAX_CYCLES)
        .expect("reduced retained Factory reactivates after claim settlement");
    materialise(&mut fixture.template.context, &resumed);
    let retirement_cycles = terminal_retire_reduced_factory(
        &mut fixture,
        &resumed,
        resumed_point,
        &recovered_manifest,
        economic_root,
        zero_root,
        10_000_000_000,
        true,
    );
    eprintln!(
        "retained_shared_claim member_child_bytes={} beneficiary_recovery_bytes={} retirement_cycles={retirement_cycles}",
        fixture.materialisation.data().as_slice().len(),
        recovery.data().as_slice().len(),
    );
}

#[test]
#[ignore = "requires make build-contracts"]
fn factory_independent_claim_survives_beneficiary_first_and_member_first_retirement() {
    for beneficiary_first in [true, false] {
        let economic_root = if beneficiary_first {
            [0xC1; 32]
        } else {
            [0xC2; 32]
        };
        let claim_id = if beneficiary_first {
            [0xD1; 32]
        } else {
            [0xD2; 32]
        };
        let beneficiary_key = signing_key(7);
        let mut fixture =
            build_factory_profile_with_claim_root(0, true, 1, false, 3, false, economic_root);
        let beneficiary =
            deploy_always_success_with_args(&mut fixture.template.context, Bytes::from(vec![0x77]));
        let claim_root = [0xE1; 32];
        let mut claim_args = claim_root.to_vec();
        claim_args.extend_from_slice(beneficiary.calc_script_hash().as_slice());
        claim_args.extend_from_slice(&pubkey(&beneficiary_key));
        let claim_lock = deploy_contract(
            &mut fixture.template.context,
            "morph-extended-rights-lock",
            claim_args,
        );
        let claim_capacity = 50_000_000_000u64;
        let claim_source = fixture.template.context.create_cell(
            CellOutput::new_builder()
                .capacity(claim_capacity)
                .lock(claim_lock.clone())
                .build(),
            Bytes::from(claim_root.to_vec()),
        );
        let recovery_unsigned = fixture.template.context.complete_tx(
            TransactionBuilder::default()
                .input(
                    CellInput::new_builder()
                        .previous_output(claim_source)
                        .build(),
                )
                .output(
                    CellOutput::new_builder()
                        .capacity(claim_capacity)
                        .lock(beneficiary.clone())
                        .build(),
                )
                .output_data(Bytes::new().pack())
                .build(),
        );
        let recovery_signature = signature(&beneficiary_key, &recovery_unsigned.hash().unpack());
        let mut recovery_witness = Vec::with_capacity(97);
        recovery_witness.extend_from_slice(&pubkey(&beneficiary_key));
        recovery_witness.extend_from_slice(&recovery_signature);
        let recovery = recovery_unsigned
            .as_advanced_builder()
            .set_witnesses(vec![
                WitnessArgs::new_builder()
                    .input_type(Some(Bytes::from(recovery_witness)).pack())
                    .build()
                    .as_bytes()
                    .pack(),
            ])
            .build();
        let mut ledger = ExperimentalOwnershipLedger {
            factory_unencumbered: 50_000_000_000,
            claims: vec![ExperimentalClaim {
                id: claim_id,
                beneficiary_lock_hash: beneficiary.calc_script_hash().unpack(),
                amount: claim_capacity,
                settled: 0,
                backing: claim_capacity,
            }],
        };
        assert!(ledger.validate());
        if beneficiary_first {
            fixture
                .template
                .context
                .verify_tx(&recovery, MAX_CYCLES)
                .expect("beneficiary-first independent claim recovery");
            materialise(&mut fixture.template.context, &recovery);
            assert!(ledger.recover(claim_id, claim_capacity));
        }
        assert!(ledger.governance_continuation(50_000_000_000).is_some());
        let retirement_cycles =
            cooperative_retire_and_close_child(&mut fixture, economic_root, None);
        assert!(ledger.cooperative_retirement());
        if !beneficiary_first {
            fixture
                .template
                .context
                .verify_tx(&recovery, MAX_CYCLES)
                .expect("member-first independent claim recovery");
            assert!(ledger.recover(claim_id, claim_capacity));
        }
        assert_eq!(ledger.outstanding_total(), Some(0));
        assert_eq!(ledger.settled_total(), Some(claim_capacity));
        eprintln!(
            "independent_claim_sequence beneficiary_first={beneficiary_first} claim_backing={} settled={} retirement_cycles={retirement_cycles}",
            claim_capacity,
            ledger.settled_total().unwrap(),
        );
    }
}

#[test]
#[ignore = "requires make build-contracts"]
fn factory_three_beneficiary_registry_preserves_claims_through_recovery_and_governance() {
    let economic_root = [0xD3; 32];
    let keys = [signing_key(7), signing_key(8), signing_key(9)];
    let mut hash_context = Context::default();
    let beneficiary_args = [[0x71], [0x72], [0x73]];
    let expected_locks = beneficiary_args.map(|args| {
        deploy_always_success_with_args(&mut hash_context, Bytes::from(args.to_vec()))
            .calc_script_hash()
            .unpack()
    });
    let registry = claim_registry_fixture(expected_locks, [&keys[0], &keys[1], &keys[2]], [0; 3]);
    let mut fixture = build_factory_profile_with_claim_registry(
        0,
        true,
        1,
        false,
        3,
        false,
        economic_root,
        registry.clone(),
        50_000_000_000,
        3,
    );
    fixture
        .template
        .context
        .verify_tx(&fixture.root, MAX_CYCLES)
        .expect("three-claim Factory root");
    fixture
        .template
        .context
        .verify_tx(&fixture.active, MAX_CYCLES)
        .expect("three-claim Factory activation");
    let beneficiaries = beneficiary_args.map(|args| {
        deploy_always_success_with_args(&mut fixture.template.context, Bytes::from(args.to_vec()))
    });
    for (actual, expected) in beneficiaries.iter().zip(expected_locks) {
        let actual_hash: [u8; 32] = actual.calc_script_hash().unpack();
        assert_eq!(actual_hash, expected);
    }
    let source = fixture.plan.source.clone();
    let source_points = fixture.plan.source_outpoints.clone();
    let active_raw = fixture.active.outputs_data().get(0).unwrap().raw_data();
    let active_header = factory::FactoryMultiAssetStateHeader::parse(&active_raw).unwrap();
    let mut pre_governance_fields = active_header.fields();
    pre_governance_fields.update_number += 1;
    pre_governance_fields.state_root = [0xD2; 32];
    let pre_governance_raw = pre_governance_fields
        .encode_with_claim_registry(
            &economic_root,
            &factory::claim_registry_commitment(&registry).unwrap(),
            50_000_000_000,
            3,
        )
        .unwrap();
    let pre_digest = factory::FactoryMultiAssetStateHeader::parse(&pre_governance_raw)
        .unwrap()
        .signing_digest();
    let pre_unsigned = fixture.template.context.complete_tx(
        TransactionBuilder::default()
            .input(
                CellInput::new_builder()
                    .previous_output(point(&fixture.active, 0))
                    .build(),
            )
            .output(fixture.active.outputs().get(0).unwrap())
            .output_data(Bytes::from(pre_governance_raw.clone()).pack())
            .witness(fs_witness(
                factory::FACTORY_STATE_WITNESS_UPDATE,
                &source,
                &source_points,
                &factory_auth(&pre_digest, fixture.n),
            ))
            .build(),
    );
    let pre_digest = factory::FactoryMultiAssetStateHeader::parse(&pre_governance_raw)
        .unwrap()
        .update_signing_digest(&pre_unsigned.hash().unpack())
        .unwrap();
    let pre_governance = pre_unsigned
        .as_advanced_builder()
        .set_witnesses(vec![
            fs_witness(
                factory::FACTORY_STATE_WITNESS_UPDATE,
                &source,
                &source_points,
                &factory_auth(&pre_digest, fixture.n),
            )
            .pack(),
        ])
        .build();
    fixture
        .template
        .context
        .verify_tx(&pre_governance, MAX_CYCLES)
        .expect("governance preserves all three outstanding claims");
    materialise(&mut fixture.template.context, &pre_governance);
    let settled_first = claim_registry_fixture(
        expected_locks,
        [&keys[0], &keys[1], &keys[2]],
        [10_000_000_000, 0, 0],
    );
    let mut reduced = source.clone();
    reduced.vaults[0].value.business_ckb -= 10_000_000_000;
    let active = pre_governance.clone();
    let root = fixture.root.clone();
    let first_recovery = recover_registry_claim(
        &mut fixture,
        &active,
        0,
        &root,
        1,
        economic_root,
        &registry,
        &settled_first,
        &source,
        &reduced,
        0,
        &beneficiaries[0],
        &keys[0],
        10_000_000_000,
    );
    let first_witness =
        WitnessArgs::from_slice(&first_recovery.witnesses().get(0).unwrap().raw_data()).unwrap();
    let mut wrong_signature_frame = first_witness
        .input_type()
        .to_opt()
        .unwrap()
        .raw_data()
        .to_vec();
    wrong_signature_frame[80] ^= 1;
    let wrong_signature = first_recovery
        .clone()
        .as_advanced_builder()
        .set_witnesses(vec![
            WitnessArgs::new_builder()
                .input_type(Some(Bytes::from(wrong_signature_frame)).pack())
                .build()
                .as_bytes()
                .pack(),
        ])
        .build();
    assert!(
        fixture
            .template
            .context
            .verify_tx(&wrong_signature, 70_000_000)
            .is_err()
    );
    let wrong_payout = first_recovery
        .clone()
        .as_advanced_builder()
        .set_outputs(
            first_recovery
                .outputs()
                .into_iter()
                .enumerate()
                .map(|(index, output)| {
                    if index == 2 {
                        output.as_builder().capacity(9_999_999_999).build()
                    } else {
                        output
                    }
                })
                .collect(),
        )
        .build();
    assert!(
        fixture
            .template
            .context
            .verify_tx(&wrong_payout, 70_000_000)
            .is_err()
    );
    let mut changed_registry = settled_first.clone();
    changed_registry[148] ^= 1;
    let changed_unrelated = recover_registry_claim(
        &mut fixture,
        &active,
        0,
        &root,
        1,
        economic_root,
        &registry,
        &changed_registry,
        &source,
        &reduced,
        0,
        &beneficiaries[0],
        &keys[0],
        10_000_000_000,
    );
    assert!(
        fixture
            .template
            .context
            .verify_tx(&changed_unrelated, 70_000_000)
            .is_err()
    );
    let stale_data = first_recovery.outputs_data().get(0).unwrap().raw_data();
    let mut stale_data = stale_data.to_vec();
    stale_data[386] ^= 1;
    let stale_unsigned = first_recovery
        .clone()
        .as_advanced_builder()
        .set_outputs_data({
            let mut data = first_recovery
                .outputs_data()
                .into_iter()
                .collect::<Vec<_>>();
            data[0] = Bytes::from(stale_data).pack();
            data
        })
        .set_witnesses(vec![WitnessArgs::new_builder().build().as_bytes().pack()])
        .build();
    let mut stale_frame = first_witness
        .input_type()
        .to_opt()
        .unwrap()
        .raw_data()
        .to_vec();
    stale_frame[79..143].copy_from_slice(&signature(&keys[0], &stale_unsigned.hash().unpack()));
    let stale_recovery = stale_unsigned
        .as_advanced_builder()
        .set_witnesses(vec![
            WitnessArgs::new_builder()
                .input_type(Some(Bytes::from(stale_frame)).pack())
                .build()
                .as_bytes()
                .pack(),
        ])
        .build();
    assert!(
        fixture
            .template
            .context
            .verify_tx(&stale_recovery, 70_000_000)
            .is_err()
    );
    fixture
        .template
        .context
        .verify_tx(&first_recovery, 70_000_000)
        .expect("first beneficiary recovers from shared Vault");
    materialise(&mut fixture.template.context, &first_recovery);
    let duplicate_recovery = recover_registry_claim(
        &mut fixture,
        &active,
        0,
        &root,
        1,
        economic_root,
        &settled_first,
        &settled_first,
        &reduced,
        &reduced,
        0,
        &beneficiaries[0],
        &keys[0],
        10_000_000_000,
    );
    assert!(
        fixture
            .template
            .context
            .verify_tx(&duplicate_recovery, 70_000_000)
            .is_err()
    );
    let mut resumed_data = first_recovery
        .outputs_data()
        .get(0)
        .unwrap()
        .raw_data()
        .to_vec();
    let resumed_point = MultiAssetOutPoint {
        tx_hash: first_recovery.hash().unpack(),
        index: 1,
    };
    resumed_data[270..302].copy_from_slice(
        &multi_asset_outpoint_commitment(&reduced, &[resumed_point.clone()]).unwrap(),
    );
    let resumed = fixture.template.context.complete_tx(
        TransactionBuilder::default()
            .input(
                CellInput::new_builder()
                    .previous_output(point(&first_recovery, 0))
                    .build(),
            )
            .output(first_recovery.outputs().get(0).unwrap())
            .output_data(Bytes::from(resumed_data).pack())
            .witness(fs_witness(
                factory::FACTORY_STATE_WITNESS_ACTIVATE,
                &reduced,
                &[resumed_point.clone()],
                &[],
            ))
            .cell_dep(
                CellDep::new_builder()
                    .out_point(point(&first_recovery, 1))
                    .build(),
            )
            .build(),
    );
    fixture
        .template
        .context
        .verify_tx(&resumed, MAX_CYCLES)
        .expect("Factory remains operational after first recovery");
    materialise(&mut fixture.template.context, &resumed);
    let resumed_raw = resumed.outputs_data().get(0).unwrap().raw_data();
    let resumed_header = factory::FactoryMultiAssetStateHeader::parse(&resumed_raw).unwrap();
    let mut governance_fields = resumed_header.fields();
    governance_fields.update_number += 1;
    governance_fields.state_root = [0xD4; 32];
    let governance_raw = governance_fields
        .encode_with_claim_registry(
            &economic_root,
            &factory::claim_registry_commitment(&settled_first).unwrap(),
            40_000_000_000,
            3,
        )
        .unwrap();
    let digest = factory::FactoryMultiAssetStateHeader::parse(&governance_raw)
        .unwrap()
        .signing_digest();
    let unsigned = fixture.template.context.complete_tx(
        TransactionBuilder::default()
            .input(
                CellInput::new_builder()
                    .previous_output(point(&resumed, 0))
                    .build(),
            )
            .output(resumed.outputs().get(0).unwrap())
            .output_data(Bytes::from(governance_raw.clone()).pack())
            .witness(fs_witness(
                factory::FACTORY_STATE_WITNESS_UPDATE,
                &reduced,
                &[resumed_point.clone()],
                &factory_auth(&digest, fixture.n),
            ))
            .build(),
    );
    let digest = factory::FactoryMultiAssetStateHeader::parse(&governance_raw)
        .unwrap()
        .update_signing_digest(&unsigned.hash().unpack())
        .unwrap();
    let governance = unsigned
        .as_advanced_builder()
        .set_witnesses(vec![
            fs_witness(
                factory::FACTORY_STATE_WITNESS_UPDATE,
                &reduced,
                &[resumed_point],
                &factory_auth(&digest, fixture.n),
            )
            .pack(),
        ])
        .build();
    fixture
        .template
        .context
        .verify_tx(&governance, MAX_CYCLES)
        .expect("governance preserves remaining claim registry");
    materialise(&mut fixture.template.context, &governance);
    let base_package = fixture.template.package.clone();
    let mut retained = reduced.clone();
    retained.vaults[0].value.reserve = 20_000_000_000;
    let mut child_manifest = reduced.clone();
    child_manifest.vaults[0].value.reserve = 20_000_000_000;
    child_manifest.vaults[0].value.business_ckb = 0;
    let child_state_input = CellInput::new_builder()
        .previous_output(point(&governance, 0))
        .build();
    let child_anchor = derived_funding_anchor(&child_state_input, 2);
    let mut child_type_args = child_anchor.to_vec();
    child_type_args.extend_from_slice(fixture.factory_type.calc_script_hash().as_slice());
    child_type_args.extend_from_slice(&fixture.template.since.to_le_bytes());
    let child_state_type = deploy_contract(
        &mut fixture.template.context,
        "morph-state-type",
        child_type_args,
    );
    let child_state_lock = deploy_contract(
        &mut fixture.template.context,
        "morph-state-lock",
        child_state_type.calc_script_hash().as_slice().to_vec(),
    );
    let child_vault_args = wire::encode_multi_asset_vault_args(
        &child_anchor,
        fixture.template.since,
        &child_state_type.calc_script_hash().unpack(),
        &child_state_lock.calc_script_hash().unpack(),
    )
    .unwrap();
    let child_vault_lock = deploy_contract(
        &mut fixture.template.context,
        "morph-vault-lock",
        child_vault_args.to_vec(),
    );
    let mut child = base_package.clone();
    child.scripts.state_type = child_state_type.as_slice().to_vec();
    child.scripts.state_lock = child_state_lock.as_slice().to_vec();
    child.scripts.vault_lock = child_vault_lock.as_slice().to_vec();
    child.manifest = child_manifest.clone();
    child.manifest.vaults[0].lock_hash = child_vault_lock.calc_script_hash().unpack();
    child.settlement.payouts[0].values[0].reserve = 10_000_000_000;
    child.settlement.payouts[0].values[0].business_ckb = 0;
    child.settlement.payouts[0].values[1].reserve = 10_000_000_000;
    child.settlement.payouts[0].values[1].business_ckb = 0;
    child.state.header.funding_anchor = child_anchor;
    child.state.header.channel_id = blake2b256(&[&child_anchor]);
    child.state.header.phase = Phase::Active;
    child.state.header.state_number = 0;
    child.state.header.settlement_descriptor_commitment = child.settlement.commitment().unwrap();
    child.state.vault_content_set_root = child.manifest.commitment().unwrap();
    child.state.vault_outpoint_set_root = [0; 32];
    child.outpoints.clear();
    let governance_raw = governance.outputs_data().get(0).unwrap().raw_data();
    let retained_header = factory::FactoryMultiAssetStateHeader::parse(&governance_raw).unwrap();
    let mut retained_fields = retained_header.fields();
    retained_fields.update_number += 1;
    retained_fields.content_root = retained.commitment().unwrap();
    retained_fields.outpoint_root = [0; 32];
    let retained_state = retained_fields
        .encode_with_claim_registry(
            &economic_root,
            &factory::claim_registry_commitment(&settled_first).unwrap(),
            40_000_000_000,
            3,
        )
        .unwrap();
    let fee = fixture.template.context.create_cell(
        CellOutput::new_builder()
            .capacity(2 * CELL_CAPACITY + 10_000)
            .lock(fixture.template.locks[0].clone())
            .build(),
        Bytes::new(),
    );
    let child_tx_unsigned = fixture.template.context.complete_tx(
        TransactionBuilder::default()
            .input(child_state_input)
            .input(
                CellInput::new_builder()
                    .previous_output(point(&first_recovery, 1))
                    .build(),
            )
            .input(CellInput::new_builder().previous_output(fee).build())
            .output(state_cell(
                CELL_CAPACITY,
                &fixture.factory_state_lock,
                &fixture.factory_type,
            ))
            .output_data(Bytes::from(retained_state).pack())
            .output(
                CellOutput::new_builder()
                    .capacity(retained.vaults[0].value.capacity().unwrap())
                    .lock(fixture.factory_vault_lock.clone())
                    .build(),
            )
            .output_data(Bytes::new().pack())
            .output(state_cell(
                CELL_CAPACITY,
                &child_state_lock,
                &child_state_type,
            ))
            .output_data(Bytes::from(child.state.encode().unwrap().to_vec()).pack())
            .output(
                CellOutput::new_builder()
                    .capacity(child.manifest.vaults[0].value.capacity().unwrap())
                    .lock(child_vault_lock.clone())
                    .build(),
            )
            .output_data(Bytes::new().pack())
            .output(
                CellOutput::new_builder()
                    .capacity(CELL_CAPACITY)
                    .lock(fixture.template.locks[0].clone())
                    .build(),
            )
            .output_data(Bytes::new().pack())
            .build(),
    );
    child.state.header.phase = Phase::Settling;
    child.state.header.state_number = 1;
    child.outpoints = vec![MultiAssetOutPoint {
        tx_hash: child_tx_unsigned.hash().unpack(),
        index: 3,
    }];
    child.state.vault_outpoint_set_root =
        multi_asset_outpoint_commitment(&child.manifest, &child.outpoints).unwrap();
    signed(&mut child);
    let plan = FactoryMultiAssetMaterialisation {
        chain_id: [1; 32],
        factory_id: fixture.header.factory_id,
        participants_commitment: members(fixture.n),
        old_state: MultiAssetOutPoint {
            tx_hash: governance.hash().unpack(),
            index: 0,
        },
        transaction_hash: child_tx_unsigned.hash().unpack(),
        source: reduced.clone(),
        factory_vault_lock: fixture.factory_vault_lock.as_slice().to_vec(),
        type_scripts: fixture.template.package.scripts.type_scripts.clone(),
        source_outpoints: vec![MultiAssetOutPoint {
            tx_hash: first_recovery.hash().unpack(),
            index: 1,
        }],
        retained: Some(retained.clone()),
        factory_carrier_capacity: CELL_CAPACITY,
        external_carrier_contribution: CELL_CAPACITY,
        carrier_refund_lock: vec![],
        children: vec![FactoryMultiAssetChild {
            state_output_index: 2,
            recovery: child,
        }],
    };
    let intent = plan.encode_intent().unwrap();
    let child_keys = plan
        .children
        .iter()
        .map(|child| {
            [
                child.recovery.authorization.signatures[0]
                    .pubkey_sec1
                    .clone(),
                child.recovery.authorization.signatures[1]
                    .pubkey_sec1
                    .clone(),
            ]
        })
        .collect::<Vec<_>>();
    let frame = encode_factory_materialisation_public_witness(
        &intent,
        &factory_auth(&plan.signing_digest().unwrap(), fixture.n),
        &child_keys,
    )
    .unwrap();
    fixture.materialisation = child_tx_unsigned
        .as_advanced_builder()
        .set_witnesses(vec![
            WitnessArgs::new_builder()
                .output_type(Some(Bytes::from(frame)).pack())
                .build()
                .as_bytes()
                .pack(),
        ])
        .build();
    fixture.plan = plan;
    verify_child_private_exit(&mut fixture);
    let materialisation = fixture.materialisation.clone();
    fixture.template.package = base_package.clone();
    let settled_third = claim_registry_fixture(
        expected_locks,
        [&keys[0], &keys[1], &keys[2]],
        [10_000_000_000, 0, 25_000_000_000],
    );
    let mut after_third = retained.clone();
    after_third.vaults[0].value.business_ckb -= 25_000_000_000;
    let third_recovery = recover_registry_claim(
        &mut fixture,
        &materialisation,
        0,
        &materialisation,
        1,
        economic_root,
        &settled_first,
        &settled_third,
        &retained,
        &after_third,
        2,
        &beneficiaries[2],
        &keys[2],
        25_000_000_000,
    );
    fixture
        .template
        .context
        .verify_tx(&third_recovery, 70_000_000)
        .expect("third beneficiary recovers while second remains outstanding");
    materialise(&mut fixture.template.context, &third_recovery);
    let third_active = activate_registry_factory(&mut fixture, &third_recovery, &after_third);
    fixture
        .template
        .context
        .verify_tx(&third_active, MAX_CYCLES)
        .expect("Factory remains operational after third recovery");
    materialise(&mut fixture.template.context, &third_active);
    let settled_all = claim_registry_fixture(
        expected_locks,
        [&keys[0], &keys[1], &keys[2]],
        [10_000_000_000, 15_000_000_000, 25_000_000_000],
    );
    let mut after_all = after_third.clone();
    after_all.vaults[0].value.business_ckb = 0;
    let second_recovery = recover_registry_claim(
        &mut fixture,
        &third_active,
        0,
        &third_recovery,
        1,
        economic_root,
        &settled_third,
        &settled_all,
        &after_third,
        &after_all,
        1,
        &beneficiaries[1],
        &keys[1],
        15_000_000_000,
    );
    fixture
        .template
        .context
        .verify_tx(&second_recovery, 70_000_000)
        .expect("second beneficiary settles after third");
    materialise(&mut fixture.template.context, &second_recovery);
    let final_active = activate_registry_factory(&mut fixture, &second_recovery, &after_all);
    fixture
        .template
        .context
        .verify_tx(&final_active, MAX_CYCLES)
        .expect("fully settled registry reactivates for retirement");
    materialise(&mut fixture.template.context, &final_active);
    fixture.template.package = base_package;
    let final_cycles = terminal_retire_reduced_factory(
        &mut fixture,
        &final_active,
        MultiAssetOutPoint {
            tx_hash: second_recovery.hash().unpack(),
            index: 1,
        },
        &after_all,
        economic_root,
        factory::claim_registry_commitment(&settled_all).unwrap(),
        10_000_000_000,
        true,
    );
    eprintln!(
        "three_beneficiary_registry lifecycle first_recovery_bytes={} retained_materialisation_bytes={} third_recovery_bytes={} second_recovery_bytes={} final_retirement_cycles={} claims=10000000000+15000000000+25000000000 reserve=40000000000",
        first_recovery.data().as_slice().len(),
        materialisation.data().as_slice().len(),
        third_recovery.data().as_slice().len(),
        second_recovery.data().as_slice().len(),
        final_cycles,
    );
}

#[test]
#[ignore = "requires make build-contracts"]
fn factory_atomic_cross_roster_ownership_exchange_preserves_vaults() {
    run_cross_roster_ownership_exchange(false, false);
}

#[test]
#[ignore = "requires make build-contracts"]
fn factory_policy_owner_authorized_exchange_preserves_vaults_and_retirement() {
    run_cross_roster_ownership_exchange(true, false);
}

#[test]
#[ignore = "requires make build-contracts"]
fn factory_policy_batched_exchange_preserves_vaults_and_retirement() {
    run_cross_roster_ownership_exchange(true, true);
}

fn run_cross_roster_ownership_exchange(policy_only: bool, batch: bool) {
    let alice = signing_key(7);
    let bob = signing_key(8);
    let other_a = signing_key(9);
    let other_b = signing_key(10);
    let policy_terms = economic_policy_terms(
        [0xD1; 32],
        if batch { 2 } else { 1 },
        if batch {
            25_000_000_000
        } else {
            10_000_000_000
        },
    );
    let policy_commitment = economic_policy_commitment(&policy_terms);
    let mut hash_context = Context::default();
    let lock_a_alice: [u8; 32] =
        deploy_always_success_with_args(&mut hash_context, Bytes::from(vec![0x81]))
            .calc_script_hash()
            .unpack();
    let lock_a_other: [u8; 32] =
        deploy_always_success_with_args(&mut hash_context, Bytes::from(vec![0x82]))
            .calc_script_hash()
            .unpack();
    let lock_b_bob: [u8; 32] =
        deploy_always_success_with_args(&mut hash_context, Bytes::from(vec![0x91]))
            .calc_script_hash()
            .unpack();
    let lock_b_other: [u8; 32] =
        deploy_always_success_with_args(&mut hash_context, Bytes::from(vec![0x92]))
            .calc_script_hash()
            .unpack();
    let old_a = claim_registry_two(
        [0x11; 32],
        lock_a_alice,
        &alice,
        10_000_000_000,
        [0x22; 32],
        lock_a_other,
        &other_a,
        15_000_000_000,
    );
    let old_b = claim_registry_two(
        [0x11; 32],
        lock_b_bob,
        &bob,
        10_000_000_000,
        [0x33; 32],
        lock_b_other,
        &other_b,
        25_000_000_000,
    );
    let new_a = if batch {
        claim_registry_two(
            [0x11; 32],
            lock_b_bob,
            &bob,
            10_000_000_000,
            [0x22; 32],
            lock_b_other,
            &other_b,
            15_000_000_000,
        )
    } else {
        claim_registry_two(
            [0x11; 32],
            lock_b_bob,
            &bob,
            10_000_000_000,
            [0x22; 32],
            lock_a_other,
            &other_a,
            15_000_000_000,
        )
    };
    let new_b = if batch {
        claim_registry_two(
            [0x11; 32],
            lock_a_alice,
            &alice,
            10_000_000_000,
            [0x33; 32],
            lock_a_other,
            &other_a,
            25_000_000_000,
        )
    } else {
        claim_registry_two(
            [0x11; 32],
            lock_a_alice,
            &alice,
            10_000_000_000,
            [0x33; 32],
            lock_b_other,
            &other_b,
            25_000_000_000,
        )
    };
    let mut a = if policy_only {
        build_factory_profile_with_claim_registry_policy_at(
            0,
            true,
            1,
            false,
            3,
            false,
            [0xA5; 32],
            old_a.clone(),
            25_000_000_000,
            2,
            policy_commitment,
            1,
        )
    } else {
        build_factory_profile_with_claim_registry_at(
            0,
            true,
            1,
            false,
            3,
            false,
            [0xA5; 32],
            old_a.clone(),
            25_000_000_000,
            2,
            1,
        )
    };
    let mut b = if policy_only {
        build_factory_profile_with_claim_registry_policy_at(
            0,
            true,
            1,
            false,
            3,
            false,
            [0xB5; 32],
            old_b.clone(),
            35_000_000_000,
            2,
            policy_commitment,
            4,
        )
    } else {
        build_factory_profile_with_claim_registry_at(
            0,
            true,
            1,
            false,
            3,
            false,
            [0xB5; 32],
            old_b.clone(),
            35_000_000_000,
            2,
            4,
        )
    };
    for fixture in [&a, &b] {
        fixture
            .template
            .context
            .verify_tx(&fixture.root, MAX_CYCLES)
            .expect("exchange Factory root");
        fixture
            .template
            .context
            .verify_tx(&fixture.active, MAX_CYCLES)
            .expect("exchange Factory activation");
    }
    let mut context = a.template.context.clone();
    for (out_point, (output, data)) in b.template.context.cells.clone() {
        context.create_cell_with_out_point(out_point, output, data);
    }
    let a_raw = a.active.outputs_data().get(0).unwrap().raw_data();
    let b_raw = b.active.outputs_data().get(0).unwrap().raw_data();
    let a_header = factory::FactoryMultiAssetStateHeader::parse(&a_raw).unwrap();
    let b_header = factory::FactoryMultiAssetStateHeader::parse(&b_raw).unwrap();
    let mut a_fields = a_header.fields();
    a_fields.update_number += 1;
    a_fields.outpoint_root = [0; 32];
    let a_state = a_fields
        .encode_with_claim_registry(
            &[0xA5; 32],
            &factory::claim_registry_commitment(&new_a).unwrap(),
            25_000_000_000,
            2,
        )
        .unwrap();
    let mut b_fields = b_header.fields();
    b_fields.update_number += 1;
    b_fields.outpoint_root = [0; 32];
    let b_state = b_fields
        .encode_with_claim_registry(
            &[0xB5; 32],
            &factory::claim_registry_commitment(&new_b).unwrap(),
            35_000_000_000,
            2,
        )
        .unwrap();
    let fee = context.create_cell(
        CellOutput::new_builder()
            .capacity(CELL_CAPACITY + 10_000)
            .lock(a.template.locks[0].clone())
            .build(),
        Bytes::new(),
    );
    let unsigned = context.complete_tx(
        TransactionBuilder::default()
            .input(
                CellInput::new_builder()
                    .previous_output(point(&a.active, 0))
                    .build(),
            )
            .input(
                CellInput::new_builder()
                    .previous_output(point(&b.active, 0))
                    .build(),
            )
            .input(
                CellInput::new_builder()
                    .previous_output(point(&a.root, 1))
                    .build(),
            )
            .input(
                CellInput::new_builder()
                    .previous_output(point(&b.root, 1))
                    .build(),
            )
            .input(CellInput::new_builder().previous_output(fee).build())
            .output(a.active.outputs().get(0).unwrap())
            .output_data(Bytes::from(a_state).pack())
            .output(b.active.outputs().get(0).unwrap())
            .output_data(Bytes::from(b_state).pack())
            .output(
                CellOutput::new_builder()
                    .capacity(a.plan.source.vaults[0].value.capacity().unwrap())
                    .lock(a.factory_vault_lock.clone())
                    .build(),
            )
            .output_data(Bytes::new().pack())
            .output(
                CellOutput::new_builder()
                    .capacity(b.plan.source.vaults[0].value.capacity().unwrap())
                    .lock(b.factory_vault_lock.clone())
                    .build(),
            )
            .output_data(Bytes::new().pack())
            .output(
                CellOutput::new_builder()
                    .capacity(CELL_CAPACITY)
                    .lock(a.template.locks[0].clone())
                    .build(),
            )
            .output_data(Bytes::new().pack())
            .build(),
    );
    let mut frame = vec![
        0;
        if batch {
            factory::FACTORY_POLICY_BATCH_EXCHANGE_WITNESS_LEN
        } else {
            factory::FACTORY_CLAIM_EXCHANGE_WITNESS_LEN
        }
    ];
    frame[..8].copy_from_slice(if batch {
        factory::FACTORY_POLICY_BATCH_EXCHANGE_MAGIC
    } else if policy_only {
        factory::FACTORY_POLICY_CLAIM_EXCHANGE_MAGIC
    } else {
        factory::FACTORY_CLAIM_EXCHANGE_MAGIC
    });
    frame[8..10].copy_from_slice(&1u16.to_le_bytes());
    frame[12..354].copy_from_slice(&old_a);
    frame[354..696].copy_from_slice(&new_a);
    frame[696..1038].copy_from_slice(&old_b);
    frame[1038..1380].copy_from_slice(&new_b);
    frame[1380..1481].copy_from_slice(&a.plan.source.encode().unwrap());
    frame[1481..1582].copy_from_slice(&b.plan.source.encode().unwrap());
    let terms = frame[..1582].to_vec();
    let tx_hash: [u8; 32] = unsigned.hash().unpack();
    let digest_a = blake2b256(&[
        b"CKB_MORPH_FACTORY_CLAIM_EXCHANGE_FACTORY_A_V1",
        &tx_hash,
        &terms,
    ]);
    let digest_b = blake2b256(&[
        b"CKB_MORPH_FACTORY_CLAIM_EXCHANGE_FACTORY_B_V1",
        &tx_hash,
        &terms,
    ]);
    if batch {
        frame[1582..1646].copy_from_slice(&policy_terms);
        frame[1973..2037].copy_from_slice(&policy_terms);
    } else if policy_only {
        frame[1582..1646].copy_from_slice(&policy_terms);
        frame[1973..2037].copy_from_slice(&policy_terms);
    } else {
        frame[1582..1973].copy_from_slice(
            &encode_factory_all_participant_signatures(&factory_auth_at(&digest_a, 3, 1)).unwrap(),
        );
        frame[1973..2364].copy_from_slice(
            &encode_factory_all_participant_signatures(&factory_auth_at(&digest_b, 3, 4)).unwrap(),
        );
    }
    let owner_digest = if batch {
        blake2b256(&[
            factory::FACTORY_POLICY_BATCH_EXCHANGE_OWNER_DOMAIN,
            &tx_hash,
            &terms,
            &policy_terms,
            &policy_terms,
        ])
    } else if policy_only {
        blake2b256(&[
            factory::FACTORY_POLICY_CLAIM_EXCHANGE_OWNER_DOMAIN,
            &tx_hash,
            &terms,
            &policy_terms,
            &policy_terms,
        ])
    } else {
        blake2b256(&[
            b"CKB_MORPH_FACTORY_CLAIM_EXCHANGE_OWNER_V1",
            &tx_hash,
            &terms,
        ])
    };
    if batch {
        frame[2364..2428].copy_from_slice(&signature(&alice, &owner_digest));
        frame[2428..2492].copy_from_slice(&signature(&bob, &owner_digest));
        frame[2492..2556].copy_from_slice(&signature(&other_a, &owner_digest));
        frame[2556..2620].copy_from_slice(&signature(&other_b, &owner_digest));
    } else {
        frame[2364..2428].copy_from_slice(&signature(&alice, &owner_digest));
        frame[2428..2492].copy_from_slice(&signature(&bob, &owner_digest));
    }
    let exchange = unsigned
        .as_advanced_builder()
        .set_witnesses(vec![
            WitnessArgs::new_builder()
                .output_type(Some(Bytes::from(frame)).pack())
                .build()
                .as_bytes()
                .pack(),
        ])
        .build();
    let exchange_cycles = context
        .verify_tx(&exchange, 200_000_000)
        .expect("atomic ownership exchange");
    materialise(&mut context, &exchange);
    let activate = |ctx: &mut Context,
                    state_index: usize,
                    vault_index: usize,
                    manifest: &MultiAssetManifest| {
        let mut data = exchange
            .outputs_data()
            .get(state_index)
            .unwrap()
            .raw_data()
            .to_vec();
        let vault_point = MultiAssetOutPoint {
            tx_hash: exchange.hash().unpack(),
            index: vault_index as u32,
        };
        data[270..302].copy_from_slice(
            &multi_asset_outpoint_commitment(manifest, &[vault_point.clone()]).unwrap(),
        );
        ctx.complete_tx(
            TransactionBuilder::default()
                .input(
                    CellInput::new_builder()
                        .previous_output(point(&exchange, state_index))
                        .build(),
                )
                .output(exchange.outputs().get(state_index).unwrap())
                .output_data(Bytes::from(data).pack())
                .witness(fs_witness(
                    factory::FACTORY_STATE_WITNESS_ACTIVATE,
                    manifest,
                    &[vault_point],
                    &[],
                ))
                .cell_dep(
                    CellDep::new_builder()
                        .out_point(point(&exchange, vault_index))
                        .build(),
                )
                .build(),
        )
    };
    let a_active = activate(&mut context, 0, 2, &a.plan.source);
    context
        .verify_tx(&a_active, MAX_CYCLES)
        .expect("Factory A post-exchange activation");
    materialise(&mut context, &a_active);
    let b_active = activate(&mut context, 1, 3, &b.plan.source);
    context
        .verify_tx(&b_active, MAX_CYCLES)
        .expect("Factory B post-exchange activation");
    materialise(&mut context, &b_active);
    let bob_owner_a = claim_registry_two_settled(
        [0x11; 32],
        lock_b_bob,
        &bob,
        10_000_000_000,
        10_000_000_000,
        [0x22; 32],
        if batch { lock_b_other } else { lock_a_other },
        if batch { &other_b } else { &other_a },
        15_000_000_000,
        0,
    );
    let alice_owner_b = claim_registry_two_settled(
        [0x11; 32],
        lock_a_alice,
        &alice,
        10_000_000_000,
        10_000_000_000,
        [0x33; 32],
        if batch { lock_a_other } else { lock_b_other },
        if batch { &other_a } else { &other_b },
        25_000_000_000,
        0,
    );
    let mut a_after_bob = a.plan.source.clone();
    a_after_bob.vaults[0].value.business_ckb -= 10_000_000_000;
    let mut b_after_alice = b.plan.source.clone();
    b_after_alice.vaults[0].value.business_ckb -= 10_000_000_000;
    a.template.context = context;
    let bob_lock_script =
        deploy_always_success_with_args(&mut a.template.context, Bytes::from(vec![0x91]));
    let a_source = a.plan.source.clone();
    let bob_recovery = recover_registry_claim(
        &mut a,
        &a_active,
        0,
        &exchange,
        2,
        [0xA5; 32],
        &new_a,
        &bob_owner_a,
        &a_source,
        &a_after_bob,
        0,
        &bob_lock_script,
        &bob,
        10_000_000_000,
    );
    let bob_recovery_cycles = a
        .template
        .context
        .verify_tx(&bob_recovery, 70_000_000)
        .expect("Bob recovers from Factory A");
    materialise(&mut a.template.context, &bob_recovery);
    context = a.template.context;
    b.template.context = context;
    let alice_lock_script =
        deploy_always_success_with_args(&mut b.template.context, Bytes::from(vec![0x81]));
    let b_source = b.plan.source.clone();
    let alice_recovery = recover_registry_claim(
        &mut b,
        &b_active,
        0,
        &exchange,
        3,
        [0xB5; 32],
        &new_b,
        &alice_owner_b,
        &b_source,
        &b_after_alice,
        0,
        &alice_lock_script,
        &alice,
        10_000_000_000,
    );
    let alice_recovery_cycles = b
        .template
        .context
        .verify_tx(&alice_recovery, 70_000_000)
        .expect("Alice recovers from Factory B");
    materialise(&mut b.template.context, &alice_recovery);
    context = b.template.context;
    a.template.context = context;
    let a_bound = activate_registry_factory(&mut a, &bob_recovery, &a_after_bob);
    a.template
        .context
        .verify_tx(&a_bound, MAX_CYCLES)
        .expect("Factory A rebinds after Bob recovery");
    materialise(&mut a.template.context, &a_bound);
    context = a.template.context;
    b.template.context = context;
    let b_bound = activate_registry_factory(&mut b, &alice_recovery, &b_after_alice);
    b.template
        .context
        .verify_tx(&b_bound, MAX_CYCLES)
        .expect("Factory B rebinds after Alice recovery");
    materialise(&mut b.template.context, &b_bound);
    let a_governed = governance_registry_factory(
        &mut b,
        &a_bound,
        &a_after_bob,
        &bob_owner_a,
        [0xA5; 32],
        1,
        [0xA6; 32],
        MultiAssetOutPoint {
            tx_hash: bob_recovery.hash().unpack(),
            index: 1,
        },
    );
    let a_governance_cycles = b
        .template
        .context
        .verify_tx(&a_governed, MAX_CYCLES)
        .expect("Factory A post-exchange governance");
    materialise(&mut b.template.context, &a_governed);
    let b_governed = governance_registry_factory(
        &mut b,
        &b_bound,
        &b_after_alice,
        &alice_owner_b,
        [0xB5; 32],
        4,
        [0xB6; 32],
        MultiAssetOutPoint {
            tx_hash: alice_recovery.hash().unpack(),
            index: 1,
        },
    );
    let b_governance_cycles = b
        .template
        .context
        .verify_tx(&b_governed, MAX_CYCLES)
        .expect("Factory B post-exchange governance");
    materialise(&mut b.template.context, &b_governed);
    let a_all = claim_registry_two_settled(
        [0x11; 32],
        lock_b_bob,
        &bob,
        10_000_000_000,
        10_000_000_000,
        [0x22; 32],
        if batch { lock_b_other } else { lock_a_other },
        if batch { &other_b } else { &other_a },
        15_000_000_000,
        15_000_000_000,
    );
    let b_all = claim_registry_two_settled(
        [0x11; 32],
        lock_a_alice,
        &alice,
        10_000_000_000,
        10_000_000_000,
        [0x33; 32],
        if batch { lock_a_other } else { lock_b_other },
        if batch { &other_a } else { &other_b },
        25_000_000_000,
        25_000_000_000,
    );
    let mut a_final_manifest = a_after_bob.clone();
    a_final_manifest.vaults[0].value.business_ckb = 0;
    let mut b_final_manifest = b_after_alice.clone();
    b_final_manifest.vaults[0].value.business_ckb = 0;
    let a_other_lock = deploy_always_success_with_args(
        &mut b.template.context,
        Bytes::from(vec![if batch { 0x92 } else { 0x82 }]),
    );
    let b_vault_lock = b.factory_vault_lock.clone();
    b.factory_vault_lock = a.factory_vault_lock.clone();
    let a_other_recovery = recover_registry_claim(
        &mut b,
        &a_governed,
        0,
        &bob_recovery,
        1,
        [0xA5; 32],
        &bob_owner_a,
        &a_all,
        &a_after_bob,
        &a_final_manifest,
        1,
        &a_other_lock,
        if batch { &other_b } else { &other_a },
        15_000_000_000,
    );
    let a_other_recovery_cycles = b
        .template
        .context
        .verify_tx(&a_other_recovery, 70_000_000)
        .expect("Factory A unrelated beneficiary recovers");
    materialise(&mut b.template.context, &a_other_recovery);
    b.factory_vault_lock = b_vault_lock;
    let b_other_lock = deploy_always_success_with_args(
        &mut b.template.context,
        Bytes::from(vec![if batch { 0x82 } else { 0x92 }]),
    );
    let b_other_recovery = recover_registry_claim(
        &mut b,
        &b_governed,
        0,
        &alice_recovery,
        1,
        [0xB5; 32],
        &alice_owner_b,
        &b_all,
        &b_after_alice,
        &b_final_manifest,
        1,
        &b_other_lock,
        if batch { &other_a } else { &other_b },
        25_000_000_000,
    );
    let b_other_recovery_cycles = b
        .template
        .context
        .verify_tx(&b_other_recovery, 70_000_000)
        .expect("Factory B unrelated beneficiary recovers");
    materialise(&mut b.template.context, &b_other_recovery);
    let a_final_active = activate_registry_factory(&mut b, &a_other_recovery, &a_final_manifest);
    b.template
        .context
        .verify_tx(&a_final_active, MAX_CYCLES)
        .expect("Factory A fully settled activation");
    materialise(&mut b.template.context, &a_final_active);
    let b_final_active = activate_registry_factory(&mut b, &b_other_recovery, &b_final_manifest);
    b.template
        .context
        .verify_tx(&b_final_active, MAX_CYCLES)
        .expect("Factory B fully settled activation");
    materialise(&mut b.template.context, &b_final_active);
    let b_package_for_b = b.template.package.clone();
    let shared_context = std::mem::replace(&mut b.template.context, Context::default());
    a.template.context = shared_context;
    let a_retirement_cycles = terminal_retire_reduced_factory(
        &mut a,
        &a_final_active,
        MultiAssetOutPoint {
            tx_hash: a_other_recovery.hash().unpack(),
            index: 1,
        },
        &a_final_manifest,
        [0xA5; 32],
        factory::claim_registry_commitment(&a_all).unwrap(),
        20_000_000_000,
        true,
    );
    b.template.context = std::mem::replace(&mut a.template.context, Context::default());
    b.template.package = b_package_for_b;
    let b_retirement_cycles = terminal_retire_reduced_factory(
        &mut b,
        &b_final_active,
        MultiAssetOutPoint {
            tx_hash: b_other_recovery.hash().unpack(),
            index: 1,
        },
        &b_final_manifest,
        [0xB5; 32],
        factory::claim_registry_commitment(&b_all).unwrap(),
        20_000_000_000,
        true,
    );
    eprintln!(
        "atomic_exchange policy_only={} batch={} trades={} bytes={} exchange_cycles={} economic_backing_ckb=1400 vaults_unchanged=1 owner_signatures={} exchange_governance_signatures={} post_exchange_governance_signatures=6 a_governance_cycles={} b_governance_cycles={} bob_recovery_bytes={} bob_recovery_cycles={} alice_recovery_bytes={} alice_recovery_cycles={} unrelated_a_recovery_bytes={} unrelated_a_recovery_cycles={} unrelated_b_recovery_bytes={} unrelated_b_recovery_cycles={} a_retirement_cycles={} b_retirement_cycles={}",
        policy_only,
        batch,
        if batch { 2 } else { 1 },
        exchange.data().as_slice().len(),
        exchange_cycles,
        if batch { 4 } else { 2 },
        if policy_only { 0 } else { 6 },
        a_governance_cycles,
        b_governance_cycles,
        bob_recovery.data().as_slice().len(),
        bob_recovery_cycles,
        alice_recovery.data().as_slice().len(),
        alice_recovery_cycles,
        a_other_recovery.data().as_slice().len(),
        a_other_recovery_cycles,
        b_other_recovery.data().as_slice().len(),
        b_other_recovery_cycles,
        a_retirement_cycles,
        b_retirement_cycles,
    );
}

#[test]
#[ignore = "requires make build-contracts"]
fn factory_external_claim_coexists_and_settles_independently() {
    let mut fixture = build_factory_profile(0, true, 1, false, 3, false);
    let root_cycles = fixture
        .template
        .context
        .verify_tx(&fixture.root, MAX_CYCLES)
        .expect("Factory root");
    let activation_cycles = fixture
        .template
        .context
        .verify_tx(&fixture.active, MAX_CYCLES)
        .expect("Factory activation");
    let materialisation_cycles = fixture
        .template
        .context
        .verify_tx(&fixture.materialisation, 70_000_000)
        .expect("Factory materialisation");

    let beneficiary_key = signing_key(7);
    let claim_root = fixture.header.challenge_policy_commitment;
    let mut claim_args = claim_root.to_vec();
    claim_args.extend_from_slice(&pubkey(&beneficiary_key));
    let claim_lock = deploy_contract(
        &mut fixture.template.context,
        "morph-extended-rights-lock",
        claim_args,
    );
    let beneficiary =
        deploy_always_success_with_args(&mut fixture.template.context, Bytes::from(vec![0x77]));
    let claim_capacity = 50_000_000_000u64;
    let claim_source = fixture.template.context.create_cell(
        CellOutput::new_builder()
            .capacity(claim_capacity)
            .lock(claim_lock.clone())
            .build(),
        Bytes::from(claim_root.to_vec()),
    );
    let claim_continuation = fixture.template.context.complete_tx(
        TransactionBuilder::default()
            .input(
                CellInput::new_builder()
                    .previous_output(claim_source)
                    .build(),
            )
            .output(
                CellOutput::new_builder()
                    .capacity(claim_capacity)
                    .lock(claim_lock.clone())
                    .build(),
            )
            .output_data(Bytes::from(claim_root.to_vec()).pack())
            .build(),
    );
    let claim_continuation_cycles = fixture
        .template
        .context
        .verify_tx(&claim_continuation, MAX_CYCLES)
        .expect("claim continuation");
    materialise(&mut fixture.template.context, &claim_continuation);

    let recovery_unsigned = fixture.template.context.complete_tx(
        TransactionBuilder::default()
            .input(
                CellInput::new_builder()
                    .previous_output(point(&claim_continuation, 0))
                    .build(),
            )
            .output(
                CellOutput::new_builder()
                    .capacity(claim_capacity)
                    .lock(beneficiary)
                    .build(),
            )
            .output_data(Bytes::new().pack())
            .build(),
    );
    let recovery_signature = signature(&beneficiary_key, &recovery_unsigned.hash().unpack());
    let mut recovery_witness = Vec::with_capacity(97);
    recovery_witness.extend_from_slice(&pubkey(&beneficiary_key));
    recovery_witness.extend_from_slice(&recovery_signature);
    let recovery = recovery_unsigned
        .as_advanced_builder()
        .set_witnesses(vec![
            WitnessArgs::new_builder()
                .input_type(Some(Bytes::from(recovery_witness)).pack())
                .build()
                .as_bytes()
                .pack(),
        ])
        .build();
    let recovery_cycles = fixture
        .template
        .context
        .verify_tx(&recovery, MAX_CYCLES)
        .expect("beneficiary recovery");

    eprintln!(
        "factory_external_claim root_bytes={} active_bytes={} materialisation_bytes={} claim_continuation_bytes={} recovery_bytes={} cycles={{root:{root_cycles},active:{activation_cycles},materialisation:{materialisation_cycles},claim_continuation:{claim_continuation_cycles},recovery:{recovery_cycles}}} occupied_claim_capacity={claim_capacity}",
        fixture.root.data().as_slice().len(),
        fixture.active.data().as_slice().len(),
        fixture.materialisation.data().as_slice().len(),
        claim_continuation.data().as_slice().len(),
        recovery.data().as_slice().len(),
    );
}

#[test]
#[ignore = "requires built RISC-V scripts"]
fn factory_dispute_selects_the_latest_vote_and_closes_stale_spending_paths() {
    let delay = morph_script_common::relative_block_since(48).unwrap();
    let mut fixture = build_factory_profile_with_delay(0, true, 1, true, 2, false, Some(delay));
    let mut step = |source: &TransactionView,
                    header: factory::FactoryMultiAssetHeaderFields,
                    kind: u16,
                    since: u64,
                    fee: u64,
                    auth: &[FactoryParticipantSignature]| {
        let funding = fixture.template.context.create_cell(
            CellOutput::new_builder()
                .capacity(CELL_CAPACITY + fee)
                .lock(fixture.template.locks[0].clone())
                .build(),
            Bytes::new(),
        );
        let mut tx = TransactionBuilder::default()
            .input(
                CellInput::new_builder()
                    .previous_output(point(source, 0))
                    .since(since)
                    .build(),
            )
            .input(CellInput::new_builder().previous_output(funding).build())
            .output(source.outputs().get(0).unwrap())
            .output_data(Bytes::from(header.encode().unwrap().to_vec()).pack())
            .output(
                CellOutput::new_builder()
                    .capacity(CELL_CAPACITY)
                    .lock(fixture.template.locks[0].clone())
                    .build(),
            )
            .output_data(Bytes::new().pack())
            .witness(fs_witness(
                kind,
                &fixture.plan.source,
                &fixture.plan.source_outpoints,
                auth,
            ));
        for i in 0..fixture.plan.source.vaults.len() {
            tx = tx.cell_dep(
                CellDep::new_builder()
                    .out_point(point(&fixture.root, i + 1))
                    .build(),
            );
        }
        fixture.template.context.complete_tx(tx.build())
    };
    let open = fixture.header;
    let active = fixture.active.clone();
    let mut older = open;
    older.phase = factory::FactoryPhase::Challenging;
    older.update_number = 1;
    older.state_root = [74; 32];
    let mut latest = older;
    latest.update_number = 2;
    latest.state_root = [75; 32];
    let authority: [u8; 32] = fixture.factory_type.calc_script_hash().unpack();
    let vote = |header: factory::FactoryMultiAssetHeaderFields| {
        let raw = header.encode().unwrap();
        let digest = factory::FactoryMultiAssetStateHeader::parse(&raw)
            .unwrap()
            .dispute_vote_digest(&authority)
            .unwrap();
        factory_auth(&digest, 2)
    };
    let kind = factory::FACTORY_STATE_WITNESS_PUBLISH_VOTE;
    let old_vote = vote(older);
    let new_vote = vote(latest);
    let first = step(&active, older, kind, 0, 10_000, &old_vote);
    let alternative = step(&active, older, kind, 0, 11_000, &old_vote);
    let mut initial_exit = open;
    initial_exit.phase = factory::FactoryPhase::Challenging;
    let unilateral = step(
        &active,
        initial_exit,
        factory::FACTORY_STATE_WITNESS_BEGIN_DISPUTE,
        0,
        10_000,
        &[],
    );
    assert_ne!(first.hash(), alternative.hash());
    for tx in [&fixture.root, &active, &first, &alternative, &unilateral] {
        fixture.template.context.verify_tx(tx, MAX_CYCLES).unwrap();
    }
    assert!(
        fixture
            .template
            .context
            .verify_tx(&fixture.materialisation, MAX_CYCLES)
            .is_err()
    );
    materialise(&mut fixture.template.context, &first);

    let progress = |fixture: &mut FactoryFixture,
                    source: &TransactionView,
                    header: factory::FactoryMultiAssetHeaderFields,
                    kind,
                    since,
                    auth: &[FactoryParticipantSignature]| {
        let mut raw_deps = source.cell_deps().into_iter().collect::<Vec<_>>();
        raw_deps.retain(|dep| {
            !fixture.plan.source_outpoints.iter().any(|known| {
                dep.out_point().tx_hash().as_slice() == known.tx_hash
                    && u32::from(dep.out_point().index()) == known.index
            })
        });
        let mut deps = fixture
            .plan
            .source_outpoints
            .iter()
            .map(|known| {
                CellDep::new_builder()
                    .out_point(OutPoint::new(known.tx_hash.pack(), known.index))
                    .build()
            })
            .collect::<Vec<_>>();
        deps.extend(raw_deps);
        fixture.template.context.complete_tx(
            TransactionBuilder::default()
                .set_cell_deps(deps)
                .input(
                    CellInput::new_builder()
                        .previous_output(point(source, 0))
                        .since(since)
                        .build(),
                )
                .output(source.outputs().get(0).unwrap())
                .output_data(Bytes::from(header.encode().unwrap().to_vec()).pack())
                .witness(fs_witness(
                    kind,
                    &fixture.plan.source,
                    &fixture.plan.source_outpoints,
                    auth,
                ))
                .build(),
        )
    };
    let corrected = progress(&mut fixture, &first, latest, kind, 0, &new_vote);
    let stale_replay = progress(&mut fixture, &first, older, kind, 0, &old_vote);
    assert!(
        fixture
            .template
            .context
            .verify_tx(&stale_replay, MAX_CYCLES)
            .is_err()
    );
    fixture
        .template
        .context
        .verify_tx(&corrected, MAX_CYCLES)
        .unwrap();
    materialise(&mut fixture.template.context, &corrected);
    let mut selection = latest;
    selection.phase = factory::FactoryPhase::Selected;
    let kind = factory::FACTORY_STATE_WITNESS_SELECT;
    let premature = progress(&mut fixture, &corrected, selection, kind, delay - 1, &[]);
    assert!(
        fixture
            .template
            .context
            .verify_tx(&premature, MAX_CYCLES)
            .is_err()
    );
    let selected = progress(&mut fixture, &corrected, selection, kind, delay, &[]);
    fixture
        .template
        .context
        .verify_tx(&selected, MAX_CYCLES)
        .unwrap();
    materialise(&mut fixture.template.context, &selected);
    let mut unselected = latest;
    unselected.update_number += 1;
    let after_selection = progress(
        &mut fixture,
        &selected,
        unselected,
        factory::FACTORY_STATE_WITNESS_PUBLISH_VOTE,
        0,
        &vote(unselected),
    );
    assert!(
        fixture
            .template
            .context
            .verify_tx(&after_selection, MAX_CYCLES)
            .is_err()
    );
}

fn economic_dispute_step(
    fixture: &mut FactoryFixture,
    source: &TransactionView,
    data: Vec<u8>,
    kind: u16,
    since: u64,
    auth: &[FactoryParticipantSignature],
) -> TransactionView {
    let fee = fixture.template.context.create_cell(
        CellOutput::new_builder()
            .capacity(CELL_CAPACITY + 10_000)
            .lock(fixture.template.locks[0].clone())
            .build(),
        Bytes::new(),
    );
    let mut tx = TransactionBuilder::default()
        .input(
            CellInput::new_builder()
                .previous_output(point(source, 0))
                .since(since)
                .build(),
        )
        .input(CellInput::new_builder().previous_output(fee).build())
        .output(source.outputs().get(0).unwrap())
        .output_data(Bytes::from(data).pack())
        .output(
            CellOutput::new_builder()
                .capacity(CELL_CAPACITY)
                .lock(fixture.template.locks[0].clone())
                .build(),
        )
        .output_data(Bytes::new().pack())
        .witness(fs_witness(
            kind,
            &fixture.plan.source,
            &fixture.plan.source_outpoints,
            auth,
        ));
    for i in 0..fixture.plan.source.vaults.len() {
        tx = tx.cell_dep(
            CellDep::new_builder()
                .out_point(point(&fixture.root, i + 1))
                .build(),
        );
    }
    fixture.template.context.complete_tx(tx.build())
}

fn run_economic_dispute_to_selected(
    fixture: &mut FactoryFixture,
    old_registry: &[u8],
    intermediate_registry: &[u8],
    latest_registry: &[u8],
    economic_root: [u8; 32],
    owner_first: u8,
    delay: u64,
    outstanding: u64,
) -> TransactionView {
    let state_raw = fixture.active.outputs_data().get(0).unwrap().raw_data();
    let state_header = factory::FactoryMultiAssetStateHeader::parse(&state_raw).unwrap();
    let owner_vote =
        |state: &factory::FactoryMultiAssetHeaderFields, registry: &[u8], state_root: [u8; 32]| {
            let mut fields = *state;
            fields.update_number += 1;
            fields.phase = factory::FactoryPhase::Challenging;
            fields.state_root = state_root;
            fields
                .encode_with_claim_registry(
                    &economic_root,
                    &factory::claim_registry_commitment(registry).unwrap(),
                    factory::FactoryClaimRegistry::parse(registry)
                        .unwrap()
                        .aggregate()
                        .unwrap(),
                    2,
                )
                .unwrap()
        };
    let older_state = owner_vote(&state_header.fields(), old_registry, [0x91; 32]);
    let intermediate_state = owner_vote(
        &factory::FactoryMultiAssetStateHeader::parse(&older_state)
            .unwrap()
            .fields(),
        intermediate_registry,
        [0x92; 32],
    );
    let latest_state = owner_vote(
        &factory::FactoryMultiAssetStateHeader::parse(&intermediate_state)
            .unwrap()
            .fields(),
        latest_registry,
        [0x93; 32],
    );
    let older_digest = factory::FactoryMultiAssetStateHeader::parse(&older_state)
        .unwrap()
        .dispute_vote_digest(&fixture.factory_type.calc_script_hash().unpack())
        .unwrap();
    let intermediate_digest = factory::FactoryMultiAssetStateHeader::parse(&intermediate_state)
        .unwrap()
        .dispute_vote_digest(&fixture.factory_type.calc_script_hash().unpack())
        .unwrap();
    let latest_digest = factory::FactoryMultiAssetStateHeader::parse(&latest_state)
        .unwrap()
        .dispute_vote_digest(&fixture.factory_type.calc_script_hash().unpack())
        .unwrap();
    let older_vote = factory_auth_at(&older_digest, 2, owner_first);
    let intermediate_vote = factory_auth_at(&intermediate_digest, 2, owner_first);
    let latest_vote = factory_auth_at(&latest_digest, 2, owner_first);
    let active_source = fixture.active.clone();
    let older = economic_dispute_step(
        fixture,
        &active_source,
        older_state,
        factory::FACTORY_STATE_WITNESS_PUBLISH_VOTE,
        0,
        &older_vote,
    );
    fixture
        .template
        .context
        .verify_tx(&older, MAX_CYCLES)
        .expect("older cross-Factory economic vote");
    materialise(&mut fixture.template.context, &older);
    let intermediate_source = older.clone();
    let intermediate = economic_dispute_step(
        fixture,
        &intermediate_source,
        intermediate_state,
        factory::FACTORY_STATE_WITNESS_PUBLISH_VOTE,
        0,
        &intermediate_vote,
    );
    fixture
        .template
        .context
        .verify_tx(&intermediate, MAX_CYCLES)
        .expect("intermediate cross-Factory economic vote");
    materialise(&mut fixture.template.context, &intermediate);
    let latest_source = intermediate.clone();
    let latest = economic_dispute_step(
        fixture,
        &latest_source,
        latest_state,
        factory::FACTORY_STATE_WITNESS_PUBLISH_VOTE,
        0,
        &latest_vote,
    );
    fixture
        .template
        .context
        .verify_tx(&latest, MAX_CYCLES)
        .expect("latest cross-Factory economic vote");
    materialise(&mut fixture.template.context, &latest);
    let latest_source = latest.clone();
    let stale = economic_dispute_step(
        fixture,
        &latest_source,
        older.outputs_data().get(0).unwrap().raw_data().to_vec(),
        factory::FACTORY_STATE_WITNESS_PUBLISH_VOTE,
        0,
        &older_vote,
    );
    assert!(
        fixture
            .template
            .context
            .verify_tx(&stale, MAX_CYCLES)
            .is_err()
    );
    let mut selected_fields = factory::FactoryMultiAssetStateHeader::parse(
        &latest.outputs_data().get(0).unwrap().raw_data(),
    )
    .unwrap()
    .fields();
    selected_fields.phase = factory::FactoryPhase::Selected;
    let latest_selected_source = latest.clone();
    let selected = economic_dispute_step(
        fixture,
        &latest_selected_source,
        selected_fields
            .encode_with_claim_registry(
                &economic_root,
                &factory::claim_registry_commitment(latest_registry).unwrap(),
                outstanding,
                2,
            )
            .unwrap(),
        factory::FACTORY_STATE_WITNESS_SELECT,
        delay,
        &[],
    );
    fixture
        .template
        .context
        .verify_tx(&selected, MAX_CYCLES)
        .expect("cross-Factory economic selection");
    materialise(&mut fixture.template.context, &selected);
    selected
}

#[test]
#[ignore = "requires built RISC-V scripts"]
fn factory_economic_dispute_selects_latest_owner_state_with_shared_vault_backing() {
    let delay = morph_script_common::relative_block_since(48).unwrap();
    let alice = signing_key(7);
    let other = signing_key(8);
    let mut hash_context = Context::default();
    let lock_alice: [u8; 32] =
        deploy_always_success_with_args(&mut hash_context, Bytes::from(vec![0x81]))
            .calc_script_hash()
            .unpack();
    let lock_other: [u8; 32] =
        deploy_always_success_with_args(&mut hash_context, Bytes::from(vec![0x82]))
            .calc_script_hash()
            .unpack();
    let old_registry = claim_registry_two(
        [0x11; 32],
        lock_alice,
        &alice,
        10_000_000_000,
        [0x22; 32],
        lock_other,
        &other,
        15_000_000_000,
    );
    let latest_registry = claim_registry_two(
        [0x11; 32],
        lock_other,
        &other,
        10_000_000_000,
        [0x22; 32],
        lock_alice,
        &alice,
        15_000_000_000,
    );
    let owner_commitment = morph_script_common::FactorySignatureWitness::parse(
        &encode_factory_all_participant_signatures(&factory_auth_at(&[0; 32], 2, 7)).unwrap(),
    )
    .unwrap()
    .participants_commitment();
    let mut fixture = build_factory_profile_with_claim_registry_economic_dispute_at(
        0,
        true,
        1,
        false,
        2,
        false,
        delay,
        [0xE5; 32],
        old_registry.clone(),
        25_000_000_000,
        2,
        owner_commitment,
        1,
    );
    fixture
        .template
        .context
        .verify_tx(&fixture.root, MAX_CYCLES)
        .expect("economic dispute Factory root");
    fixture
        .template
        .context
        .verify_tx(&fixture.active, MAX_CYCLES)
        .expect("economic dispute Factory activation");
    let state_raw = fixture.active.outputs_data().get(0).unwrap().raw_data();
    let state_header = factory::FactoryMultiAssetStateHeader::parse(&state_raw).unwrap();
    let owner_vote =
        |state: &factory::FactoryMultiAssetHeaderFields, registry: &[u8], state_root: [u8; 32]| {
            let mut fields = *state;
            fields.update_number += 1;
            fields.phase = factory::FactoryPhase::Challenging;
            fields.state_root = state_root;
            fields
                .encode_with_claim_registry(
                    &[0xE5; 32],
                    &factory::claim_registry_commitment(registry).unwrap(),
                    factory::FactoryClaimRegistry::parse(registry)
                        .unwrap()
                        .aggregate()
                        .unwrap(),
                    2,
                )
                .unwrap()
        };
    let older_state = owner_vote(&state_header.fields(), &old_registry, [0x91; 32]);
    let latest_state = owner_vote(
        &factory::FactoryMultiAssetStateHeader::parse(&older_state)
            .unwrap()
            .fields(),
        &latest_registry,
        [0x92; 32],
    );
    let older_digest = factory::FactoryMultiAssetStateHeader::parse(&older_state)
        .unwrap()
        .dispute_vote_digest(&fixture.factory_type.calc_script_hash().unpack())
        .unwrap();
    let latest_digest = factory::FactoryMultiAssetStateHeader::parse(&latest_state)
        .unwrap()
        .dispute_vote_digest(&fixture.factory_type.calc_script_hash().unpack())
        .unwrap();
    let older_vote = factory_auth_at(&older_digest, 2, 7);
    let latest_vote = factory_auth_at(&latest_digest, 2, 7);
    let active_source = fixture.active.clone();
    let older = economic_dispute_step(
        &mut fixture,
        &active_source,
        older_state,
        factory::FACTORY_STATE_WITNESS_PUBLISH_VOTE,
        0,
        &older_vote,
    );
    fixture
        .template
        .context
        .verify_tx(&older, MAX_CYCLES)
        .expect("owner-authorized economic dispute vote");
    materialise(&mut fixture.template.context, &older);
    let older_source = older.clone();
    let latest = economic_dispute_step(
        &mut fixture,
        &older_source,
        latest_state,
        factory::FACTORY_STATE_WITNESS_PUBLISH_VOTE,
        0,
        &latest_vote,
    );
    fixture
        .template
        .context
        .verify_tx(&latest, MAX_CYCLES)
        .expect("latest owner state supersedes older economic vote");
    materialise(&mut fixture.template.context, &latest);
    let latest_source = latest.clone();
    let stale = economic_dispute_step(
        &mut fixture,
        &latest_source,
        older.outputs_data().get(0).unwrap().raw_data().to_vec(),
        factory::FACTORY_STATE_WITNESS_PUBLISH_VOTE,
        0,
        &older_vote,
    );
    assert!(
        fixture
            .template
            .context
            .verify_tx(&stale, MAX_CYCLES)
            .is_err()
    );
    let mut selected_fields = factory::FactoryMultiAssetStateHeader::parse(
        &latest.outputs_data().get(0).unwrap().raw_data(),
    )
    .unwrap()
    .fields();
    selected_fields.phase = factory::FactoryPhase::Selected;
    let latest_selected_source = latest.clone();
    let selected = economic_dispute_step(
        &mut fixture,
        &latest_selected_source,
        selected_fields
            .encode_with_claim_registry(
                &[0xE5; 32],
                &factory::claim_registry_commitment(&latest_registry).unwrap(),
                25_000_000_000,
                2,
            )
            .unwrap(),
        factory::FACTORY_STATE_WITNESS_SELECT,
        delay,
        &[],
    );
    fixture
        .template
        .context
        .verify_tx(&selected, MAX_CYCLES)
        .expect("selected economic state after challenge delay");
    materialise(&mut fixture.template.context, &selected);
    let settled_registry = claim_registry_two_settled(
        [0x11; 32],
        lock_other,
        &other,
        10_000_000_000,
        10_000_000_000,
        [0x22; 32],
        lock_alice,
        &alice,
        15_000_000_000,
        0,
    );
    let mut settled_manifest = fixture.plan.source.clone();
    settled_manifest.vaults[0].value.business_ckb -= 10_000_000_000;
    let recovery_lock =
        deploy_always_success_with_args(&mut fixture.template.context, Bytes::from(vec![0x82]));
    let root_source = fixture.root.clone();
    let selected_source = selected.clone();
    let source_manifest = fixture.plan.source.clone();
    let recovery = recover_registry_claim(
        &mut fixture,
        &selected_source,
        0,
        &root_source,
        1,
        [0xE5; 32],
        &latest_registry,
        &settled_registry,
        &source_manifest,
        &settled_manifest,
        0,
        &recovery_lock,
        &other,
        10_000_000_000,
    );
    let recovery_cycles = fixture
        .template
        .context
        .verify_tx(&recovery, 70_000_000)
        .expect("economic owner recovers from selected shared-Vault state");
    materialise(&mut fixture.template.context, &recovery);
    let after_first_active = activate_registry_factory(&mut fixture, &recovery, &settled_manifest);
    fixture
        .template
        .context
        .verify_tx(&after_first_active, MAX_CYCLES)
        .expect("selected State rebinds after first economic recovery");
    materialise(&mut fixture.template.context, &after_first_active);
    let all_settled_registry = claim_registry_two_settled(
        [0x11; 32],
        lock_other,
        &other,
        10_000_000_000,
        10_000_000_000,
        [0x22; 32],
        lock_alice,
        &alice,
        15_000_000_000,
        15_000_000_000,
    );
    let mut final_manifest = settled_manifest.clone();
    final_manifest.vaults[0].value.business_ckb = 0;
    let alice_recovery_lock =
        deploy_always_success_with_args(&mut fixture.template.context, Bytes::from(vec![0x81]));
    let second_recovery = recover_registry_claim(
        &mut fixture,
        &after_first_active,
        0,
        &recovery,
        1,
        [0xE5; 32],
        &settled_registry,
        &all_settled_registry,
        &settled_manifest,
        &final_manifest,
        1,
        &alice_recovery_lock,
        &alice,
        15_000_000_000,
    );
    let second_recovery_cycles = fixture
        .template
        .context
        .verify_tx(&second_recovery, 70_000_000)
        .expect("second economic owner recovers independently");
    eprintln!(
        "economic_dispute latest_vote=PASS stale_vote=REJECT selected=PASS first_recovery=PASS first_recovery_cycles={} second_recovery=PASS second_recovery_cycles={} shared_vault_backing=25_CKB",
        recovery_cycles, second_recovery_cycles,
    );
}

#[test]
#[ignore = "requires built RISC-V scripts"]
fn factory_cross_roster_economic_dispute_recovers_both_exchanged_and_unrelated_claims() {
    let delay = morph_script_common::relative_block_since(48).unwrap();
    let alice = signing_key(7);
    let other_a = signing_key(8);
    let bob = signing_key(9);
    let other_b = signing_key(10);
    let mut hash_context = Context::default();
    let lock_a_alice: [u8; 32] =
        deploy_always_success_with_args(&mut hash_context, Bytes::from(vec![0x81]))
            .calc_script_hash()
            .unpack();
    let lock_a_other: [u8; 32] =
        deploy_always_success_with_args(&mut hash_context, Bytes::from(vec![0x82]))
            .calc_script_hash()
            .unpack();
    let lock_b_bob: [u8; 32] =
        deploy_always_success_with_args(&mut hash_context, Bytes::from(vec![0x91]))
            .calc_script_hash()
            .unpack();
    let lock_b_other: [u8; 32] =
        deploy_always_success_with_args(&mut hash_context, Bytes::from(vec![0x92]))
            .calc_script_hash()
            .unpack();
    let old_a = claim_registry_two(
        [0x11; 32],
        lock_a_alice,
        &alice,
        10_000_000_000,
        [0x22; 32],
        lock_a_other,
        &other_a,
        15_000_000_000,
    );
    let old_b = claim_registry_two(
        [0x11; 32],
        lock_b_bob,
        &bob,
        10_000_000_000,
        [0x33; 32],
        lock_b_other,
        &other_b,
        25_000_000_000,
    );
    let intermediate_a = claim_registry_two(
        [0x11; 32],
        lock_b_bob,
        &bob,
        10_000_000_000,
        [0x22; 32],
        lock_b_other,
        &other_b,
        15_000_000_000,
    );
    let intermediate_b = claim_registry_two(
        [0x11; 32],
        lock_a_alice,
        &alice,
        10_000_000_000,
        [0x33; 32],
        lock_b_other,
        &other_b,
        25_000_000_000,
    );
    let latest_a = claim_registry_two(
        [0x11; 32],
        lock_b_bob,
        &bob,
        10_000_000_000,
        [0x22; 32],
        lock_b_other,
        &other_b,
        15_000_000_000,
    );
    let latest_b = claim_registry_two(
        [0x11; 32],
        lock_a_alice,
        &alice,
        10_000_000_000,
        [0x33; 32],
        lock_a_other,
        &other_a,
        25_000_000_000,
    );
    let owner_commitment_a = morph_script_common::FactorySignatureWitness::parse(
        &encode_factory_all_participant_signatures(&factory_auth_at(&[0; 32], 2, 7)).unwrap(),
    )
    .unwrap()
    .participants_commitment();
    let owner_commitment_b = morph_script_common::FactorySignatureWitness::parse(
        &encode_factory_all_participant_signatures(&factory_auth_at(&[0; 32], 2, 9)).unwrap(),
    )
    .unwrap()
    .participants_commitment();
    let mut a = build_factory_profile_with_claim_registry_economic_dispute_at(
        0,
        true,
        1,
        false,
        2,
        false,
        delay,
        [0xA5; 32],
        old_a.clone(),
        25_000_000_000,
        2,
        owner_commitment_a,
        1,
    );
    let mut b = build_factory_profile_with_claim_registry_economic_dispute_at(
        0,
        true,
        1,
        false,
        2,
        false,
        delay,
        [0xB5; 32],
        old_b.clone(),
        35_000_000_000,
        2,
        owner_commitment_b,
        3,
    );
    for fixture in [&a, &b] {
        fixture
            .template
            .context
            .verify_tx(&fixture.root, MAX_CYCLES)
            .expect("cross-Factory root");
        fixture
            .template
            .context
            .verify_tx(&fixture.active, MAX_CYCLES)
            .expect("cross-Factory activation");
    }
    let mut context = a.template.context.clone();
    for (out_point, (output, data)) in b.template.context.cells.clone() {
        context.create_cell_with_out_point(out_point, output, data);
    }
    a.template.context = context.clone();
    b.template.context = context;
    let selected_a = run_economic_dispute_to_selected(
        &mut a,
        &old_a,
        &intermediate_a,
        &latest_a,
        [0xA5; 32],
        7,
        delay,
        25_000_000_000,
    );
    let selected_b = run_economic_dispute_to_selected(
        &mut b,
        &old_b,
        &intermediate_b,
        &latest_b,
        [0xB5; 32],
        9,
        delay,
        35_000_000_000,
    );
    let mut joint_context = a.template.context.clone();
    for (out_point, (output, data)) in b.template.context.cells.clone() {
        joint_context.create_cell_with_out_point(out_point, output, data);
    }
    a.template.context = joint_context.clone();
    b.template.context = joint_context;
    let a_selected_raw = selected_a.outputs_data().get(0).unwrap().raw_data();
    let b_selected_raw = selected_b.outputs_data().get(0).unwrap().raw_data();
    let a_selected_header = factory::FactoryMultiAssetStateHeader::parse(&a_selected_raw).unwrap();
    let b_selected_header = factory::FactoryMultiAssetStateHeader::parse(&b_selected_raw).unwrap();
    assert_eq!(
        a_selected_header.state_root(),
        b_selected_header.state_root()
    );
    let mut a_joint_fields = a_selected_header.fields();
    a_joint_fields.update_number += 1;
    let a_joint_state = a_joint_fields
        .encode_with_claim_registry(
            &[0xA5; 32],
            &factory::claim_registry_commitment(&latest_a).unwrap(),
            25_000_000_000,
            2,
        )
        .unwrap();
    let mut b_joint_fields = b_selected_header.fields();
    b_joint_fields.update_number += 1;
    let b_joint_state = b_joint_fields
        .encode_with_claim_registry(
            &[0xB5; 32],
            &factory::claim_registry_commitment(&latest_b).unwrap(),
            35_000_000_000,
            2,
        )
        .unwrap();
    let joint_fee = a.template.context.create_cell(
        CellOutput::new_builder()
            .capacity(CELL_CAPACITY + 10_000)
            .lock(a.template.locks[0].clone())
            .build(),
        Bytes::new(),
    );
    let joint_unsigned = a.template.context.complete_tx(
        TransactionBuilder::default()
            .input(
                CellInput::new_builder()
                    .previous_output(point(&selected_a, 0))
                    .build(),
            )
            .input(
                CellInput::new_builder()
                    .previous_output(point(&selected_b, 0))
                    .build(),
            )
            .input(
                CellInput::new_builder()
                    .previous_output(point(&a.root, 1))
                    .build(),
            )
            .input(
                CellInput::new_builder()
                    .previous_output(point(&b.root, 1))
                    .build(),
            )
            .input(CellInput::new_builder().previous_output(joint_fee).build())
            .output(selected_a.outputs().get(0).unwrap())
            .output_data(Bytes::from(a_joint_state).pack())
            .output(selected_b.outputs().get(0).unwrap())
            .output_data(Bytes::from(b_joint_state).pack())
            .output(a.root.outputs().get(1).unwrap())
            .output_data(Bytes::new().pack())
            .output(b.root.outputs().get(1).unwrap())
            .output_data(Bytes::new().pack())
            .output(
                CellOutput::new_builder()
                    .capacity(CELL_CAPACITY)
                    .lock(a.template.locks[0].clone())
                    .build(),
            )
            .output_data(Bytes::new().pack())
            .build(),
    );
    let mut joint_frame = vec![0; factory::FACTORY_POLICY_BATCH_EXCHANGE_WITNESS_LEN];
    joint_frame[..8].copy_from_slice(factory::FACTORY_POLICY_BATCH_EXCHANGE_MAGIC);
    joint_frame[8..10].copy_from_slice(&1u16.to_le_bytes());
    joint_frame[10..12]
        .copy_from_slice(&factory::FACTORY_POLICY_BATCH_JOINT_SETTLEMENT_FLAG.to_le_bytes());
    joint_frame[12..354].copy_from_slice(&latest_a);
    joint_frame[354..696].copy_from_slice(&latest_a);
    joint_frame[696..1038].copy_from_slice(&latest_b);
    joint_frame[1038..1380].copy_from_slice(&latest_b);
    joint_frame[1380..1481].copy_from_slice(&a.plan.source.encode().unwrap());
    joint_frame[1481..1582].copy_from_slice(&b.plan.source.encode().unwrap());
    let joint_terms = joint_frame[..1582].to_vec();
    let joint_policy_terms = economic_policy_terms([0xE9; 32], 1, 25_000_000_000);
    joint_frame[1582..1646].copy_from_slice(&joint_policy_terms);
    joint_frame[1973..2037].copy_from_slice(&joint_policy_terms);
    let joint_hash: [u8; 32] = joint_unsigned.hash().unpack();
    let joint_owner_digest = blake2b256(&[
        factory::FACTORY_POLICY_BATCH_EXCHANGE_OWNER_DOMAIN,
        &joint_hash,
        &joint_terms,
        &joint_policy_terms,
        &joint_policy_terms,
    ]);
    joint_frame[2364..2428].copy_from_slice(&signature(&bob, &joint_owner_digest));
    joint_frame[2428..2492].copy_from_slice(&signature(&alice, &joint_owner_digest));
    joint_frame[2492..2556].copy_from_slice(&signature(&other_b, &joint_owner_digest));
    joint_frame[2556..2620].copy_from_slice(&signature(&other_a, &joint_owner_digest));
    assert!(factory::FactoryPolicyBatchExchangeWitness::parse(&joint_frame)
        .expect("joint settlement witness host parse")
        .is_joint_settlement());
    assert_eq!(a_selected_header.phase(), factory::FactoryPhase::Selected);
    assert_eq!(b_selected_header.phase(), factory::FactoryPhase::Selected);
    assert_ne!(a_selected_header.non_interference_digest(), &[11; 32]);
    assert_ne!(b_selected_header.non_interference_digest(), &[11; 32]);
    let joint_settlement = joint_unsigned
        .as_advanced_builder()
        .set_witnesses(vec![
            WitnessArgs::new_builder()
                .output_type(Some(Bytes::from(joint_frame)).pack())
                .build()
                .as_bytes()
                .pack(),
        ])
        .build();
    let joint_cycles = a
        .template
        .context
        .verify_tx(&joint_settlement, 200_000_000)
        .expect("atomic joint settlement of both selected economic States");
    materialise(&mut a.template.context, &joint_settlement);
    b.template.context = a.template.context.clone();
    let a_settled = claim_registry_two_settled(
        [0x11; 32],
        lock_b_bob,
        &bob,
        10_000_000_000,
        10_000_000_000,
        [0x22; 32],
        lock_b_other,
        &other_b,
        15_000_000_000,
        0,
    );
    let b_settled = claim_registry_two_settled(
        [0x11; 32],
        lock_a_alice,
        &alice,
        10_000_000_000,
        10_000_000_000,
        [0x33; 32],
        lock_a_other,
        &other_a,
        25_000_000_000,
        0,
    );
    let a_manifest = a.plan.source.clone();
    let b_manifest = b.plan.source.clone();
    let mut a_after_bob = a_manifest.clone();
    a_after_bob.vaults[0].value.business_ckb -= 10_000_000_000;
    let mut b_after_alice = b_manifest.clone();
    b_after_alice.vaults[0].value.business_ckb -= 10_000_000_000;
    let a_bob_lock =
        deploy_always_success_with_args(&mut a.template.context, Bytes::from(vec![0x91]));
    let a_recovery = recover_registry_claim(
        &mut a,
        &joint_settlement,
        0,
        &joint_settlement,
        2,
        [0xA5; 32],
        &latest_a,
        &a_settled,
        &a_manifest,
        &a_after_bob,
        0,
        &a_bob_lock,
        &bob,
        10_000_000_000,
    );
    let a_bob_cycles = a
        .template
        .context
        .verify_tx(&a_recovery, 70_000_000)
        .expect("Bob recovers from Factory A selected registry");
    materialise(&mut a.template.context, &a_recovery);
    b.template.context = a.template.context.clone();
    let b_alice_lock =
        deploy_always_success_with_args(&mut b.template.context, Bytes::from(vec![0x81]));
    let b_recovery = recover_registry_claim(
        &mut b,
        &joint_settlement,
        1,
        &joint_settlement,
        3,
        [0xB5; 32],
        &latest_b,
        &b_settled,
        &b_manifest,
        &b_after_alice,
        0,
        &b_alice_lock,
        &alice,
        10_000_000_000,
    );
    let b_alice_cycles = b
        .template
        .context
        .verify_tx(&b_recovery, 70_000_000)
        .expect("Alice recovers from Factory B selected registry");
    materialise(&mut b.template.context, &b_recovery);
    a.template.context = b.template.context.clone();
    let a_manifest = a.plan.source.clone();
    let b_manifest = b.plan.source.clone();
    let mut a_final_manifest = a_manifest.clone();
    a_final_manifest.vaults[0].value.business_ckb = 0;
    let mut b_final_manifest = b_manifest.clone();
    b_final_manifest.vaults[0].value.business_ckb = 0;
    let a_all = claim_registry_two_settled(
        [0x11; 32],
        lock_b_bob,
        &bob,
        10_000_000_000,
        10_000_000_000,
        [0x22; 32],
        lock_b_other,
        &other_b,
        15_000_000_000,
        15_000_000_000,
    );
    let b_all = claim_registry_two_settled(
        [0x11; 32],
        lock_a_alice,
        &alice,
        10_000_000_000,
        10_000_000_000,
        [0x33; 32],
        lock_a_other,
        &other_a,
        25_000_000_000,
        25_000_000_000,
    );
    let a_other_lock = deploy_always_success_with_args(
        &mut a.template.context,
        Bytes::from(vec![0x92]),
    );
    let a_final_recovery = recover_registry_claim(
        &mut a,
        &a_recovery,
        0,
        &a_recovery,
        1,
        [0xA5; 32],
        &a_settled,
        &a_all,
        &a_after_bob,
        &a_final_manifest,
        1,
        &a_other_lock,
        &other_b,
        15_000_000_000,
    );
    let a_other_cycles = a
        .template
        .context
        .verify_tx(&a_final_recovery, 70_000_000)
        .expect("Factory A unrelated beneficiary recovery");
    materialise(&mut a.template.context, &a_final_recovery);
    b.template.context = a.template.context.clone();
    let b_other_lock = deploy_always_success_with_args(
        &mut b.template.context,
        Bytes::from(vec![0x82]),
    );
    let b_final_recovery = recover_registry_claim(
        &mut b,
        &b_recovery,
        0,
        &b_recovery,
        1,
        [0xB5; 32],
        &b_settled,
        &b_all,
        &b_after_alice,
        &b_final_manifest,
        1,
        &b_other_lock,
        &other_a,
        25_000_000_000,
    );
    let b_other_cycles = b
        .template
        .context
        .verify_tx(&b_final_recovery, 70_000_000)
        .expect("Factory B unrelated beneficiary recovery");
    materialise(&mut b.template.context, &b_final_recovery);
    a.template.context = b.template.context.clone();
    let a_final_active = activate_registry_factory(&mut a, &a_final_recovery, &a_final_manifest);
    a.template
        .context
        .verify_tx(&a_final_active, MAX_CYCLES)
        .expect("Factory A rebinds fully settled custody");
    materialise(&mut a.template.context, &a_final_active);
    b.template.context = a.template.context.clone();
    let b_final_active = activate_registry_factory(&mut b, &b_final_recovery, &b_final_manifest);
    b.template
        .context
        .verify_tx(&b_final_active, MAX_CYCLES)
        .expect("Factory B rebinds fully settled custody");
    materialise(&mut b.template.context, &b_final_active);
    let shared_context = std::mem::replace(&mut b.template.context, Context::default());
    a.template.context = shared_context;
    let a_retirement_cycles = terminal_retire_reduced_factory(
        &mut a,
        &a_final_active,
        MultiAssetOutPoint {
            tx_hash: a_final_recovery.hash().unpack(),
            index: 1,
        },
        &a_final_manifest,
        [0xA5; 32],
        factory::claim_registry_commitment(&a_all).unwrap(),
        20_000_000_000,
        true,
    );
    b.template.context = std::mem::replace(&mut a.template.context, Context::default());
    let b_retirement_cycles = terminal_retire_reduced_factory(
        &mut b,
        &b_final_active,
        MultiAssetOutPoint {
            tx_hash: b_final_recovery.hash().unpack(),
            index: 1,
        },
        &b_final_manifest,
        [0xB5; 32],
        factory::claim_registry_commitment(&b_all).unwrap(),
        20_000_000_000,
        true,
    );    eprintln!(
        "cross_factory_economic_dispute selected_a=PASS selected_b=PASS joint_settlement=PASS joint_cycles={} bob_recovery=PASS alice_recovery=PASS unrelated_a_recovery=PASS unrelated_b_recovery=PASS retirement_a=PASS retirement_b=PASS bob_cycles={} alice_cycles={} unrelated_a_cycles={} unrelated_b_cycles={} retirement_a_cycles={} retirement_b_cycles={} backing_a=25_CKB backing_b=35_CKB accounted=60_CKB governance_after_selection=UNSUPPORTED",
        joint_cycles,
        a_bob_cycles,
        b_alice_cycles,
        a_other_cycles,
        b_other_cycles,
        a_retirement_cycles,
        b_retirement_cycles,
    );
}

#[test]
#[ignore = "requires built RISC-V scripts"]
fn factory_separate_economic_domain_settles_while_factory_remains_open() {
    let alice = signing_key(7);
    let other = signing_key(8);
    let mut hash_context = Context::default();
    let lock_alice: [u8; 32] = deploy_always_success_with_args(&mut hash_context, Bytes::from(vec![0x81]))
        .calc_script_hash().unpack();
    let lock_other: [u8; 32] = deploy_always_success_with_args(&mut hash_context, Bytes::from(vec![0x82]))
        .calc_script_hash().unpack();
    let old_registry = claim_registry_two(
        [0x11; 32], lock_alice, &alice, 10_000_000_000,
        [0x22; 32], lock_other, &other, 15_000_000_000,
    );
    let settled_registry = claim_registry_two_settled(
        [0x11; 32], lock_alice, &alice, 10_000_000_000, 10_000_000_000,
        [0x22; 32], lock_other, &other, 15_000_000_000, 0,
    );
    let mut fixture = build_factory_profile_with_claim_registry_at(
        0, true, 1, false, 3, false, [0xA5; 32], old_registry.clone(),
        25_000_000_000, 2, 1,
    );
    fixture.template.context.verify_tx(&fixture.root, MAX_CYCLES).expect("domain root");
    fixture.template.context.verify_tx(&fixture.active, MAX_CYCLES).expect("domain activation");
    let manifest = fixture.plan.source.clone();
    let domain_lock = deploy_always_success_with_args(&mut fixture.template.context, Bytes::from(vec![0xD0]));
    let domain_old = [
        factory::FACTORY_ECONOMIC_DOMAIN_CELL_MAGIC.as_slice(), &[0xA5; 32],
        &factory::claim_registry_commitment(&old_registry).unwrap(), &0u64.to_le_bytes(),
    ].concat();
    let domain_point = fixture.template.context.create_cell(
        CellOutput::new_builder().capacity(CELL_CAPACITY).lock(domain_lock.clone()).build(),
        Bytes::from(domain_old),
    );
    let root_hash = fixture.root.hash().unpack();
    let active_source = fixture.active.clone();
    let governed = governance_registry_factory(
        &mut fixture, &active_source, &manifest, &old_registry, [0xA5; 32], 1, [0xA6; 32],
        MultiAssetOutPoint { tx_hash: root_hash, index: 1 },
    );
    fixture.template.context.verify_tx(&governed, MAX_CYCLES).expect("governance while domain disputes");
    materialise(&mut fixture.template.context, &governed);
    let beneficiary = deploy_always_success_with_args(&mut fixture.template.context, Bytes::from(vec![0x81]));
    let fee = fixture.template.context.create_cell(
        CellOutput::new_builder().capacity(CELL_CAPACITY + 10_000).lock(fixture.template.locks[0].clone()).build(),
        Bytes::new(),
    );
    let domain_new = [
        factory::FACTORY_ECONOMIC_DOMAIN_CELL_MAGIC.as_slice(), &[0xA5; 32],
        &factory::claim_registry_commitment(&settled_registry).unwrap(), &1u64.to_le_bytes(),
    ].concat();
    let recovered_manifest = {
        let mut next = manifest.clone();
        next.vaults[0].value.business_ckb -= 10_000_000_000;
        next
    };
    let governed_data = governed.outputs_data().get(0).unwrap().raw_data();
    let governed_state = factory::FactoryMultiAssetStateHeader::parse(&governed_data).unwrap();
    let settled_view = factory::FactoryClaimRegistry::parse(&settled_registry).unwrap();
    let settled_registry_commitment = settled_view.commitment();
    assert_ne!(governed_state.claim_registry_root(), Some(settled_registry_commitment.as_slice()));
    assert_ne!(governed_state.outpoint_root(), &[0; 32]);
    eprintln!(
        "preserved_stale_fixture predicate=FactoryMultiAssetPartitionMismatch expected_registry={:02x?} actual_registry={:02x?} expected_outpoint=[0;32] actual_outpoint={:02x?}",
        settled_registry_commitment,
        governed_state.claim_registry_root(),
        governed_state.outpoint_root()
    );
    let mut settled_fields = governed_state.fields();
    settled_fields.update_number += 1;
    settled_fields.content_root = recovered_manifest.commitment().unwrap();
    settled_fields.outpoint_root = [0; 32];
    let settled_state = settled_fields
        .encode_with_claim_registry(
            &[0xA5; 32],
            &settled_view.commitment(),
            settled_view.aggregate().unwrap(),
            settled_view.count() as u8,
        )
        .unwrap();
    let mut frame = vec![0; factory::FACTORY_CLAIM_REGISTRY_RECOVERY_LEN];
    frame[..8].copy_from_slice(factory::FACTORY_ECONOMIC_DOMAIN_RECOVERY_MAGIC);
    frame[8..10].copy_from_slice(&1u16.to_le_bytes());
    frame[12..14].copy_from_slice(&0u16.to_le_bytes());
    frame[14..46].copy_from_slice(beneficiary.calc_script_hash().as_slice());
    frame[46..79].copy_from_slice(&pubkey(&alice));
    frame[143..175].copy_from_slice(&[0xA5; 32]);
    frame[175..183].copy_from_slice(&10_000_000_000u64.to_le_bytes());
    frame[183..525].copy_from_slice(&old_registry);
    frame[525..867].copy_from_slice(&settled_registry);
    frame[867..968].copy_from_slice(&manifest.encode().unwrap());
    frame[968..1069].copy_from_slice(&recovered_manifest.encode().unwrap());
    let unsigned = fixture.template.context.complete_tx(
        TransactionBuilder::default()
            .input(CellInput::new_builder().previous_output(point(&governed, 0)).build())
            .input(CellInput::new_builder().previous_output(point(&fixture.root, 1)).build())
            .input(CellInput::new_builder().previous_output(domain_point).build())
            .input(CellInput::new_builder().previous_output(fee).build())
            .output(governed.outputs().get(0).unwrap()).output_data(Bytes::from(settled_state).pack())
            .output(CellOutput::new_builder().capacity(recovered_manifest.vaults[0].value.capacity().unwrap()).lock(fixture.factory_vault_lock.clone()).build()).output_data(Bytes::new().pack())
            .output(CellOutput::new_builder().capacity(10_000_000_000).lock(beneficiary.clone()).build()).output_data(Bytes::new().pack())
            .output(CellOutput::new_builder().capacity(CELL_CAPACITY).lock(domain_lock.clone()).build()).output_data(Bytes::from(domain_new).pack())
            .output(CellOutput::new_builder().capacity(CELL_CAPACITY).lock(fixture.template.locks[0].clone()).build()).output_data(Bytes::new().pack())
            .build(),
    );
    let mut stale_outputs_data: Vec<_> = unsigned.outputs_data().into_iter().collect();
    stale_outputs_data[0] = governed.outputs_data().get(0).unwrap().clone();
    let stale_unsigned = unsigned
        .as_advanced_builder()
        .set_outputs_data(stale_outputs_data)
        .build();
    let mut stale_frame = frame.clone();
    stale_frame[968..1069].copy_from_slice(&manifest.encode().unwrap());
    stale_frame[79..143].copy_from_slice(&signature(&alice, &stale_unsigned.hash().unpack()));
    let stale_recovery = stale_unsigned
        .as_advanced_builder()
        .set_witnesses(vec![
            WitnessArgs::new_builder()
                .input_type(Some(Bytes::from(stale_frame)).pack())
                .build()
                .as_bytes()
                .pack(),
        ])
        .build();
    let stale_result = fixture.template.context.verify_tx(&stale_recovery, 100_000_000);
    assert!(stale_result.is_err(), "stale State/Vault commitments must remain rejected");
    eprintln!("preserved_stale_vm_rejection={:?}", stale_result.err());
    frame[79..143].copy_from_slice(&signature(&alice, &unsigned.hash().unpack()));
    let recovery = unsigned.as_advanced_builder().set_witnesses(vec![
        WitnessArgs::new_builder().input_type(Some(Bytes::from(frame)).pack()).build().as_bytes().pack(),
    ]).build();
    let cycles = fixture.template.context.verify_tx(&recovery, 100_000_000).expect("domain recovery while Factory remains operational");
    materialise(&mut fixture.template.context, &recovery);
    let rebound = activate_registry_factory(&mut fixture, &recovery, &recovered_manifest);
    fixture.template.context.verify_tx(&rebound, MAX_CYCLES).expect("post-recovery Vault rebinding");
    materialise(&mut fixture.template.context, &rebound);
    let root_hash = recovery.hash().unpack();
    let post_governance = governance_registry_factory(
        &mut fixture,
        &rebound,
        &recovered_manifest,
        &settled_registry,
        [0xA5; 32],
        1,
        [0xA7; 32],
        MultiAssetOutPoint { tx_hash: root_hash, index: 1 },
    );
    let old_data = rebound.outputs_data().get(0).unwrap().raw_data();
    let new_data = post_governance.outputs_data().get(0).unwrap().raw_data();
    let old_header = factory::FactoryMultiAssetStateHeader::parse(&old_data).unwrap();
    let new_header = factory::FactoryMultiAssetStateHeader::parse(&new_data).unwrap();
    let post_witness = WitnessArgs::from_slice(&post_governance.witnesses().get(0).unwrap().raw_data()).unwrap();
    let post_frame = post_witness.input_type().to_opt().unwrap();
    let post_frame_raw = post_frame.raw_data();
    let post_proof = factory::FactoryMultiAssetStateWitness::parse(&post_frame_raw).unwrap();
    let computed_outpoint = multi_asset_outpoint_commitment(&recovered_manifest, &[MultiAssetOutPoint { tx_hash: root_hash, index: 1 }]).unwrap();
    let post_since: u64 = post_governance.inputs().get(0).unwrap().since().unpack();
    eprintln!("post_diag since={} kind={} old_update={} new_update={} same_custody={} outpoint_match={} old_outpoint={:02x?} computed={:02x?} old_content={:02x?} new_content={:02x?}",
        post_since,
        post_proof.kind(),
        old_header.update_number(), new_header.update_number(), old_header.same_custody(&new_header), old_header.outpoint_root() == computed_outpoint.as_slice(), old_header.outpoint_root(), computed_outpoint, old_header.content_root(), new_header.content_root());
    let post_cycles = fixture.template.context.verify_tx(&post_governance, MAX_CYCLES).expect("post-recovery governance");
    materialise(&mut fixture.template.context, &post_governance);
    let carol = signing_key(9);
    let carol_beneficiary = deploy_always_success_with_args(&mut fixture.template.context, Bytes::from(vec![0x83]));
    let lock_carol: [u8; 32] = carol_beneficiary.calc_script_hash().unpack();
    let transferred_registry = claim_registry_two_settled(
        [0x11; 32], lock_alice, &alice, 10_000_000_000, 10_000_000_000,
        [0x22; 32], lock_carol, &carol, 15_000_000_000, 0,
    );
    let transfer = transfer_registry_claim(
        &mut fixture,
        &post_governance,
        &recovery,
        &recovery,
        [0xA5; 32],
        &settled_registry,
        &transferred_registry,
        &recovered_manifest,
        &carol_beneficiary,
        &carol,
        &other,
        15_000_000_000,
    );
    let transfer_cycles = fixture.template.context.verify_tx(&transfer, MAX_CYCLES).expect("post-dispute owner-to-owner transfer");
    materialise(&mut fixture.template.context, &transfer);
    let transfer_rebound = activate_registry_factory(&mut fixture, &transfer, &recovered_manifest);
    fixture.template.context.verify_tx(&transfer_rebound, MAX_CYCLES).expect("post-transfer Vault rebinding");
    materialise(&mut fixture.template.context, &transfer_rebound);
    let mut final_manifest = recovered_manifest.clone();
    final_manifest.vaults[0].value.business_ckb = 0;
    let all_settled_registry = claim_registry_two_settled(
        [0x11; 32], lock_alice, &alice, 10_000_000_000, 10_000_000_000,
        [0x22; 32], lock_carol, &carol, 15_000_000_000, 15_000_000_000,
    );
    let second_recovery = recover_registry_claim(
        &mut fixture,
        &transfer_rebound,
        0,
        &transfer,
        1,
        [0xA5; 32],
        &transferred_registry,
        &all_settled_registry,
        &recovered_manifest,
        &final_manifest,
        1,
        &carol_beneficiary,
        &carol,
        15_000_000_000,
    );
    let second_cycles = fixture.template.context.verify_tx(&second_recovery, MAX_CYCLES).expect("remaining beneficiary recovery");
    materialise(&mut fixture.template.context, &second_recovery);
    let final_active = activate_registry_factory(&mut fixture, &second_recovery, &final_manifest);
    fixture.template.context.verify_tx(&final_active, MAX_CYCLES).expect("final Vault rebinding");
    materialise(&mut fixture.template.context, &final_active);
    let retirement_cycles = terminal_retire_reduced_factory(
        &mut fixture,
        &final_active,
        MultiAssetOutPoint { tx_hash: second_recovery.hash().unpack(), index: 1 },
        &final_manifest,
        [0xA5; 32],
        factory::claim_registry_commitment(&all_settled_registry).unwrap(),
        20_000_000_000,
        true,
    );
    eprintln!("separate_economic_domain governance=PASS domain_recovery=PASS post_recovery_rebind=PASS post_recovery_governance=PASS owner_transfer=PASS transfer_rebind=PASS new_owner_recovery=PASS retirement=PASS recovery_cycles={} governance_cycles={} transfer_cycles={} second_recovery_cycles={} retirement_cycles={} business_backing=250_CKB beneficiary_claims=250_CKB member_reserve_per_payout=200_CKB member_reserve_total=400_CKB carrier_capacity=1000_CKB_each fee_delta=0.0001_CKB monitoring=48_blocks", cycles, post_cycles, transfer_cycles, second_cycles, retirement_cycles);
}

#[test]
#[ignore = "requires built RISC-V scripts"]
fn unanimous_factory_materialisation_spends_open_custody_with_the_exact_allocation() {
    let since = relative_block_since(12).unwrap();
    let fixture = build_factory_profile_with_delay(0, true, 1, true, 2, false, Some(since));
    let tx = &fixture.materialisation;
    let old = WitnessArgs::from_slice(&tx.witnesses().get(0).unwrap().raw_data()).unwrap();
    let raw = old.output_type().to_opt().unwrap().raw_data();
    let frame = factory::FactoryMaterialisationWitness::parse(&raw).unwrap();
    let mut base = fixture.header;
    base.update_number = 3;
    base.state_root = [27; 32];
    base.phase = factory::FactoryPhase::Challenging;
    let data = base.encode().unwrap();
    let base = factory::FactoryMultiAssetStateHeader::parse(&data).unwrap();
    let digest = factory::factory_cooperative_digest(&base, &frame.intent().signing_digest());
    let keys = [core::array::from_fn(|index| {
        frame.child_pubkey(0, index).unwrap().to_vec()
    })];
    let evidence = morph_core::encode_factory_materialisation_public_witness(
        frame.intent().as_bytes(),
        &factory_auth(&digest, 2),
        &keys,
    )
    .unwrap();
    let signed = |data: &[u8], evidence: &[u8]| {
        let input = [factory::FACTORY_COOPERATIVE_MAGIC.as_slice(), data].concat();
        tx.as_advanced_builder()
            .set_witnesses(vec![
                WitnessArgs::new_builder()
                    .input_type(Some(Bytes::from(input)).pack())
                    .output_type(Some(Bytes::copy_from_slice(evidence)).pack())
                    .build()
                    .as_bytes()
                    .pack(),
            ])
            .build()
    };
    let vm = &fixture.template.context;
    assert!(vm.verify_tx(tx, MAX_CYCLES).is_err());
    vm.verify_tx(&signed(&data, &evidence), MAX_CYCLES).unwrap();
    let mut altered = base.fields();
    altered.state_root = [28; 32];
    assert!(
        vm.verify_tx(&signed(&altered.encode().unwrap(), &evidence), MAX_CYCLES)
            .is_err()
    );
    assert!(vm.verify_tx(&signed(&data, &raw), MAX_CYCLES).is_err());
}

#[test]
#[ignore = "requires make build-contracts"]
fn factory_multi_asset_maximum_script_profile_has_a_measured_cycle_bound() {
    let fixture = build_factory_profile(8, false, 4, true, 16, true);
    let cycles = fixture
        .template
        .context
        .verify_tx(&fixture.materialisation, 70_000_000)
        .expect("maximum-script Factory materialisation");
    assert!(cycles < 53_000_000);
    assert!(fixture.materialisation.data().as_slice().len() <= 54_000);
    eprintln!(
        "Factory maximum scripts assets=8 children=4 participants=16 cycles={cycles} bytes={}",
        fixture.materialisation.data().as_slice().len()
    );
}

// Re-sign the new raw transaction so physical-boundary tests cannot pass merely
// because the original transaction commitment no longer matches.
fn reauthorise(f: &FactoryFixture, tx: TransactionView) -> TransactionView {
    let mut plan = f.plan.clone();
    plan.transaction_hash = tx.hash().unpack();
    for child in &mut plan.children {
        for p in &mut child.recovery.outpoints {
            p.tx_hash = plan.transaction_hash;
        }
        child.recovery.state.vault_outpoint_set_root =
            multi_asset_outpoint_commitment(&child.recovery.manifest, &child.recovery.outpoints)
                .unwrap();
        signed(&mut child.recovery);
    }
    let frame = plan
        .encode_witness(
            &members(f.n),
            &factory_auth(&plan.signing_digest().unwrap(), f.n),
        )
        .unwrap();
    tx.as_advanced_builder()
        .set_witnesses(vec![
            WitnessArgs::new_builder()
                .output_type(Some(Bytes::from(frame)).pack())
                .build()
                .as_bytes()
                .pack(),
        ])
        .build()
}

#[test]
#[ignore = "requires make build-contracts"]
fn factory_multi_asset_rejects_physical_changes_even_with_fresh_all_member_approval() {
    let f = build_factory_profile(2, false, 1, true, 3, false);
    // Carrier and Vault capacity cannot leak into fees or another output.
    for index in [
        0,
        1,
        f.plan.children[0].state_output_index as usize,
        f.plan.children[0].state_output_index as usize + 1,
    ] {
        let mut outputs: Vec<_> = f.materialisation.outputs().into_iter().collect();
        let capacity: u64 = outputs[index].capacity().unpack();
        outputs[index] = outputs[index]
            .clone()
            .as_builder()
            .capacity(capacity - 1)
            .build();
        let changed = f
            .materialisation
            .as_advanced_builder()
            .set_outputs(outputs)
            .build();
        let changed = reauthorise(&f, changed);
        assert!(
            f.template.context.verify_tx(&changed, 70_000_000).is_err(),
            "capacity index {index}"
        );
    }
    let mut inputs: Vec<_> = f.materialisation.inputs().into_iter().collect();
    inputs.swap(1, 2);
    let changed = reauthorise(
        &f,
        f.materialisation
            .as_advanced_builder()
            .set_inputs(inputs)
            .build(),
    );
    assert!(f.template.context.verify_tx(&changed, 70_000_000).is_err());
    let mut data: Vec<_> = f.materialisation.outputs_data().into_iter().collect();
    let index = f.plan.children[0].state_output_index as usize + 1;
    data[index] = xudt_amount_data(1).pack();
    let changed = reauthorise(
        &f,
        f.materialisation
            .as_advanced_builder()
            .set_outputs_data(data)
            .build(),
    );
    assert!(f.template.context.verify_tx(&changed, 70_000_000).is_err());
}

#[test]
#[ignore = "requires make build-contracts"]
fn factory_multi_asset_metadata_update_preserves_custody_and_requires_all_members() {
    let mut f = build_factory_profile(2, false, 1, true, 3, false);
    assert_eq!(f.factory_vault_lock.as_slice(), f.plan.factory_vault_lock);
    let mut fields = f.header;
    fields.update_number += 1;
    fields.state_root = [23; 32];
    let raw = fields.encode().unwrap();
    let digest = factory::FactoryMultiAssetStateHeader::parse(&raw)
        .unwrap()
        .signing_digest();
    let tx = f.template.context.complete_tx(
        TransactionBuilder::default()
            .input(
                CellInput::new_builder()
                    .previous_output(point(&f.active, 0))
                    .build(),
            )
            .output(state_cell(
                f.plan.factory_carrier_capacity,
                &f.factory_state_lock,
                &f.factory_type,
            ))
            .output_data(Bytes::from(raw.to_vec()).pack())
            .witness(fs_witness(
                factory::FACTORY_STATE_WITNESS_UPDATE,
                &f.plan.source,
                &f.plan.source_outpoints,
                &factory_auth(&digest, f.n),
            ))
            .build(),
    );
    let digest = factory::FactoryMultiAssetStateHeader::parse(&raw)
        .unwrap()
        .update_signing_digest(&tx.hash().unpack())
        .unwrap();
    let tx = tx
        .as_advanced_builder()
        .set_witnesses(vec![
            fs_witness(
                factory::FACTORY_STATE_WITNESS_UPDATE,
                &f.plan.source,
                &f.plan.source_outpoints,
                &factory_auth(&digest, f.n),
            )
            .pack(),
        ])
        .build();
    f.template.context.verify_tx(&tx, MAX_CYCLES).unwrap();
    let header_only = factory::FactoryMultiAssetStateHeader::parse(&raw)
        .unwrap()
        .signing_digest();
    let old = tx
        .as_advanced_builder()
        .set_witnesses(vec![
            fs_witness(
                factory::FACTORY_STATE_WITNESS_UPDATE,
                &f.plan.source,
                &f.plan.source_outpoints,
                &factory_auth(&header_only, f.n),
            )
            .pack(),
        ])
        .build();
    rejects(&f.template.context, &old, &[24]);
    let args = WitnessArgs::from_slice(&tx.witnesses().get(0).unwrap().raw_data()).unwrap();
    let mut frame = args.input_type().to_opt().unwrap().raw_data().to_vec();
    frame[8..10].copy_from_slice(&1u16.to_le_bytes());
    let old = args
        .as_builder()
        .input_type(Some(Bytes::from(frame)).pack())
        .build();
    let old = tx
        .as_advanced_builder()
        .set_witnesses(vec![old.as_bytes().pack()])
        .build();
    rejects(&f.template.context, &old, &[69]);
    let short = tx
        .as_advanced_builder()
        .set_witnesses(vec![
            fs_witness(
                factory::FACTORY_STATE_WITNESS_UPDATE,
                &f.plan.source,
                &f.plan.source_outpoints,
                &factory_auth(&digest, f.n - 1),
            )
            .pack(),
        ])
        .build();
    assert!(f.template.context.verify_tx(&short, MAX_CYCLES).is_err());
}

#[test]
#[ignore = "requires make build-contracts"]
fn factory_multi_asset_child_uses_private_exit_after_parent_retirement() {
    let mut f = build_factory_profile(2, false, 1, false, 2, false);
    verify_child_private_exit(&mut f);
}
fn verify_child_private_exit(f: &mut FactoryFixture) {
    f.template
        .context
        .verify_tx(&f.materialisation, 70_000_000)
        .unwrap();
    materialise(&mut f.template.context, &f.materialisation);
    let child = &f.plan.children[0];
    let package = child.recovery.clone();
    let index = child.state_output_index as usize;
    let mut active = package.clone();
    active.state.header.phase = Phase::Active;
    active.state.header.state_number = 0;
    let mut builder = TransactionBuilder::default()
        .input(
            CellInput::new_builder()
                .previous_output(point(&f.materialisation, index))
                .build(),
        )
        .output(f.materialisation.outputs().get(index).unwrap())
        .output_data(Bytes::from(active.state.encode().unwrap().to_vec()).pack())
        .witness(evidence(&active, false));
    for p in &package.outpoints {
        builder = builder.cell_dep(
            CellDep::new_builder()
                .out_point(
                    OutPoint::new_builder()
                        .tx_hash(p.tx_hash.pack())
                        .index(p.index)
                        .build(),
                )
                .build(),
        );
    }
    let activation = f.template.context.complete_tx(builder.build());
    f.template
        .context
        .verify_tx(&activation, MAX_CYCLES)
        .unwrap();
    materialise(&mut f.template.context, &activation);
    let publication = f.template.context.complete_tx(
        TransactionBuilder::default()
            .input(
                CellInput::new_builder()
                    .previous_output(point(&activation, 0))
                    .build(),
            )
            .output(activation.outputs().get(0).unwrap())
            .output_data(Bytes::from(package.state.encode().unwrap().to_vec()).pack())
            .witness(evidence(&package, true))
            .build(),
    );
    f.template
        .context
        .verify_tx(&publication, MAX_CYCLES)
        .unwrap();
    materialise(&mut f.template.context, &publication);
    f.template.state_type = Script::from_slice(&package.scripts.state_type).unwrap();
    f.template.state_lock = Script::from_slice(&package.scripts.state_lock).unwrap();
    f.template.vault_lock = Script::from_slice(&package.scripts.vault_lock).unwrap();
    f.template.package = package;
    f.template.supersede = publication;
    let exit = finalise(&mut f.template);
    f.template.context.verify_tx(&exit, MAX_CYCLES).unwrap();
}

// Changing recipients changes the actual creation header and raw transaction.
// Rebuild both independent child exits before obtaining a fresh parent vote.
fn child_parties(
    plan: &mut FactoryMultiAssetMaterialisation,
    transaction: TransactionView,
    keys: &[SigningKey; 2],
) -> TransactionView {
    let mut keys = keys.clone();
    keys.sort_by_key(pubkey);
    let public = keys.each_ref().map(pubkey);
    let mut data = transaction.outputs_data().into_iter().collect::<Vec<_>>();
    for child in &mut plan.children {
        child.recovery.state.header.participants_commitment =
            participants_commitment(2, &[&public[0], &public[1]]);
        let mut creation = child.recovery.state.clone();
        creation.header.phase = Phase::Active;
        creation.header.state_number = 0;
        creation.vault_outpoint_set_root = [0; 32];
        data[child.state_output_index as usize] =
            Bytes::from(creation.encode().unwrap().to_vec()).pack();
    }
    let transaction = transaction
        .as_advanced_builder()
        .set_outputs_data(data)
        .build();
    plan.transaction_hash = transaction.hash().unpack();
    for child in &mut plan.children {
        for point in &mut child.recovery.outpoints {
            point.tx_hash = plan.transaction_hash;
        }
        child.recovery.state.vault_outpoint_set_root =
            multi_asset_outpoint_commitment(&child.recovery.manifest, &child.recovery.outpoints)
                .unwrap();
        let digest = child.recovery.state.signing_digest().unwrap();
        child.recovery.authorization = StateAuthorization {
            threshold: 2,
            signatures: keys
                .iter()
                .map(|key| ParticipantSignature {
                    pubkey_sec1: pubkey(key).to_vec(),
                    signature: signature(key, &digest).to_vec(),
                })
                .collect(),
        };
    }
    transaction
}

#[test]
#[ignore = "requires make build-contracts"]
fn factory_multi_asset_materialises_outside_parties_with_independent_private_exits() {
    let mut fixture = build_factory_profile(1, true, 1, false, 2, false);
    let keys = [signing_key(9), signing_key(10)];
    let transaction = child_parties(&mut fixture.plan, fixture.materialisation.clone(), &keys);
    let frame = fixture
        .plan
        .encode_witness(
            &members(fixture.n),
            &factory_auth(&fixture.plan.signing_digest().unwrap(), fixture.n),
        )
        .unwrap();
    fixture.materialisation = transaction
        .as_advanced_builder()
        .set_witnesses(vec![
            WitnessArgs::new_builder()
                .output_type(Some(Bytes::from(frame)).pack())
                .build()
                .as_bytes()
                .pack(),
        ])
        .build();
    verify_child_private_exit(&mut fixture);
}

#[test]
#[ignore = "requires make build-contracts"]
fn factory_multi_asset_retained_custody_reactivates_and_rejects_noncanonical_deps() {
    let mut f = build_factory_profile(2, false, 1, true, 3, false);
    materialise(&mut f.template.context, &f.materialisation);
    let manifest = f.plan.retained.as_ref().unwrap();
    let mut raw = f
        .materialisation
        .outputs_data()
        .get(0)
        .unwrap()
        .raw_data()
        .to_vec();
    let points = (0..manifest.vaults.len())
        .map(|i| MultiAssetOutPoint {
            tx_hash: f.materialisation.hash().unpack(),
            index: 1 + i as u32,
        })
        .collect::<Vec<_>>();
    raw[270..302].copy_from_slice(&multi_asset_outpoint_commitment(manifest, &points).unwrap());
    let mut builder = TransactionBuilder::default()
        .input(
            CellInput::new_builder()
                .previous_output(point(&f.materialisation, 0))
                .build(),
        )
        .output(f.materialisation.outputs().get(0).unwrap())
        .output_data(Bytes::from(raw).pack())
        .witness(fs_witness(
            factory::FACTORY_STATE_WITNESS_ACTIVATE,
            manifest,
            &points,
            &[],
        ));
    for i in 0..points.len() {
        builder = builder.cell_dep(
            CellDep::new_builder()
                .out_point(point(&f.materialisation, 1 + i))
                .build(),
        );
    }
    let tx = f.template.context.complete_tx(builder.build());
    f.template.context.verify_tx(&tx, MAX_CYCLES).unwrap();
    let mut deps: Vec<_> = tx.cell_deps().into_iter().collect();
    deps.swap(0, 1);
    let changed = tx.as_advanced_builder().set_cell_deps(deps).build();
    assert!(f.template.context.verify_tx(&changed, MAX_CYCLES).is_err());
}

#[test]
#[ignore = "requires make build-contracts"]
fn factory_multi_asset_root_approval_cannot_reprice_the_transaction() {
    let f = build_factory_profile(2, false, 1, false, 2, false);
    let mut outputs: Vec<_> = f.root.outputs().into_iter().collect();
    let index = outputs.len() - 1;
    let capacity: u64 = outputs[index].capacity().unpack();
    outputs[index] = outputs[index]
        .clone()
        .as_builder()
        .capacity(capacity - 1)
        .build();
    let changed = f.root.as_advanced_builder().set_outputs(outputs).build();
    assert!(f.template.context.verify_tx(&changed, MAX_CYCLES).is_err());
}

#[path = "factory_multi_asset_reduced.rs"]
mod reduced;
