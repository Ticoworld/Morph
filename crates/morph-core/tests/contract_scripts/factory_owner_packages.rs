use super::*;
use ckb_testtool::ckb_types::packed::Transaction;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    env,
    fs::{self, File, OpenOptions},
    io::{BufReader, BufWriter, Write},
    path::{Path, PathBuf},
    process::{self, Command},
    result::Result,
    time::{SystemTime, UNIX_EPOCH},
};

#[path = "factory_changed_inputs.rs"]
mod changed_inputs;

const VERSION: u8 = 1;
const STAGES: [&str; 7] = [
    "vote_a",
    "vote_b",
    "select_a",
    "select_b",
    "joint",
    "withdraw_bob",
    "withdraw_alice",
];
const ALICE_FILE: &str = "alice.json";
const BOB_FILE: &str = "bob.json";
const CHAIN_FILE: &str = "synthetic-chain.json";
const CHAIN_AFTER_A: &str = "synthetic-chain-after-a.json";
const RESTART_TEST: &str = "multi_asset::factory::preauthorized_completion::owner_packages::factory_owner_packages_survive_restart";
const WORKER: &str = "MORPH_OWNER_PACKAGE_TEST_WORKER";
const DIRECTORY: &str = "MORPH_OWNER_PACKAGE_TEST_DIRECTORY";

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Owner {
    Alice,
    Bob,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct SavedCell {
    output: String,
    data: String,
}

// Complete packed transactions already contain the registries, manifests and
// approvals in their witnesses. External cells are evidence, not live inputs.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct OwnerPackage {
    version: u8,
    owner: Owner,
    transactions: BTreeMap<String, String>,
    external_cells: BTreeMap<String, SavedCell>,
}

struct LoadedPackage {
    transactions: [TransactionView; 7],
    external_cells: BTreeMap<String, SavedCell>,
}

#[derive(Debug, thiserror::Error)]
enum SubmitError {
    #[error(
        "{stage}: invalid capacity balance or unexpected fee (expected {expected_fee} shannons)"
    )]
    Capacity {
        stage: &'static str,
        expected_fee: u64,
    },
    #[error("{stage}: unavailable {kind} {outpoint}")]
    Unavailable {
        stage: &'static str,
        kind: &'static str,
        outpoint: OutPoint,
    },
    #[error("{stage}: VM rejected live transaction: {source}")]
    Rejected {
        stage: &'static str,
        source: ckb_testtool::ckb_error::Error,
    },
}

fn check_live(
    context: &Context,
    stage: &'static str,
    tx: &TransactionView,
) -> Result<(), SubmitError> {
    for (kind, outpoints) in [
        ("input", tx.input_pts_iter().collect::<Vec<_>>()),
        (
            "cell dependency",
            tx.cell_deps_iter().map(|dep| dep.out_point()).collect(),
        ),
    ] {
        for outpoint in outpoints {
            if !context.cells.contains_key(&outpoint) {
                return Err(SubmitError::Unavailable {
                    stage,
                    kind,
                    outpoint,
                });
            }
        }
    }
    Ok(())
}

fn verify_and_consume(
    context: &mut Context,
    stage: &'static str,
    tx: &TransactionView,
    expected_fee: u64,
) -> Result<u64, SubmitError> {
    check_live(context, stage, tx)?;
    let capacity = tx.input_pts_iter().try_fold(0u64, |sum, point| {
        sum.checked_add(u64::from(context.cells[&point].0.capacity()))
    });
    let fee = capacity.and_then(|input| input.checked_sub(tx.outputs_capacity().ok()?.as_u64()));
    if fee != Some(expected_fee) {
        return Err(SubmitError::Capacity {
            stage,
            expected_fee,
        });
    }
    let cycles = context
        .verify_tx(tx, 200_000_000)
        .map_err(|source| SubmitError::Rejected { stage, source })?;
    for outpoint in tx.input_pts_iter() {
        assert!(context.cells.remove(&outpoint).is_some());
    }
    materialise(context, tx);
    Ok(cycles)
}

fn submit(
    context: &mut Context,
    stage: &'static str,
    tx: &TransactionView,
    expected_fee: u64,
) -> Result<(), SubmitError> {
    let cycles = verify_and_consume(context, stage, tx, expected_fee)?;
    eprintln!(
        "{stage} tx={:#x} cycles={cycles} fee_shannons={expected_fee}",
        tx.hash()
    );
    Ok(())
}

