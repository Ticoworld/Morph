#![cfg_attr(target_arch = "riscv64", no_std)]
#![cfg_attr(target_arch = "riscv64", no_main)]
#![forbid(unsafe_code)]
#[cfg(target_arch = "riscv64")]
use ckb_std::ckb_constants::Source;
#[cfg(target_arch = "riscv64")]
use ckb_std::error::SysError;
#[cfg(target_arch = "riscv64")]
use ckb_std::high_level::{
    load_cell_data, load_cell_lock_hash, load_script, load_script_hash, load_tx_hash,
    load_witness_args,
};
#[cfg(target_arch = "riscv64")]
use ckb_std::{default_alloc, entry};
#[cfg(target_arch = "riscv64")]
use k256::ecdsa::{Signature, VerifyingKey, signature::hazmat::PrehashVerifier};
#[cfg(target_arch = "riscv64")]
entry!(program_entry);
#[cfg(target_arch = "riscv64")]
default_alloc!();
#[cfg(target_arch = "riscv64")]
fn program_entry() -> i8 {
    match main() {
        Ok(()) => 0,
        Err(code) => code,
    }
}
#[cfg(target_arch = "riscv64")]
fn main() -> Result<(), i8> {
    let args = load_script().map_err(|_| 1)?.args().raw_data();
    if args.len() != 65 && args.len() != 97 {
        return Err(2);
    }
    let old = load_cell_data(0, Source::GroupInput).map_err(|_| 3)?;
    if old.as_slice() != &args[..32] {
        return Err(5);
    }
    let own_hash = load_script_hash().map_err(|_| 6)?;
    for index in 0..64 {
        let lock = match load_cell_lock_hash(index, Source::Output) {
            Ok(lock) => lock,
            Err(SysError::IndexOutOfBound) | Err(SysError::ItemMissing) => break,
            Err(_) => return Err(7),
        };
        if lock != own_hash {
            continue;
        }
        let new = load_cell_data(index, Source::Output).map_err(|_| 8)?;
        if new.as_slice() != &args[..32] {
            return Err(9);
        }
        let input_lock = load_cell_lock_hash(0, Source::GroupInput).map_err(|_| 10)?;
        if input_lock == lock {
            return Ok(());
        }
    }
    let witness = load_witness_args(0, Source::GroupInput).map_err(|_| 11)?;
    let raw = witness.input_type().to_opt().ok_or(12)?.raw_data();
    let expected_key = if args.len() == 65 {
        &args[32..]
    } else {
        &args[64..]
    };
    if raw.len() != 97 || &raw[..33] != expected_key {
        return Err(13);
    }
    if args.len() == 97 {
        let mut target_found = false;
        for index in 0..64 {
            let lock = match load_cell_lock_hash(index, Source::Output) {
                Ok(lock) => lock,
                Err(SysError::IndexOutOfBound) | Err(SysError::ItemMissing) => break,
                Err(_) => return Err(18),
            };
            if lock.as_slice() == &args[32..64] {
                target_found = true;
                break;
            }
        }
        if !target_found {
            return Err(19);
        }
    }
    let key = VerifyingKey::from_sec1_bytes(&raw[..33]).map_err(|_| 14)?;
    let sig = Signature::from_slice(&raw[33..]).map_err(|_| 15)?;
    key.verify_prehash(&load_tx_hash().map_err(|_| 16)?, &sig)
        .map_err(|_| 17)
}
#[cfg(not(target_arch = "riscv64"))]
fn main() {}
