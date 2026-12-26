#![cfg_attr(target_arch = "riscv64", no_std)]
#![cfg_attr(target_arch = "riscv64", no_main)]
#![forbid(unsafe_code)]
#[cfg(target_arch = "riscv64")]
use ckb_std::{default_alloc, entry};
#[cfg(target_arch = "riscv64")]
entry!(program_entry);
#[cfg(target_arch = "riscv64")]
default_alloc!();
#[cfg(not(target_arch = "riscv64"))]
fn main() {}
#[cfg(target_arch = "riscv64")]
fn program_entry() -> i8 {
    match validate() {
        Ok(()) => 0,
        Err(error) => error as i8,
    }
}
#[cfg(target_arch = "riscv64")]
fn validate() -> morph_script_common::Result<()> {
    use morph_script_common::{ScriptError, factory_multi_asset_runtime as runtime};
    let script = ckb_std::high_level::load_script().map_err(|_| ScriptError::Encoding)?;
    let args = script.args().raw_data();
    if args.len() == 97 {
        return runtime::validate_portable_vault_gate(&args);
    }
    if args.len() != 64 && args.len() != 96 {
        return Err(ScriptError::WrongArgsLength);
    }
    let claim_recovery = runtime::claim_recovery_evidence()?;
    let claim_exchange = runtime::claim_exchange_evidence()?;
    if claim_exchange.is_some() {
        return Ok(());
    }
    let raw = if let Some(raw) = claim_recovery.as_deref() {
        raw.to_vec()
    } else if let Some(raw) = runtime::reduced_release_evidence()? {
        raw
    } else if let Some(raw) = runtime::materialisation_evidence()? {
        raw
    } else {
        runtime::succession_evidence()?.ok_or(ScriptError::FactoryMultiAssetPartitionMismatch)?
    };
    if claim_recovery.is_none() && claim_exchange.is_none() {
        runtime::validate_vault_gate(&raw, &args[..32], &args[32..64])?;
    }
    if args.len() == 96 {
        let input_type =
            ckb_std::high_level::load_witness_args(0, ckb_std::ckb_constants::Source::Input)
                .map_err(|_| ScriptError::Encoding)?
                .input_type()
                .to_opt()
                .map(|frame| frame.raw_data());
        if let Some(marker) = input_type.filter(|raw| {
            raw.starts_with(morph_script_common::factory_multi_asset::FACTORY_RETIREMENT_MAGIC)
        }) {
            runtime::validate_retirement_economic_root(&marker, &args[64..96])?;
        } else {
            validate_claim_root(&args[64..96], &args[32..64])?;
        }
    }
    Ok(())
}

#[cfg(target_arch = "riscv64")]
fn validate_claim_root(root: &[u8], state_type: &[u8]) -> morph_script_common::Result<()> {
    use ckb_std::ckb_constants::Source;
    use ckb_std::error::SysError;
    use ckb_std::high_level::{load_cell_data, load_cell_type_hash};
    use morph_script_common::ScriptError;
    if root.len() != 32 || root.iter().all(|byte| *byte == 0) {
        return Err(ScriptError::FactoryMultiAssetPartitionMismatch);
    }
    for source in [Source::Input, Source::Output] {
        let mut found = false;
        for index in 0..64 {
            let hash = match load_cell_type_hash(index, source) {
                Ok(Some(hash)) => hash,
                Ok(None) => continue,
                Err(SysError::IndexOutOfBound) | Err(SysError::ItemMissing) => break,
                Err(_) => return Err(ScriptError::Encoding),
            };
            if hash.as_slice() != state_type {
                continue;
            }
            let data = load_cell_data(index, source).map_err(|_| ScriptError::Encoding)?;
            let header =
                morph_script_common::factory_multi_asset::FactoryMultiAssetStateHeader::parse(
                    &data,
                )?;
            if header.economic_root() != Some(root) {
                return Err(ScriptError::FactoryMultiAssetPartitionMismatch);
            }
            found = true;
        }
        if !found {
            return Err(ScriptError::StateCellMissing);
        }
    }
    Ok(())
}