fn preflight_package(
    live: &Context,
    txs: &[TransactionView; 7],
    first: usize,
) -> Result<(), SubmitError> {
    let mut preview = live.clone();
    for (i, (stage, tx)) in STAGES.into_iter().zip(txs).enumerate().skip(first) {
        verify_and_consume(&mut preview, stage, tx, if i < 5 { FEE } else { 0 })?;
    }
    Ok(())
}

fn transactions(prepared: PreparedCompletion) -> [TransactionView; 7] {
    let PreparedCompletion {
        votes: [vote_a, vote_b],
        selections: [select_a, select_b],
        settlement,
        withdrawals: [withdraw_bob, withdraw_alice],
    } = prepared;
    [
        vote_a,
        vote_b,
        select_a,
        select_b,
        settlement,
        withdraw_bob,
        withdraw_alice,
    ]
}

fn external_points(txs: &[TransactionView; 7]) -> Result<BTreeMap<String, OutPoint>, String> {
    let mut created = BTreeSet::new();
    let mut spent = BTreeSet::new();
    let mut external = BTreeMap::new();
    let hashes: BTreeSet<_> = txs
        .iter()
        .map(|tx| hex::encode(tx.hash().as_slice()))
        .collect();
    for (stage, tx) in STAGES.into_iter().zip(txs) {
        if !tx.header_deps().is_empty() {
            return Err(format!(
                "{stage}: unexpected header dependency in this fixture"
            ));
        }
        for dep in tx.cell_deps_iter() {
            if u8::from(dep.dep_type()) != 0 {
                return Err(format!("{stage}: expected a direct cell dependency"));
            }
        }
        for (is_input, p) in tx
            .input_pts_iter()
            .map(|p| (true, p))
            .chain(tx.cell_deps_iter().map(|dep| (false, dep.out_point())))
        {
            let id = hex::encode(p.as_slice());
            if spent.contains(&id) {
                return Err(format!("{stage}: referenced a previously spent cell {p}"));
            }
            if !created.contains(&id) {
                if hashes.contains(&hex::encode(p.tx_hash().as_slice())) {
                    return Err(format!("{stage}: invalid or forward package outpoint {p}"));
                }
                external.insert(id.clone(), p);
            }
            if is_input {
                spent.insert(id);
            }
        }
        for index in 0..tx.outputs().len() {
            created.insert(hex::encode(point(tx, index).as_slice()));
        }
    }
    Ok(external)
}

fn saved_cells(
    context: &Context,
    txs: &[TransactionView; 7],
) -> Result<BTreeMap<String, SavedCell>, String> {
    external_points(txs)?
        .into_iter()
        .map(|(id, outpoint)| {
            let (output, data) = context
                .cells
                .get(&outpoint)
                .ok_or_else(|| format!("export: missing external cell {outpoint}"))?;
            Ok((
                id,
                SavedCell {
                    output: hex::encode(output.as_slice()),
                    data: hex::encode(data),
                },
            ))
        })
        .collect()
}

fn bytes(label: &str, encoded: &str) -> Result<Vec<u8>, String> {
    hex::decode(encoded).map_err(|err| format!("{label}: invalid hex: {err}"))
}

fn decode_cell(id: &str, saved: &SavedCell) -> Result<(OutPoint, CellOutput, Bytes), String> {
    let outpoint = OutPoint::from_slice(&bytes("external outpoint", id)?)
        .map_err(|err| format!("external outpoint {id}: {err}"))?;
    let output = CellOutput::from_slice(&bytes("external output", &saved.output)?)
        .map_err(|err| format!("external output {id}: {err}"))?;
    Ok((
        outpoint,
        output,
        bytes("external cell data", &saved.data)?.into(),
    ))
}

fn witness_frame(stage: &str, tx: &TransactionView, output_type: bool) -> Result<Bytes, String> {
    let packed = tx
        .witnesses()
        .get(0)
        .ok_or_else(|| format!("{stage}: missing witness 0"))?;
    let witness = WitnessArgs::from_slice(&packed.raw_data())
        .map_err(|err| format!("{stage}: malformed witness: {err}"))?;
    let frame = if output_type {
        witness.output_type()
    } else {
        witness.input_type()
    };
    frame
        .to_opt()
        .map(|packed| packed.raw_data())
        .ok_or_else(|| format!("{stage}: missing required witness frame"))
}

