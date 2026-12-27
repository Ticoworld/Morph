use super::*;
use ckb_testtool::ckb_types::core::Capacity;

const CKB: u64 = 100_000_000;
const TOTAL: u64 = 500 * CKB;
const AMOUNTS: [u64; 3] = [225 * CKB, 200 * CKB, 75 * CKB];
const KEYS: [u8; 3] = [7, 9, 11];
type Record = [u8; factory::FACTORY_CLAIM_REGISTRY_RECORD_LEN];

struct Scenario {
    live: Context,
    state: TransactionView,
    vault: TransactionView,
    manifest: MultiAssetManifest,
    locks: [Script; 3],
    fee_lock: Script,
    before: Vec<u8>,
}

fn setup() -> Scenario {
    let mut live = Context::default();
    let locks = [0x81, 0x91, 0xa1]
        .map(|tag| deploy_always_success_with_args(&mut live, Bytes::from(vec![tag])));
    let before = claim_registry_two_settled(
        [0x11; 32],
        locks[0].calc_script_hash().unpack(),
        &signing_key(KEYS[0]),
        300 * CKB,
        0,
        [0x22; 32],
        locks[1].calc_script_hash().unpack(),
        &signing_key(KEYS[1]),
        200 * CKB,
        0,
    );
    let fixture = build_factory_profile_with_delay_and_claim(
        0,
        true,
        1,
        false,
        2,
        false,
        None,
        Some(ROOTS[0]),
        None,
        Some((before.clone(), TOTAL, 2)),
        None,
        None,
        true,
        1,
    );
    for (point, (cell, data)) in &fixture.template.context.cells {
        live.create_cell_with_out_point(point.clone(), cell.clone(), data.clone());
    }
    for tx in [&fixture.root, &fixture.active] {
        for index in 0..tx.outputs().len() {
            live.cells.remove(&point(tx, index)).unwrap();
        }
        verify_outputs(tx);
        apply(&mut live, tx, FEE, "fund or activate Factory");
    }
    let manifest = fixture.plan.source.clone();
    assert_eq!(manifest.vaults[0].value.business_ckb, TOTAL);
    assert_eq!(manifest.vaults[0].value.reserve, 400 * CKB);
    Scenario {
        live,
        state: fixture.active,
        vault: fixture.root,
        manifest,
        locks,
        fee_lock: fixture.template.locks[0].clone(),
        before,
    }
}

fn records(s: &Scenario, quantities: [u64; 3]) -> [Record; 3] {
    let before = factory::FactoryClaimRegistry::parse(&s.before).unwrap();
    let mut alice: Record = before.record(0).unwrap().try_into().unwrap();
    let mut bob: Record = before.record(1).unwrap().try_into().unwrap();
    let mut carol = [0; factory::FACTORY_CLAIM_REGISTRY_RECORD_LEN];
    carol[..32].fill(0x33);
    carol[32..64].copy_from_slice(s.locks[2].calc_script_hash().as_slice());
    carol[64..97].copy_from_slice(&pubkey(&signing_key(KEYS[2])));
    for (record, amount) in [&mut alice, &mut bob, &mut carol]
        .into_iter()
        .zip(quantities)
    {
        record[97..105].copy_from_slice(&amount.to_le_bytes());
    }
    [alice, bob, carol]
}