fn require_points(stage: &str, tx: &TransactionView, expected: &[OutPoint]) -> Result<(), String> {
    let actual: Vec<_> = tx.input_pts_iter().collect();
    if actual.get(..expected.len()) != Some(expected) {
        return Err(format!(
            "{stage}: input outpoints do not match the package transaction chain"
        ));
    }
    Ok(())
}

fn validate_transactions(txs: &[TransactionView; 7]) -> Result<(), String> {
    for (i, (stage, tx)) in STAGES.into_iter().zip(txs).enumerate() {
        let (inputs, outputs) = match i {
            0..=3 => (2, 2),
            4 => (5, 5),
            _ => (2, 3),
        };
        if tx.inputs().len() != inputs || tx.outputs().len() != outputs {
            return Err(format!("{stage}: unexpected transaction shape"));
        }
        let frame = witness_frame(stage, tx, i == 4)?;
        let invalid = |err| format!("{stage}: invalid witness evidence: {err:?}");
        match i {
            0..=3 => {
                let proof =
                    factory::FactoryMultiAssetStateWitness::parse(&frame).map_err(invalid)?;
                let kind = if i < 2 {
                    factory::FACTORY_STATE_WITNESS_PUBLISH_VOTE
                } else {
                    factory::FACTORY_STATE_WITNESS_SELECT
                };
                if proof.kind() != kind {
                    return Err(format!("{stage}: wrong Factory witness role"));
                }
            }
            4 => {
                let proof =
                    factory::FactoryPolicyBatchExchangeWitness::parse(&frame).map_err(invalid)?;
                if !proof.is_joint_settlement() {
                    return Err(format!("{stage}: expected joint settlement witness"));
                }
                for slot in 0..4 {
                    if proof
                        .owner_signature(slot)
                        .map_err(invalid)?
                        .iter()
                        .all(|byte| *byte == 0)
                    {
                        return Err(format!("{stage}: missing owner signature in slot {slot}"));
                    }
                }
            }
            _ => {
                let proof =
                    factory::FactoryClaimRegistryRecoveryWitness::parse(&frame).map_err(invalid)?;
                if proof.signature().iter().all(|byte| *byte == 0) {
                    return Err(format!("{stage}: missing beneficiary signature"));
                }
            }
        }
    }
    let vault = |side: usize| {
        txs[side]
            .cell_deps()
            .get(0)
            .map(|dep| dep.out_point())
            .ok_or_else(|| format!("{}: missing Vault dependency", STAGES[side]))
    };
    for side in 0..2 {
        let selection = &txs[side + 2];
        require_points(STAGES[side + 2], selection, &[point(&txs[side], 0)])?;
        if selection.cell_deps().get(0).map(|dep| dep.out_point()) != Some(vault(side)?) {
            return Err(format!("{}: mismatched Vault dependency", STAGES[side + 2]));
        }
        if u64::from(selection.inputs().get(0).unwrap().since()) != relative_since(DELAY) {
            return Err(format!("{}: wrong relative delay", STAGES[side + 2]));
        }
        require_points(
            STAGES[side + 5],
            &txs[side + 5],
            &[point(&txs[4], side), point(&txs[4], side + 2)],
        )?;
    }
    require_points(
        "joint",
        &txs[4],
        &[point(&txs[2], 0), point(&txs[3], 0), vault(0)?, vault(1)?],
    )
}

impl OwnerPackage {
    fn export(owner: Owner, live: &Context, txs: &[TransactionView; 7]) -> Result<Self, String> {
        Ok(Self {
            version: VERSION,
            owner,
            transactions: STAGES
                .into_iter()
                .zip(txs)
                .map(|(stage, tx)| (stage.to_owned(), hex::encode(tx.data().as_slice())))
                .collect(),
            external_cells: saved_cells(live, txs)?,
        })
    }

    fn load(mut self, owner: Owner) -> Result<LoadedPackage, String> {
        if self.version != VERSION {
            return Err(format!(
                "unsupported owner package version {}",
                self.version
            ));
        }
        if self.owner != owner {
            return Err(format!(
                "owner mismatch: expected {owner:?}, found {:?}",
                self.owner
            ));
        }
        let mut transactions = Vec::with_capacity(STAGES.len());
        for stage in STAGES {
            let encoded = self
                .transactions
                .remove(stage)
                .ok_or_else(|| format!("missing {stage} transaction"))?;
            let tx = Transaction::from_slice(&bytes(stage, &encoded)?)
                .map_err(|err| format!("{stage}: malformed packed transaction: {err}"))?;
            transactions.push(tx.into_view());
        }
        if !self.transactions.is_empty() {
            return Err("unexpected transaction in owner package".to_owned());
        }
        let transactions = transactions.try_into().unwrap();
        validate_transactions(&transactions)?;
        let expected = external_points(&transactions)?;
        for id in expected.keys() {
            let cell = self
                .external_cells
                .get(id)
                .ok_or_else(|| format!("missing external dependency evidence {id}"))?;
            decode_cell(id, cell)?;
        }
        if self.external_cells.len() != expected.len() {
            return Err("unexpected external cell evidence".to_owned());
        }
        Ok(LoadedPackage {
            transactions,
            external_cells: self.external_cells,
        })
    }
}

fn load_chain(path: &Path) -> Result<Context, String> {
    let snapshot: BTreeMap<String, SavedCell> = read_json(path)?;
    let mut context = Context::default();
    for (id, saved) in snapshot {
        let (outpoint, output, data) = decode_cell(&id, &saved)?;
        context.create_cell_with_out_point(outpoint, output, data);
    }
    Ok(context)
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    let file = File::open(path).map_err(|err| format!("{}: {err}", path.display()))?;
    serde_json::from_reader(BufReader::new(file))
        .map_err(|err| format!("{}: {err}", path.display()))
}

fn write_json(path: &Path, value: &impl Serialize) -> Result<(), Box<dyn std::error::Error>> {
    let file = OpenOptions::new().write(true).create_new(true).open(path)?;
    let mut writer = BufWriter::new(file);
    serde_json::to_writer_pretty(&mut writer, value)?;
    writer.write_all(b"\n")?;
    writer.flush()?;
    writer.get_ref().sync_all()?;
    Ok(())
}

fn export_packages(directory: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let (mut live, prepared) = prepare_completion();
    let txs = transactions(prepared);
    let mut snapshot = saved_cells(&live, &txs)?;
    write_json(&directory.join(CHAIN_FILE), &snapshot)?;
    for (owner, name) in [(Owner::Alice, ALICE_FILE), (Owner::Bob, BOB_FILE)] {
        write_json(
            &directory.join(name),
            &OwnerPackage::export(owner, &live, &txs)?,
        )?;
    }
    // The second simulated chain starts at the actual A-only interruption.
    // Keep only the UTXOs used by this fixture, with A's spent inputs removed.
    verify_and_consume(&mut live, "vote_a", &txs[0], FEE)?;
    for input in txs[0].input_pts_iter() {
        snapshot.remove(&hex::encode(input.as_slice())).unwrap();
    }
    let a_vote = point(&txs[0], 0);
    let (output, data) = live.get_cell(&a_vote).unwrap();
    snapshot.insert(
        hex::encode(a_vote.as_slice()),
        SavedCell {
            output: hex::encode(output.as_slice()),
            data: hex::encode(data),
        },
    );
    write_json(&directory.join(CHAIN_AFTER_A), &snapshot)?;
    eprintln!("exported both owner packages in process {}", process::id());
    Ok(())
}