fn transfer(s: &mut Scenario, after: &[u8], signer: Option<u8>, fee: OutPoint) -> TransactionView {
    let source = data(&s.state, 0);
    let source = factory::FactoryMultiAssetStateHeader::parse(&source).unwrap();
    let mut fields = source.fields();
    fields.update_number += 1;
    let registry = factory::FactoryClaimRegistry::parse(after).unwrap();
    let output = fields
        .encode_with_claim_registry(
            &ROOTS[0],
            &registry.commitment(),
            registry.aggregate().unwrap(),
            registry.count() as u8,
        )
        .unwrap();
    let body = s.live.complete_tx(
        TransactionBuilder::default()
            .input(CellInput::new(point(&s.state, 0), 0))
            .input(CellInput::new(fee, 0))
            .cell_dep(CellDep::new_builder().out_point(point(&s.vault, 1)).build())
            .output(s.state.outputs().get(0).unwrap())
            .output_data(Bytes::from(output).pack())
            .output(fee_change(&s.fee_lock))
            .output_data(Bytes::new().pack())
            .build(),
    );
    let mut frame = factory::PORTABLE_PARTIAL_TRANSFER_MAGIC.to_vec();
    frame.extend_from_slice(&[0, 2]);
    frame.extend_from_slice(&s.before);
    frame.extend_from_slice(after);
    frame.extend_from_slice(&s.manifest.encode().unwrap());
    let type_hash = s
        .state
        .outputs()
        .get(0)
        .unwrap()
        .type_()
        .to_opt()
        .unwrap()
        .calc_script_hash()
        .unpack();
    let digest = factory::portable_partial_transfer_digest(&type_hash, &source, &frame);
    let auth = signer
        .map(|seed| signature(&signing_key(seed), &digest))
        .unwrap_or([0; 64]);
    frame.extend_from_slice(&auth);
    output_witness(&body, frame.into())
}

fn occupied(output: &CellOutput, data_len: usize) -> u64 {
    output
        .occupied_capacity(Capacity::bytes(data_len).unwrap())
        .unwrap()
        .as_u64()
}

fn verify_outputs(tx: &TransactionView) {
    for (cell, bytes) in tx.outputs_with_data_iter() {
        assert!(u64::from(cell.capacity()) >= occupied(&cell, bytes.len()));
    }
}

fn reject(s: &Scenario, candidate: &TransactionView, error: ScriptError, label: &str) {
    assert!(
        candidate
            .input_pts_iter()
            .all(|p| s.live.get_cell(&p).is_some())
    );
    let rejected = s.live.verify_tx(candidate, 200_000_000).unwrap_err();
    let script = rejected
        .root_cause()
        .downcast_ref::<ckb_testtool::ckb_script::TransactionScriptError>()
        .unwrap();
    assert!(
        matches!(script.script_error(),
        ckb_testtool::ckb_script::ScriptError::ValidationFailure(_, code) if *code == error as i8),
        "{label}: {rejected}"
    );
    eprintln!("{label}: {error:?}");
}

#[test]
#[ignore = "requires built RISC-V scripts"]
fn factory_partial_transfer_rejects_unauthorized_or_nonconserving_updates() {
    let mut s = setup();
    let fee = fee_cell(&mut s.live, &s.fee_lock);
    for (quantities, signer, error, label) in [
        (
            AMOUNTS,
            None,
            ScriptError::ParticipantWitnessEncoding,
            "missing Alice authorization",
        ),
        (
            AMOUNTS,
            Some(KEYS[1]),
            ScriptError::ParticipantWitnessEncoding,
            "Bob signature cannot authorize Alice",
        ),
        (
            [CKB, 198 * CKB, 301 * CKB],
            Some(KEYS[0]),
            ScriptError::FactoryMultiAssetPartitionMismatch,
            "overspend Alice while total still matches",
        ),
        (
            [224 * CKB, 201 * CKB, 75 * CKB],
            Some(KEYS[0]),
            ScriptError::FactoryMultiAssetPartitionMismatch,
            "change unrelated Bob while total still matches",
        ),
        (
            [225 * CKB, 200 * CKB, 76 * CKB],
            Some(KEYS[0]),
            ScriptError::FactoryMultiAssetPartitionMismatch,
            "inflate outstanding liability",
        ),
    ] {
        let after = factory::encode_claim_registry(&records(&s, quantities)).unwrap();
        let candidate = transfer(&mut s, &after, signer, fee.clone());
        reject(&s, &candidate, error, label);
    }
    let after = factory::encode_claim_registry(&records(&s, AMOUNTS)).unwrap();
    s.manifest.vaults[0].value.business_ckb -= 1;
    let candidate = transfer(&mut s, &after, Some(KEYS[0]), fee);
    reject(
        &s,
        &candidate,
        ScriptError::FactoryMultiAssetPartitionMismatch,
        "substitute backing manifest while bound Vault stays live",
    );
}