fn replay_package(
    directory: &Path,
    owner: Owner,
    file: &str,
    chain_file: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let package: OwnerPackage = read_json(&directory.join(file))?;
    let LoadedPackage {
        transactions: txs,
        external_cells,
    } = package.load(owner)?;
    let mut live = load_chain(&directory.join(chain_file))?;
    eprintln!(
        "owner={owner:?} replay process={} package={file}",
        process::id()
    );
    // Check retained evidence against the simulated chain, never insert cells
    // into the live view from the owner's copy.
    for (id, expected) in external_cells {
        let (outpoint, output, data) = decode_cell(&id, &expected)?;
        if let Some(actual) = live.cells.get(&outpoint)
            && actual != &(output, data)
        {
            return Err(format!("live cell differs from retained evidence {outpoint}").into());
        }
    }
    let a_vote = point(&txs[0], 0);
    let first = if let Some(actual) = live.get_cell(&a_vote) {
        let expected = (txs[0].outputs().get(0).unwrap(), state_data(&txs[0], 0));
        if actual != expected || txs[0].input_pts_iter().any(|p| live.cells.contains_key(&p)) {
            return Err("inconsistent chain view for the recorded A vote".into());
        }
        eprintln!("owner={owner:?} resumes with exact A vote already live");
        1
    } else {
        0
    };
    preflight_package(&live, &txs, first)?;
    if first == 0 {
        submit(&mut live, STAGES[0], &txs[0], FEE)?;
    }
    assert_live_output(&live, &txs[0], 0);
    assert!(state_header(&state_data(&txs[0], 0)).phase() == factory::FactoryPhase::Challenging);
    let (_, b_open) = live
        .get_cell(&txs[1].inputs().get(0).unwrap().previous_output())
        .unwrap();
    assert!(state_header(&b_open).phase() == factory::FactoryPhase::Open);
    assert!(live.get_cell(&point(&txs[1], 0)).is_none());
    eprintln!("owner={owner:?} interruption reached: A challenging, B open");
    for i in 1..txs.len() {
        if (2..=3).contains(&i) {
            check_live(&live, STAGES[i], &txs[i])?;
            verify_selection_maturity(&live, &txs[i], 98 + i as u64);
        }
        submit(&mut live, STAGES[i], &txs[i], if i < 5 { FEE } else { 0 })?;
    }
    for side in 0..2 {
        let tx = &txs[5 + side];
        let (_, raw) = live.get_cell(&point(tx, 0)).unwrap();
        assert_eq!(
            state_header(&raw).claim_registry_outstanding(),
            Some(OTHER[side])
        );
        let (payout, _) = live.get_cell(&point(tx, 2)).unwrap();
        assert_eq!(u64::from(payout.capacity()), TRADED);
        eprintln!(
            "owner={owner:?} {} payout_shannons={TRADED} residual_business_shannons={}",
            STAGES[5 + side],
            OTHER[side]
        );
    }
    Ok(())
}

fn run_worker(directory: &Path, action: &str) {
    let run = Command::new(env::current_exe().unwrap())
        .args(["--ignored", "--exact", RESTART_TEST, "--nocapture"])
        .env(WORKER, action)
        .env(DIRECTORY, directory)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&run.stdout);
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(
        run.status.success() && stdout.contains("1 passed"),
        "{action}\n{stdout}\n{stderr}"
    );
    eprintln!("{stdout}{stderr}");
}

struct RunDirectory {
    path: PathBuf,
    keep: bool,
}

impl Drop for RunDirectory {
    fn drop(&mut self) {
        if !self.keep {
            for name in [ALICE_FILE, BOB_FILE, CHAIN_FILE, CHAIN_AFTER_A] {
                let _ = fs::remove_file(self.path.join(name));
            }
            let _ = fs::remove_dir(&self.path);
        }
    }
}

#[test]
#[ignore = "requires built RISC-V scripts"]
fn factory_owner_packages_survive_restart() {
    if let Ok(action) = env::var(WORKER) {
        let directory = PathBuf::from(env::var_os(DIRECTORY).expect("fixture directory"));
        match action.as_str() {
            "export" => export_packages(&directory),
            "alice" => replay_package(&directory, Owner::Alice, ALICE_FILE, CHAIN_FILE),
            "bob" => replay_package(&directory, Owner::Bob, BOB_FILE, CHAIN_FILE),
            "alice-after-a" => replay_package(&directory, Owner::Alice, ALICE_FILE, CHAIN_AFTER_A),
            "bob-after-a" => replay_package(&directory, Owner::Bob, BOB_FILE, CHAIN_AFTER_A),
            _ => panic!("unknown fixture worker action {action}"),
        }
        .unwrap();
        return;
    }
    let path = env::var_os("MORPH_OWNER_PACKAGE_OUTPUT");
    let keep = path.is_some();
    let path = path.map(PathBuf::from).unwrap_or_else(|| {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        env::temp_dir().join(format!("morph-owner-packages-{}-{nonce}", process::id()))
    });
    fs::create_dir(&path).expect("use a new directory for the owner package fixture");
    let directory = RunDirectory { path, keep };
    run_worker(&directory.path, "export");
    run_worker(&directory.path, "alice");
    run_worker(&directory.path, "bob");
    run_worker(&directory.path, "alice-after-a");
    run_worker(&directory.path, "bob-after-a");
}

#[test]
#[ignore = "requires built RISC-V scripts"]
fn factory_owner_package_rejects_incomplete_evidence() {
    let (live, prepared) = prepare_completion();
    let txs = transactions(prepared);
    let export = || OwnerPackage::export(Owner::Alice, &live, &txs).unwrap();
    let error =
        |package: OwnerPackage| package.load(Owner::Alice).err().expect("package must fail");

    let mut package = export();
    package.transactions.remove("vote_b");
    assert_eq!(error(package), "missing vote_b transaction");

    let mut package = export();
    let id = package.external_cells.keys().next().unwrap().clone();
    package.external_cells.remove(&id);
    assert_eq!(
        error(package),
        format!("missing external dependency evidence {id}")
    );

    let mut package = export();
    let without_witness = txs[5].as_advanced_builder().set_witnesses(vec![]).build();
    assert_eq!(without_witness.hash(), txs[5].hash());
    package.transactions.insert(
        "withdraw_bob".into(),
        hex::encode(without_witness.data().as_slice()),
    );
    assert_eq!(error(package), "withdraw_bob: missing witness 0");

    let mut package = export();
    let mut frame = witness_frame("withdraw_alice", &txs[6], false)
        .unwrap()
        .to_vec();
    frame.truncate(525);
    let truncated = txs[6]
        .as_advanced_builder()
        .set_witnesses(vec![
            WitnessArgs::new_builder()
                .input_type(Some(Bytes::from(frame)).pack())
                .build()
                .as_bytes()
                .pack(),
        ])
        .build();
    package.transactions.insert(
        "withdraw_alice".into(),
        hex::encode(truncated.data().as_slice()),
    );
    assert!(error(package).starts_with("withdraw_alice: invalid witness evidence"));

    let mut package = export();
    let mut frame = witness_frame("joint", &txs[4], true).unwrap().to_vec();
    frame[2364..2428].fill(0);
    let missing_bob = with_exchange_witness(&txs[4], frame);
    package
        .transactions
        .insert("joint".into(), hex::encode(missing_bob.data().as_slice()));
    assert_eq!(error(package), "joint: missing owner signature in slot 0");

    let mut package = export();
    let mut frame = witness_frame("joint", &txs[4], true).unwrap().to_vec();
    frame.copy_within(2364..2428, 2428);
    let wrong_alice = with_exchange_witness(&txs[4], frame);
    package
        .transactions
        .insert("joint".into(), hex::encode(wrong_alice.data().as_slice()));
    let structurally_complete = package.load(Owner::Alice).unwrap();
    assert!(matches!(
        preflight_package(&live, &structurally_complete.transactions, 0),
        Err(SubmitError::Rejected { stage: "joint", .. })
    ));
    // The preview did not publish A before detecting the bad approval.
    assert!(live.get_cell(&point(&txs[0], 0)).is_none());

    let mut package = export();
    let withdrawal = &txs[6];
    let mut outputs: Vec<_> = withdrawal.outputs().into_iter().collect();
    outputs[2] = outputs[2]
        .clone()
        .as_builder()
        .capacity(u64::from(outputs[2].capacity()) - 1)
        .build();
    let wrong_fee = withdrawal
        .as_advanced_builder()
        .set_outputs(outputs)
        .build();
    package.transactions.insert(
        "withdraw_alice".into(),
        hex::encode(wrong_fee.data().as_slice()),
    );
    let loaded = package.load(Owner::Alice).unwrap();
    assert!(matches!(
        preflight_package(&live, &loaded.transactions, 0),
        Err(SubmitError::Capacity {
            stage: "withdraw_alice",
            expected_fee: 0
        })
    ));

    assert_eq!(
        export().load(Owner::Bob).err().unwrap(),
        "owner mismatch: expected Bob, found Alice"
    );
}