#[test]
#[ignore = "requires built RISC-V scripts"]
fn factory_partial_transfer_preserves_bound_vault_and_recovers_all_claims() {
    let mut s = setup();
    let vault_point = point(&s.vault, 1);
    let vault_cell = s.live.get_cell(&vault_point).unwrap();
    let initial_state = data(&s.state, 0);
    let original = factory::FactoryMultiAssetStateHeader::parse(&initial_state).unwrap();
    // Prepare a valid old exact roster update before the owner transfer wins.
    let old_update = governed(
        &mut s.live,
        &s.state,
        &vault_point,
        &s.manifest,
        &s.before,
        0,
        [0x71; 32],
    );
    s.live.verify_tx(&old_update, 200_000_000).unwrap();
    let mut vote_fields = original.fields();
    vote_fields.phase = factory::FactoryPhase::Challenging;
    vote_fields.update_number += 100;
    let before = factory::FactoryClaimRegistry::parse(&s.before).unwrap();
    let target = vote_fields
        .encode_with_claim_registry(&ROOTS[0], &before.commitment(), TOTAL, before.count() as u8)
        .unwrap();
    let authority = s
        .state
        .outputs()
        .get(0)
        .unwrap()
        .type_()
        .to_opt()
        .unwrap()
        .calc_script_hash()
        .unpack();
    let digest = factory::FactoryMultiAssetStateHeader::parse(&target)
        .unwrap()
        .dispute_vote_digest(&authority)
        .unwrap();
    let vote = fs_witness(
        factory::FACTORY_STATE_WITNESS_PUBLISH_VOTE,
        &s.manifest,
        &[MultiAssetOutPoint {
            tx_hash: vault_point.tx_hash().unpack(),
            index: vault_point.index().unpack(),
        }],
        &factory_auth_at(&digest, 2, 1),
    );
    let mut registry = factory::encode_claim_registry(&records(&s, AMOUNTS)).unwrap();
    let fee = fee_cell(&mut s.live, &s.fee_lock);
    let tx = transfer(&mut s, &registry, Some(KEYS[0]), fee);
    verify_outputs(&tx);
    apply(&mut s.live, &tx, FEE, "Alice transfers 75 CKB to Carol");
    eprintln!(
        "partial transfer bytes={} state occupied={} Vault occupied={}",
        tx.data().as_slice().len(),
        occupied(&tx.outputs().get(0).unwrap(), data(&tx, 0).len()),
        occupied(&vault_cell.0, vault_cell.1.len())
    );
    assert_eq!(s.live.get_cell(&vault_point), Some(vault_cell.clone()));
    assert_eq!(tx.outputs().len(), 2);
    assert_eq!(tx.cell_deps().get(0).unwrap().out_point(), vault_point);
    assert!(!tx.input_pts_iter().any(|p| p == vault_point));
    let output = data(&tx, 0);
    let transferred = factory::FactoryMultiAssetStateHeader::parse(&output).unwrap();
    assert_eq!(original.outpoint_root(), transferred.outpoint_root());
    assert_eq!(
        original.participants_commitment(),
        transferred.participants_commitment()
    );
    assert_eq!(transferred.claim_registry_outstanding(), Some(TOTAL));
    let committed = factory::FactoryClaimRegistry::parse(&registry).unwrap();
    assert_eq!(
        [0, 1, 2].map(|index| read_u64(committed.record(index).unwrap(), 97)),
        AMOUNTS
    );

    assert!(
        s.live
            .get_cell(&old_update.input_pts_iter().next().unwrap())
            .is_none()
    );
    let rebased = old_update
        .as_advanced_builder()
        .set_inputs(vec![CellInput::new(point(&tx, 0), 0)])
        .build();
    reject(
        &s,
        &rebased,
        ScriptError::FactoryMultiAssetPartitionMismatch,
        "prior roster update rewrapped against new State",
    );
    let rollback = governed(
        &mut s.live,
        &tx,
        &vault_point,
        &s.manifest,
        &s.before,
        0,
        [0x72; 32],
    );
    reject(
        &s,
        &rollback,
        ScriptError::FactoryMultiAssetPartitionMismatch,
        "fresh higher roster update carrying the stale registry",
    );
    let portable_vote = rollback
        .as_advanced_builder()
        .set_outputs_data(vec![Bytes::from(target).pack()])
        .set_witnesses(vec![vote.pack()])
        .build();
    reject(
        &s,
        &portable_vote,
        ScriptError::FactoryMultiAssetPartitionMismatch,
        "older roster certificate is outside the opt-in profile",
    );
    s.state = governed(
        &mut s.live,
        &tx,
        &vault_point,
        &s.manifest,
        &registry,
        0,
        [0x73; 32],
    );
    apply(
        &mut s.live,
        &s.state,
        0,
        "governance preserves Alice Bob and Carol",
    );
    assert_eq!(s.live.get_cell(&vault_point), Some(vault_cell));

    // A previous ownership state is stale even with a new signature and fee.
    let new_fee = fee_cell(&mut s.live, &s.fee_lock);
    let replay = transfer(&mut s, &registry, Some(KEYS[0]), new_fee);
    reject(
        &s,
        &replay,
        ScriptError::FactoryMultiAssetPartitionMismatch,
        "stale ownership preimage",
    );
    for index in [2, 0, 1] {
        let after = paid_record(&registry, index, AMOUNTS[index]);
        let mut next_manifest = s.manifest.clone();
        next_manifest.vaults[0].value.business_ckb -= AMOUNTS[index];
        let withdrawal = build_registry_withdrawal(
            &mut s.live,
            &s.vault.outputs().get(1).unwrap().lock(),
            (&s.state, 0),
            (&s.vault, 1),
            ROOTS[0],
            &registry,
            &after,
            &s.manifest,
            &next_manifest,
            index as u16,
            &s.locks[index],
            &signing_key(KEYS[index]),
            AMOUNTS[index],
        );
        verify_outputs(&withdrawal);
        apply(
            &mut s.live,
            &withdrawal,
            0,
            ["Alice withdraws", "Bob withdraws", "Carol withdraws"][index],
        );
        let payout = withdrawal.outputs().get(2).unwrap();
        assert_eq!(payout.lock(), s.locks[index]);
        assert_eq!(u64::from(payout.capacity()), AMOUNTS[index]);
        assert_eq!(
            u64::from(withdrawal.outputs().get(1).unwrap().capacity()),
            next_manifest.vaults[0].value.business_ckb + 400 * CKB
        );
        eprintln!(
            "withdrawal bytes={} payout occupied={} residual business={}",
            withdrawal.data().as_slice().len(),
            occupied(&payout, 0),
            next_manifest.vaults[0].value.business_ckb
        );
        s.state = bind(&mut s.live, &withdrawal, 0, 1, &next_manifest);
        apply(&mut s.live, &s.state, 0, "bind remaining Vault");
        s.vault = withdrawal;
        s.manifest = next_manifest;
        registry = after;
    }
    assert_eq!(s.manifest.vaults[0].value.business_ckb, 0);
    let members = [0xb1, 0xb2]
        .map(|tag| deploy_always_success_with_args(&mut s.live, Bytes::from(vec![tag])));
    let (body, terms) = reserve_exit(
        &mut s.live,
        (&s.state, &s.vault),
        &s.manifest,
        &registry,
        &s.fee_lock,
        &members,
    );
    let retired = approve_exit(&body, &terms, 1);
    verify_outputs(&retired);
    apply(&mut s.live, &retired, FEE, "terminal reserve exit");
    assert_eq!(
        u64::from(retired.outputs().get(0).unwrap().capacity()),
        200 * CKB
    );
    assert_eq!(
        u64::from(retired.outputs().get(1).unwrap().capacity()),
        200 * CKB
    );
    assert_eq!(
        u64::from(retired.outputs().get(2).unwrap().capacity()),
        CELL_CAPACITY
    );
    eprintln!("retirement bytes={}", retired.data().as_slice().len());
}
