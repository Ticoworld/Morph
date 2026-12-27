//! Multi-Vault Factory State profile. It has its own exact layout and signing
//! domains; a single-Vault Factory header or authorisation is never accepted.
use super::mismatch;
use crate::multi_asset::{MultiAssetVaultManifest, multi_asset_outpoint_set_commitment};
use crate::{
    FactorySignatureWitness, Result, ScriptError, blake2b256, read_u16, read_u32, read_u64,
    write_u16, write_u64,
};
use alloc::vec;
use alloc::vec::Vec;
pub const FACTORY_MULTI_ASSET_STATE_HEADER_LEN: usize = 306;
pub const FACTORY_MULTI_ASSET_STATE_ECONOMIC_LEN: usize = 346;
pub const FACTORY_MULTI_ASSET_STATE_OWNERSHIP_LEN: usize = 386;
pub const FACTORY_MULTI_ASSET_STATE_CLAIM_REGISTRY_LEN: usize = 395;
pub const FACTORY_ECONOMIC_ROOT_MAGIC: &[u8; 8] = b"MORPHER!";
pub const FACTORY_OWNERSHIP_ROOT_MAGIC: &[u8; 8] = b"MORPHOR!";
pub const FACTORY_CLAIM_REGISTRY_MAGIC: &[u8; 8] = b"MORPHRG!";
pub const FACTORY_CLAIM_RECOVERY_MAGIC: &[u8; 8] = b"MORPHCR!";
pub const FACTORY_CLAIM_RECOVERY_LEN: usize = 383;
pub const FACTORY_OWNERSHIP_CLAIM_RECOVERY_MAGIC: &[u8; 8] = b"MORPHOC!";
pub const FACTORY_OWNERSHIP_CLAIM_RECOVERY_LEN: usize = 447;
pub const FACTORY_CLAIM_REGISTRY_RECOVERY_MAGIC: &[u8; 8] = b"MORPHMR!";
pub const FACTORY_ECONOMIC_DOMAIN_RECOVERY_MAGIC: &[u8; 8] = b"MORPHED!";
pub const FACTORY_ECONOMIC_DOMAIN_TRANSFER_MAGIC: &[u8; 8] = b"MORPHTR!";
pub const FACTORY_ECONOMIC_DOMAIN_CELL_MAGIC: &[u8; 8] = b"MORPHDM!";
pub const FACTORY_ECONOMIC_DOMAIN_CELL_LEN: usize = 8 + 32 + 32 + 8;
pub const FACTORY_CLAIM_REGISTRY_RECOVERY_LEN: usize = 1069;
pub const FACTORY_CLAIM_REGISTRY_MAX: usize = 3;
pub const FACTORY_CLAIM_REGISTRY_RECORD_LEN: usize = 113;
pub const FACTORY_CLAIM_REGISTRY_HEADER_LEN: usize = 3;
pub const FACTORY_CLAIM_REGISTRY_BYTES_LEN: usize = FACTORY_CLAIM_REGISTRY_HEADER_LEN
    + FACTORY_CLAIM_REGISTRY_MAX * FACTORY_CLAIM_REGISTRY_RECORD_LEN;
pub const FACTORY_CLAIM_REGISTRY_DOMAIN: &[u8] = b"CKB_MORPH_FACTORY_CLAIM_REGISTRY_V1";
pub const FACTORY_CLAIM_EXCHANGE_MAGIC: &[u8; 8] = b"MORPHXCH";
pub const FACTORY_CLAIM_EXCHANGE_WITNESS_LEN: usize = 2492;
pub const FACTORY_ECONOMIC_POLICY_DOMAIN: &[u8] = b"CKB_MORPH_FACTORY_ECONOMIC_POLICY_V1";
pub const FACTORY_ECONOMIC_POLICY_TERMS_MAGIC: &[u8; 8] = b"MORPHPLY";
pub const FACTORY_ECONOMIC_POLICY_TERMS_LEN: usize = 64;
pub const FACTORY_POLICY_CLAIM_EXCHANGE_MAGIC: &[u8; 8] = b"MORPHPX!";
pub const FACTORY_POLICY_CLAIM_EXCHANGE_WITNESS_LEN: usize = 2492;
pub const FACTORY_POLICY_CLAIM_EXCHANGE_OWNER_DOMAIN: &[u8] =
    b"CKB_MORPH_FACTORY_POLICY_CLAIM_EXCHANGE_OWNER_V1";
pub const FACTORY_POLICY_BATCH_EXCHANGE_MAGIC: &[u8; 8] = b"MORPHBEX";
pub const FACTORY_POLICY_BATCH_EXCHANGE_WITNESS_LEN: usize = 2812;
pub const FACTORY_POLICY_BATCH_EXCHANGE_OWNER_DOMAIN: &[u8] =
    b"CKB_MORPH_FACTORY_POLICY_BATCH_EXCHANGE_OWNER_V1";
pub const FACTORY_POLICY_BATCH_JOINT_SETTLEMENT_FLAG: u16 = 2;
pub const FACTORY_POLICY_BATCH_MAX_TRADES: usize = 2;
pub const FACTORY_CLAIM_EXCHANGE_OWNER_SIGNATURE_LEN: usize = 64;
pub const FACTORY_RETIREMENT_MAGIC: &[u8; 8] = b"MORPHRT!";
pub const FACTORY_MULTI_ASSET_STATE_LAYOUT_VERSION: u16 = 2;
pub const FACTORY_MULTI_ASSET_STATE_DOMAIN: &[u8] = b"CKB_MORPH_FACTORY_MULTI_ASSET_STATE_V1";
pub const FACTORY_MULTI_ASSET_UPDATE_DOMAIN: &[u8] = b"CKB_MORPH_FACTORY_MULTI_ASSET_UPDATE_V1";
pub const FACTORY_MULTI_ASSET_STATE_WITNESS_FORMAT: u16 = 2;
pub const FACTORY_MULTI_ASSET_ROOT_FUNDING_DOMAIN: &[u8] =
    b"CKB_MORPH_FACTORY_MULTI_ASSET_ROOT_FUNDING_V1";
pub const FACTORY_MULTI_ASSET_TYPE_ARGS_MAGIC: &[u8; 8] = b"MORPHFT!";
pub const FACTORY_MULTI_ASSET_TYPE_ARGS_LEN: usize = 44;
pub const FACTORY_MULTI_ASSET_STATE_WITNESS_MAGIC: &[u8; 8] = b"MORPHFS!";
pub const FACTORY_STATE_WITNESS_ROOT: u16 = 1;
pub const FACTORY_STATE_WITNESS_ACTIVATE: u16 = 2;
pub const FACTORY_STATE_WITNESS_UPDATE: u16 = 3;
pub const FACTORY_STATE_WITNESS_BEGIN_DISPUTE: u16 = 4;
pub const FACTORY_STATE_WITNESS_PUBLISH_VOTE: u16 = 5;
pub const FACTORY_STATE_WITNESS_SELECT: u16 = 6;
pub const FACTORY_DISPUTE_VOTE_DOMAIN: &[u8] = b"CKB_MORPH_FACTORY_DISPUTE_VOTE_V1";
pub const FACTORY_COOPERATIVE_MAGIC: &[u8; 8] = b"MORPHFC!";
const FACTORY_COOPERATIVE_DOMAIN: &[u8] = b"CKB_MORPH_FACTORY_COOPERATIVE_V1";
const FACTORY_DISPUTE_DELAY_DOMAIN: &[u8] = b"CKB_MORPH_FACTORY_DISPUTE_DELAY_V1";
pub const FACTORY_DISPUTE_TYPE_ARGS_LEN: usize = FACTORY_MULTI_ASSET_TYPE_ARGS_LEN + 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum FactoryPhase {
    Open = 0,
    Challenging = 1,
    Selected = 2,
}

impl FactoryPhase {
    fn parse(value: u16) -> Result<Self> {
        match value {
            0 => Ok(Self::Open),
            1 => Ok(Self::Challenging),
            2 => Ok(Self::Selected),
            _ => mismatch(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FactoryMultiAssetHeaderFields {
    pub chain_id: [u8; 32],
    pub factory_id: [u8; 32],
    pub update_number: u64,
    pub state_root: [u8; 32],
    pub participants_commitment: [u8; 32],
    pub access_manifest_root: [u8; 32],
    pub non_interference_digest: [u8; 32],
    pub challenge_policy_commitment: [u8; 32],
    pub content_root: [u8; 32],
    pub outpoint_root: [u8; 32],
    pub vault_count: u16,
    pub phase: FactoryPhase,
}
impl FactoryMultiAssetHeaderFields {
    pub fn encode(&self) -> Result<[u8; 306]> {
        let mut raw = [0; 306];
        write_u16(&mut raw, 0, 1);
        raw[2..34].copy_from_slice(&self.chain_id);
        write_u16(&mut raw, 34, 1);
        raw[36..68].copy_from_slice(&self.factory_id);
        write_u64(&mut raw, 68, self.update_number);
        raw[76..108].copy_from_slice(&self.state_root);
        raw[108..140].copy_from_slice(&self.participants_commitment);
        raw[140..172].copy_from_slice(&self.access_manifest_root);
        raw[172..204].copy_from_slice(&self.non_interference_digest);
        raw[204..236].copy_from_slice(&self.challenge_policy_commitment);
        write_u16(&mut raw, 236, 2);
        raw[238..270].copy_from_slice(&self.content_root);
        raw[270..302].copy_from_slice(&self.outpoint_root);
        write_u16(&mut raw, 302, self.vault_count);
        write_u16(&mut raw, 304, self.phase as u16);
        FactoryMultiAssetStateHeader::parse(&raw)?;
        Ok(raw)
    }

    pub fn encode_with_economic_root(&self, root: &[u8; 32]) -> Result<Vec<u8>> {
        let base = self.encode()?;
        let mut raw = Vec::with_capacity(FACTORY_MULTI_ASSET_STATE_ECONOMIC_LEN);
        raw.extend_from_slice(&base);
        raw.extend_from_slice(FACTORY_ECONOMIC_ROOT_MAGIC);
        raw.extend_from_slice(root);
        FactoryMultiAssetStateHeader::parse(&raw)?;
        Ok(raw)
    }

    pub fn encode_with_ownership_root(
        &self,
        economic_root: &[u8; 32],
        ownership_root: &[u8; 32],
    ) -> Result<Vec<u8>> {
        let mut raw = self.encode_with_economic_root(economic_root)?;
        raw.extend_from_slice(FACTORY_OWNERSHIP_ROOT_MAGIC);
        raw.extend_from_slice(ownership_root);
        FactoryMultiAssetStateHeader::parse(&raw)?;
        Ok(raw)
    }

    pub fn encode_with_claim_registry(
        &self,
        economic_root: &[u8; 32],
        registry_root: &[u8; 32],
        outstanding: u64,
        count: u8,
    ) -> Result<Vec<u8>> {
        if usize::from(count) > FACTORY_CLAIM_REGISTRY_MAX {
            return mismatch();
        }
        let mut raw = self.encode_with_economic_root(economic_root)?;
        raw.extend_from_slice(FACTORY_CLAIM_REGISTRY_MAGIC);
        raw.extend_from_slice(registry_root);
        raw.extend_from_slice(&outstanding.to_le_bytes());
        raw.push(count);
        FactoryMultiAssetStateHeader::parse(&raw)?;
        Ok(raw)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FactoryMultiAssetStateHeader<'a> {
    raw: &'a [u8],
    phase: FactoryPhase,
}

pub struct FactoryClaimRecoveryWitness<'a> {
    raw: &'a [u8],
}

pub struct FactoryOwnershipClaimRecoveryWitness<'a> {
    raw: &'a [u8],
}

pub struct FactoryClaimRegistryRecoveryWitness<'a> {
    raw: &'a [u8],
}

pub struct FactoryClaimExchangeWitness<'a> {
    raw: &'a [u8],
}

pub struct FactoryPolicyClaimExchangeWitness<'a> {
    raw: &'a [u8],
}

pub struct FactoryPolicyBatchExchangeWitness<'a> {
    raw: &'a [u8],
}

#[derive(Clone, Copy)]
pub struct FactoryClaimRegistry<'a> {
    raw: &'a [u8],
    count: usize,
}

impl<'a> FactoryClaimRegistry<'a> {
    pub fn parse(raw: &'a [u8]) -> Result<Self> {
        if raw.len() != FACTORY_CLAIM_REGISTRY_BYTES_LEN || read_u16(raw, 0) != 1 {
            return mismatch();
        }
        let count = raw[2] as usize;
        if count > FACTORY_CLAIM_REGISTRY_MAX {
            return mismatch();
        }
        let mut previous = [0; 32];
        let mut aggregate = 0u64;
        for index in 0..FACTORY_CLAIM_REGISTRY_MAX {
            let record = &raw[FACTORY_CLAIM_REGISTRY_HEADER_LEN
                + index * FACTORY_CLAIM_REGISTRY_RECORD_LEN
                ..FACTORY_CLAIM_REGISTRY_HEADER_LEN
                    + (index + 1) * FACTORY_CLAIM_REGISTRY_RECORD_LEN];
            if index >= count {
                if record.iter().any(|byte| *byte != 0) {
                    return mismatch();
                }
                continue;
            }
            let id = &record[..32];
            if id.iter().all(|byte| *byte == 0)
                || (index != 0 && id <= previous.as_slice())
                || record[32..64].iter().all(|byte| *byte == 0)
                || record[64..97].iter().all(|byte| *byte == 0)
            {
                return mismatch();
            }
            previous.copy_from_slice(id);
            let amount = read_u64(record, 97);
            let settled = read_u64(record, 105);
            if amount == 0 || settled > amount {
                return mismatch();
            }
            aggregate = aggregate
                .checked_add(amount - settled)
                .ok_or(ScriptError::MultiAssetEncoding)?;
        }
        let _ = aggregate;
        Ok(Self { raw, count })
    }

    pub fn count(&self) -> usize {
        self.count
    }

    pub fn record(&self, index: usize) -> Result<&'a [u8]> {
        if index >= self.count {
            return mismatch();
        }
        let start = FACTORY_CLAIM_REGISTRY_HEADER_LEN + index * FACTORY_CLAIM_REGISTRY_RECORD_LEN;
        Ok(&self.raw[start..start + FACTORY_CLAIM_REGISTRY_RECORD_LEN])
    }

    pub fn aggregate(&self) -> Result<u64> {
        let mut total = 0u64;
        for index in 0..self.count {
            let record = self.record(index)?;
            total = total
                .checked_add(read_u64(record, 97) - read_u64(record, 105))
                .ok_or(ScriptError::MultiAssetEncoding)?;
        }
        Ok(total)
    }

    pub fn commitment(&self) -> [u8; 32] {
        blake2b256(&[FACTORY_CLAIM_REGISTRY_DOMAIN, self.raw])
    }
}

pub fn claim_registry_commitment(raw: &[u8]) -> Result<[u8; 32]> {
    Ok(FactoryClaimRegistry::parse(raw)?.commitment())
}

pub fn encode_claim_registry(
    records: &[[u8; FACTORY_CLAIM_REGISTRY_RECORD_LEN]],
) -> Result<Vec<u8>> {
    if records.len() > FACTORY_CLAIM_REGISTRY_MAX {
        return mismatch();
    }
    let mut raw = vec![0; FACTORY_CLAIM_REGISTRY_BYTES_LEN];
    write_u16(&mut raw, 0, 1);
    raw[2] = records.len() as u8;
    for (index, record) in records.iter().enumerate() {
        let start = FACTORY_CLAIM_REGISTRY_HEADER_LEN + index * FACTORY_CLAIM_REGISTRY_RECORD_LEN;
        raw[start..start + FACTORY_CLAIM_REGISTRY_RECORD_LEN].copy_from_slice(record);
    }
    FactoryClaimRegistry::parse(&raw)?;
    Ok(raw)
}

impl<'a> FactoryClaimRegistryRecoveryWitness<'a> {
    pub fn parse(raw: &'a [u8]) -> Result<Self> {
        if raw.len() != FACTORY_CLAIM_REGISTRY_RECOVERY_LEN
            || (!raw.starts_with(FACTORY_CLAIM_REGISTRY_RECOVERY_MAGIC)
                && !raw.starts_with(FACTORY_ECONOMIC_DOMAIN_RECOVERY_MAGIC)
                && !raw.starts_with(FACTORY_ECONOMIC_DOMAIN_TRANSFER_MAGIC))
            || read_u16(raw, 8) != 1
            || read_u16(raw, 10) != 0
            || read_u16(raw, 12) as usize >= FACTORY_CLAIM_REGISTRY_MAX
            || raw[14..46].iter().all(|byte| *byte == 0)
            || raw[46..79].iter().all(|byte| *byte == 0)
            || raw[143..175].iter().all(|byte| *byte == 0)
        {
            return mismatch();
        }
        FactoryClaimRegistry::parse(&raw[183..525])?;
        FactoryClaimRegistry::parse(&raw[525..867])?;
        MultiAssetVaultManifest::parse(&raw[867..968])?;
        MultiAssetVaultManifest::parse(&raw[968..1069])?;
        Ok(Self { raw })
    }

    pub fn beneficiary_index(&self) -> usize {
        read_u16(self.raw, 12) as usize
    }
    pub fn beneficiary_lock_hash(&self) -> &'a [u8] {
        &self.raw[14..46]
    }
    pub fn beneficiary_pubkey(&self) -> &'a [u8] {
        &self.raw[46..79]
    }
    pub fn signature(&self) -> &'a [u8] {
        &self.raw[79..143]
    }
    pub fn economic_root(&self) -> &'a [u8] {
        &self.raw[143..175]
    }
    pub fn amount(&self) -> u64 {
        read_u64(self.raw, 175)
    }
    pub fn old_registry(&self) -> FactoryClaimRegistry<'a> {
        FactoryClaimRegistry::parse(&self.raw[183..525]).unwrap()
    }
    pub fn new_registry(&self) -> FactoryClaimRegistry<'a> {
        FactoryClaimRegistry::parse(&self.raw[525..867]).unwrap()
    }
    pub fn old_manifest(&self) -> MultiAssetVaultManifest<'a> {
        MultiAssetVaultManifest::parse(&self.raw[867..968]).unwrap()
    }
    pub fn new_manifest(&self) -> MultiAssetVaultManifest<'a> {
        MultiAssetVaultManifest::parse(&self.raw[968..1069]).unwrap()
    }
}

impl<'a> FactoryClaimExchangeWitness<'a> {
    pub fn parse(raw: &'a [u8]) -> Result<Self> {
        if raw.len() != FACTORY_CLAIM_EXCHANGE_WITNESS_LEN
            || &raw[..8] != FACTORY_CLAIM_EXCHANGE_MAGIC
            || read_u16(raw, 8) != 1
            || read_u16(raw, 10) != 0
        {
            return mismatch();
        }
        for start in [12, 354, 696, 1038] {
            FactoryClaimRegistry::parse(&raw[start..start + FACTORY_CLAIM_REGISTRY_BYTES_LEN])?;
        }
        MultiAssetVaultManifest::parse(&raw[1380..1481])?;
        MultiAssetVaultManifest::parse(&raw[1481..1582])?;
        FactorySignatureWitness::parse(&raw[1582..1973])?;
        FactorySignatureWitness::parse(&raw[1973..2364])?;
        Ok(Self { raw })
    }

    pub fn registry_a_old(&self) -> FactoryClaimRegistry<'a> {
        FactoryClaimRegistry::parse(&self.raw[12..354]).unwrap()
    }
    pub fn registry_a_new(&self) -> FactoryClaimRegistry<'a> {
        FactoryClaimRegistry::parse(&self.raw[354..696]).unwrap()
    }
    pub fn registry_b_old(&self) -> FactoryClaimRegistry<'a> {
        FactoryClaimRegistry::parse(&self.raw[696..1038]).unwrap()
    }
    pub fn registry_b_new(&self) -> FactoryClaimRegistry<'a> {
        FactoryClaimRegistry::parse(&self.raw[1038..1380]).unwrap()
    }
    pub fn governance_a(&self) -> FactorySignatureWitness<'a> {
        FactorySignatureWitness::parse(&self.raw[1582..1973]).unwrap()
    }
    pub fn governance_b(&self) -> FactorySignatureWitness<'a> {
        FactorySignatureWitness::parse(&self.raw[1973..2364]).unwrap()
    }
    pub fn owner_a_signature(&self) -> &'a [u8] {
        &self.raw[2364..2428]
    }
    pub fn owner_b_signature(&self) -> &'a [u8] {
        &self.raw[2428..2492]
    }
    pub fn manifest_a(&self) -> MultiAssetVaultManifest<'a> {
        MultiAssetVaultManifest::parse(&self.raw[1380..1481]).unwrap()
    }
    pub fn manifest_b(&self) -> MultiAssetVaultManifest<'a> {
        MultiAssetVaultManifest::parse(&self.raw[1481..1582]).unwrap()
    }
}

impl<'a> FactoryPolicyClaimExchangeWitness<'a> {
    pub fn parse(raw: &'a [u8]) -> Result<Self> {
        if raw.len() != FACTORY_POLICY_CLAIM_EXCHANGE_WITNESS_LEN
            || &raw[..8] != FACTORY_POLICY_CLAIM_EXCHANGE_MAGIC
            || read_u16(raw, 8) != 1
            || read_u16(raw, 10) != 0
            || raw[1646..1973].iter().any(|byte| *byte != 0)
            || raw[2037..2364].iter().any(|byte| *byte != 0)
        {
            return mismatch();
        }
        for start in [12, 354, 696, 1038] {
            FactoryClaimRegistry::parse(&raw[start..start + FACTORY_CLAIM_REGISTRY_BYTES_LEN])?;
        }
        MultiAssetVaultManifest::parse(&raw[1380..1481])?;
        MultiAssetVaultManifest::parse(&raw[1481..1582])?;
        for policy in [&raw[1582..1646], &raw[1973..2037]] {
            if policy.len() != FACTORY_ECONOMIC_POLICY_TERMS_LEN
                || &policy[..8] != FACTORY_ECONOMIC_POLICY_TERMS_MAGIC
                || read_u16(policy, 8) != 1
                || read_u16(policy, 10) != 1
                || read_u64(policy, 12) == 0
                || policy[20..52].iter().all(|byte| *byte == 0)
                || read_u64(policy, 52) == 0
                || policy[60..64].iter().any(|byte| *byte != 0)
            {
                return mismatch();
            }
        }
        Ok(Self { raw })
    }
    pub fn registry_a_old(&self) -> FactoryClaimRegistry<'a> {
        FactoryClaimRegistry::parse(&self.raw[12..354]).unwrap()
    }
    pub fn registry_a_new(&self) -> FactoryClaimRegistry<'a> {
        FactoryClaimRegistry::parse(&self.raw[354..696]).unwrap()
    }
    pub fn registry_b_old(&self) -> FactoryClaimRegistry<'a> {
        FactoryClaimRegistry::parse(&self.raw[696..1038]).unwrap()
    }
    pub fn registry_b_new(&self) -> FactoryClaimRegistry<'a> {
        FactoryClaimRegistry::parse(&self.raw[1038..1380]).unwrap()
    }
    pub fn manifest_a(&self) -> MultiAssetVaultManifest<'a> {
        MultiAssetVaultManifest::parse(&self.raw[1380..1481]).unwrap()
    }
    pub fn manifest_b(&self) -> MultiAssetVaultManifest<'a> {
        MultiAssetVaultManifest::parse(&self.raw[1481..1582]).unwrap()
    }
    pub fn policy_a(&self) -> &'a [u8] {
        &self.raw[1582..1646]
    }
    pub fn policy_b(&self) -> &'a [u8] {
        &self.raw[1973..2037]
    }
    pub fn owner_a_signature(&self) -> &'a [u8] {
        &self.raw[2364..2428]
    }
    pub fn owner_b_signature(&self) -> &'a [u8] {
        &self.raw[2428..2492]
    }
}

impl<'a> FactoryPolicyBatchExchangeWitness<'a> {
    pub fn parse(raw: &'a [u8]) -> Result<Self> {
        if raw.len() != FACTORY_POLICY_BATCH_EXCHANGE_WITNESS_LEN
            || &raw[..8] != FACTORY_POLICY_BATCH_EXCHANGE_MAGIC
            || read_u16(raw, 8) != 1
            || !matches!(
                read_u16(raw, 10),
                0 | FACTORY_POLICY_BATCH_JOINT_SETTLEMENT_FLAG
            )
            || raw[1646..1973].iter().any(|byte| *byte != 0)
            || raw[2037..2364].iter().any(|byte| *byte != 0)
            || raw[2620..].iter().any(|byte| *byte != 0)
        {
            return mismatch();
        }
        for start in [12, 354, 696, 1038] {
            FactoryClaimRegistry::parse(&raw[start..start + FACTORY_CLAIM_REGISTRY_BYTES_LEN])?;
        }
        MultiAssetVaultManifest::parse(&raw[1380..1481])?;
        MultiAssetVaultManifest::parse(&raw[1481..1582])?;
        for policy in [&raw[1582..1646], &raw[1973..2037]] {
            if policy.len() != FACTORY_ECONOMIC_POLICY_TERMS_LEN
                || &policy[..8] != FACTORY_ECONOMIC_POLICY_TERMS_MAGIC
                || read_u16(policy, 8) != 1
                || read_u16(policy, 10) != 1
                || read_u64(policy, 12) == 0
                || policy[20..52].iter().all(|byte| *byte == 0)
                || read_u64(policy, 52) == 0
                || policy[60..64].iter().any(|byte| *byte != 0)
            {
                return mismatch();
            }
        }
        Ok(Self { raw })
    }
    pub fn registry_a_old(&self) -> FactoryClaimRegistry<'a> {
        FactoryClaimRegistry::parse(&self.raw[12..354]).unwrap()
    }
    pub fn registry_a_new(&self) -> FactoryClaimRegistry<'a> {
        FactoryClaimRegistry::parse(&self.raw[354..696]).unwrap()
    }
    pub fn registry_b_old(&self) -> FactoryClaimRegistry<'a> {
        FactoryClaimRegistry::parse(&self.raw[696..1038]).unwrap()
    }
    pub fn registry_b_new(&self) -> FactoryClaimRegistry<'a> {
        FactoryClaimRegistry::parse(&self.raw[1038..1380]).unwrap()
    }
    pub fn manifest_a(&self) -> MultiAssetVaultManifest<'a> {
        MultiAssetVaultManifest::parse(&self.raw[1380..1481]).unwrap()
    }
    pub fn manifest_b(&self) -> MultiAssetVaultManifest<'a> {
        MultiAssetVaultManifest::parse(&self.raw[1481..1582]).unwrap()
    }
    pub fn policy_a(&self) -> &'a [u8] {
        &self.raw[1582..1646]
    }
    pub fn policy_b(&self) -> &'a [u8] {
        &self.raw[1973..2037]
    }
    pub fn is_joint_settlement(&self) -> bool {
        read_u16(self.raw, 10) == FACTORY_POLICY_BATCH_JOINT_SETTLEMENT_FLAG
    }
    pub fn owner_signature(&self, index: usize) -> Result<&'a [u8]> {
        if index >= FACTORY_POLICY_BATCH_MAX_TRADES * 2 {
            return mismatch();
        }
        let start = 2364 + index * FACTORY_CLAIM_EXCHANGE_OWNER_SIGNATURE_LEN;
        Ok(&self.raw[start..start + FACTORY_CLAIM_EXCHANGE_OWNER_SIGNATURE_LEN])
    }
}

impl<'a> FactoryOwnershipClaimRecoveryWitness<'a> {
    pub fn parse(raw: &'a [u8]) -> Result<Self> {
        if raw.len() != FACTORY_OWNERSHIP_CLAIM_RECOVERY_LEN
            || &raw[..8] != FACTORY_OWNERSHIP_CLAIM_RECOVERY_MAGIC
            || read_u16(raw, 8) != 1
            || read_u16(raw, 10) != 0
            || raw[141..173].iter().all(|byte| *byte == 0)
            || raw[383..415].iter().all(|byte| *byte == 0)
            || raw[415..447].iter().any(|byte| *byte != 0)
        {
            return mismatch();
        }
        crate::multi_asset::MultiAssetVaultManifest::parse(&raw[181..282])?;
        crate::multi_asset::MultiAssetVaultManifest::parse(&raw[282..383])?;
        Ok(Self { raw })
    }
    pub fn beneficiary_lock_hash(&self) -> &'a [u8] {
        &self.raw[12..44]
    }
    pub fn beneficiary_pubkey(&self) -> &'a [u8] {
        &self.raw[44..77]
    }
    pub fn signature(&self) -> &'a [u8] {
        &self.raw[77..141]
    }
    pub fn economic_root(&self) -> &'a [u8] {
        &self.raw[141..173]
    }
    pub fn amount(&self) -> u64 {
        read_u64(self.raw, 173)
    }
    pub fn old_manifest(&self) -> MultiAssetVaultManifest<'a> {
        MultiAssetVaultManifest::parse(&self.raw[181..282]).unwrap()
    }
    pub fn new_manifest(&self) -> MultiAssetVaultManifest<'a> {
        MultiAssetVaultManifest::parse(&self.raw[282..383]).unwrap()
    }
    pub fn old_ownership_root(&self) -> &'a [u8] {
        &self.raw[383..415]
    }
    pub fn new_ownership_root(&self) -> &'a [u8] {
        &self.raw[415..447]
    }
}

impl<'a> FactoryClaimRecoveryWitness<'a> {
    pub fn parse(raw: &'a [u8]) -> Result<Self> {
        if raw.len() != FACTORY_CLAIM_RECOVERY_LEN
            || &raw[..8] != FACTORY_CLAIM_RECOVERY_MAGIC
            || read_u16(raw, 8) != 1
            || read_u16(raw, 10) != 0
            || raw[12..44].iter().all(|byte| *byte == 0)
            || raw[141..173].iter().all(|byte| *byte == 0)
        {
            return mismatch();
        }
        crate::multi_asset::MultiAssetVaultManifest::parse(&raw[181..282])?;
        crate::multi_asset::MultiAssetVaultManifest::parse(&raw[282..383])?;
        Ok(Self { raw })
    }
    pub fn beneficiary_lock_hash(&self) -> &'a [u8] {
        &self.raw[12..44]
    }
    pub fn beneficiary_pubkey(&self) -> &'a [u8] {
        &self.raw[44..77]
    }
    pub fn signature(&self) -> &'a [u8] {
        &self.raw[77..141]
    }
    pub fn economic_root(&self) -> &'a [u8] {
        &self.raw[141..173]
    }
    pub fn amount(&self) -> u64 {
        read_u64(self.raw, 173)
    }
    pub fn old_manifest(&self) -> MultiAssetVaultManifest<'a> {
        MultiAssetVaultManifest::parse(&self.raw[181..282]).unwrap()
    }
    pub fn new_manifest(&self) -> MultiAssetVaultManifest<'a> {
        MultiAssetVaultManifest::parse(&self.raw[282..383]).unwrap()
    }
}
impl<'a> FactoryMultiAssetStateHeader<'a> {
    pub fn parse(raw: &'a [u8]) -> Result<Self> {
        if (raw.len() != FACTORY_MULTI_ASSET_STATE_HEADER_LEN
            && raw.len() != FACTORY_MULTI_ASSET_STATE_ECONOMIC_LEN
            && raw.len() != FACTORY_MULTI_ASSET_STATE_OWNERSHIP_LEN
            && raw.len() != FACTORY_MULTI_ASSET_STATE_CLAIM_REGISTRY_LEN)
            || read_u16(raw, 0) != 1
            || read_u16(raw, 34) != 1
            || read_u16(raw, 236) != 2
            || !(1..=8).contains(&read_u16(raw, 302))
        {
            return mismatch();
        }
        if raw.len() == FACTORY_MULTI_ASSET_STATE_ECONOMIC_LEN
            && (&raw[306..314] != FACTORY_ECONOMIC_ROOT_MAGIC
                || raw[314..346].iter().all(|byte| *byte == 0))
        {
            return mismatch();
        }
        if raw.len() == FACTORY_MULTI_ASSET_STATE_OWNERSHIP_LEN
            && (&raw[346..354] != FACTORY_OWNERSHIP_ROOT_MAGIC)
        {
            return mismatch();
        }
        if raw.len() == FACTORY_MULTI_ASSET_STATE_CLAIM_REGISTRY_LEN
            && (&raw[346..354] != FACTORY_CLAIM_REGISTRY_MAGIC
                || raw[354..386].iter().all(|byte| *byte == 0)
                || raw[394] as usize > FACTORY_CLAIM_REGISTRY_MAX)
        {
            return mismatch();
        }
        let header = Self {
            raw,
            phase: FactoryPhase::parse(read_u16(raw, 304))?,
        };
        for field in [
            header.chain_id(),
            header.factory_id(),
            header.state_root(),
            header.participants_commitment(),
            header.challenge_policy_commitment(),
            header.content_root(),
        ] {
            if field == [0; 32] {
                return mismatch();
            }
        }
        Ok(header)
    }
    pub fn as_bytes(&self) -> &'a [u8] {
        self.raw
    }
    pub fn economic_root(&self) -> Option<&'a [u8]> {
        (self.raw.len() == FACTORY_MULTI_ASSET_STATE_ECONOMIC_LEN
            || self.raw.len() == FACTORY_MULTI_ASSET_STATE_OWNERSHIP_LEN
            || self.raw.len() == FACTORY_MULTI_ASSET_STATE_CLAIM_REGISTRY_LEN)
            .then(|| &self.raw[314..346])
    }
    pub fn ownership_root(&self) -> Option<&'a [u8]> {
        (self.raw.len() == FACTORY_MULTI_ASSET_STATE_OWNERSHIP_LEN).then(|| &self.raw[354..386])
    }
    pub fn claim_registry_root(&self) -> Option<&'a [u8]> {
        (self.raw.len() == FACTORY_MULTI_ASSET_STATE_CLAIM_REGISTRY_LEN)
            .then(|| &self.raw[354..386])
    }
    pub fn claim_registry_outstanding(&self) -> Option<u64> {
        (self.raw.len() == FACTORY_MULTI_ASSET_STATE_CLAIM_REGISTRY_LEN)
            .then(|| read_u64(self.raw, 386))
    }
    pub fn claim_registry_count(&self) -> Option<usize> {
        (self.raw.len() == FACTORY_MULTI_ASSET_STATE_CLAIM_REGISTRY_LEN)
            .then(|| self.raw[394] as usize)
    }
    pub fn chain_id(&self) -> &'a [u8] {
        &self.raw[2..34]
    }
    pub fn factory_id(&self) -> &'a [u8] {
        &self.raw[36..68]
    }
    pub fn update_number(&self) -> u64 {
        read_u64(self.raw, 68)
    }
    pub fn state_root(&self) -> &'a [u8] {
        &self.raw[76..108]
    }
    pub fn participants_commitment(&self) -> &'a [u8] {
        &self.raw[108..140]
    }
    pub fn challenge_policy_commitment(&self) -> &'a [u8] {
        &self.raw[204..236]
    }
    pub fn content_root(&self) -> &'a [u8] {
        &self.raw[238..270]
    }
    pub fn outpoint_root(&self) -> &'a [u8] {
        &self.raw[270..302]
    }
    pub fn access_manifest_root(&self) -> &'a [u8] {
        &self.raw[140..172]
    }
    pub fn non_interference_digest(&self) -> &'a [u8] {
        &self.raw[172..204]
    }
    /// Decodes the sole current header layout for host/native builders.
    pub fn fields(&self) -> FactoryMultiAssetHeaderFields {
        let hash = |bytes: &[u8]| {
            let mut value = [0; 32];
            value.copy_from_slice(bytes);
            value
        };
        FactoryMultiAssetHeaderFields {
            chain_id: hash(self.chain_id()),
            factory_id: hash(self.factory_id()),
            update_number: self.update_number(),
            state_root: hash(self.state_root()),
            participants_commitment: hash(self.participants_commitment()),
            access_manifest_root: hash(self.access_manifest_root()),
            non_interference_digest: hash(self.non_interference_digest()),
            challenge_policy_commitment: hash(self.challenge_policy_commitment()),
            content_root: hash(self.content_root()),
            outpoint_root: hash(self.outpoint_root()),
            vault_count: self.vault_count() as u16,
            phase: self.phase,
        }
    }
    pub fn vault_count(&self) -> usize {
        read_u16(self.raw, 302) as usize
    }
    pub fn vaults_are_bound(&self) -> bool {
        self.outpoint_root() != [0; 32]
    }
    pub fn same_identity(&self, next: &Self) -> bool {
        self.raw.len() == next.raw.len()
            && self.raw[..68] == next.raw[..68]
            && self.raw[108..140] == next.raw[108..140]
            && self.raw[204..238] == next.raw[204..238]
            && self.economic_root() == next.economic_root()
            && self.ownership_root() == next.ownership_root()
            && self.claim_registry_root() == next.claim_registry_root()
            && self.claim_registry_outstanding() == next.claim_registry_outstanding()
            && self.claim_registry_count() == next.claim_registry_count()
    }
    pub fn same_identity_without_ownership_root(&self, next: &Self) -> bool {
        self.raw.len() == next.raw.len()
            && self.raw[..68] == next.raw[..68]
            && self.raw[108..140] == next.raw[108..140]
            && self.raw[204..238] == next.raw[204..238]
            && self.economic_root() == next.economic_root()
    }
    pub fn is_activation_to(&self, next: &Self) -> bool {
        !self.vaults_are_bound()
            && next.vaults_are_bound()
            && self.raw[..270] == next.raw[..270]
            && self.raw[302..] == next.raw[302..]
    }
    pub fn same_custody(&self, next: &Self) -> bool {
        self.raw[238..304] == next.raw[238..304]
    }
    pub fn phase(&self) -> FactoryPhase {
        self.phase
    }
    pub fn same_allocation(&self, next: &Self) -> bool {
        self.raw[..304] == next.raw[..304]
    }
    /// Header commitment used inside role-specific exact-transaction domains;
    /// this digest alone is not accepted as a Factory update authorization.
    pub fn signing_digest(&self) -> [u8; 32] {
        blake2b256(&[FACTORY_MULTI_ASSET_STATE_DOMAIN, self.raw])
    }
    pub fn root_funding_signing_digest(&self, transaction: &[u8; 32]) -> Result<[u8; 32]> {
        if self.update_number() != 0
            || self.vaults_are_bound()
            || self.phase != FactoryPhase::Open
            || *transaction == [0; 32]
        {
            return mismatch();
        }
        Ok(blake2b256(&[
            FACTORY_MULTI_ASSET_ROOT_FUNDING_DOMAIN,
            &self.signing_digest(),
            transaction,
        ]))
    }
    pub fn update_signing_digest(&self, transaction: &[u8; 32]) -> Result<[u8; 32]> {
        if self.update_number() == 0
            || !self.vaults_are_bound()
            || self.phase != FactoryPhase::Open
            || *transaction == [0; 32]
        {
            return mismatch();
        }
        Ok(blake2b256(&[
            FACTORY_MULTI_ASSET_UPDATE_DOMAIN,
            &self.signing_digest(),
            transaction,
        ]))
    }
    pub fn verify_update_signatures(
        &self,
        transaction: &[u8; 32],
        signatures: &FactorySignatureWitness,
    ) -> Result<()> {
        self.verify_digest(&self.update_signing_digest(transaction)?, signatures)
    }
    pub fn verify_root_signatures(
        &self,
        transaction: &[u8; 32],
        signatures: &FactorySignatureWitness,
    ) -> Result<()> {
        self.verify_digest(&self.root_funding_signing_digest(transaction)?, signatures)
    }
    pub fn dispute_vote_digest(&self, authority: &[u8; 32]) -> Result<[u8; 32]> {
        if !self.vaults_are_bound()
            || self.update_number() == 0
            || self.phase != FactoryPhase::Challenging
            || *authority == [0; 32]
        {
            return mismatch();
        }
        Ok(blake2b256(&[
            FACTORY_DISPUTE_VOTE_DOMAIN,
            authority,
            &self.signing_digest(),
        ]))
    }
    pub fn verify_dispute_vote(
        &self,
        authority: &[u8; 32],
        signatures: &FactorySignatureWitness,
    ) -> Result<()> {
        self.verify_digest(&self.dispute_vote_digest(authority)?, signatures)
    }
    fn verify_digest(&self, digest: &[u8; 32], signatures: &FactorySignatureWitness) -> Result<()> {
        if signatures.participants_commitment().as_slice() != self.participants_commitment() {
            return Err(ScriptError::ParticipantCommitmentMismatch);
        }
        crate::verify_factory_signatures_for_digest(digest, signatures)
    }
}
#[derive(Debug, Clone, Copy)]
pub struct FactoryTypeProfile<'a> {
    pub factory_id: &'a [u8],
    pub challenge_since: Option<u64>,
    pub portable_payout: bool,
}

pub const PORTABLE_PAYOUT_MAGIC: &[u8; 8] = b"MORPHPP1";
pub const PORTABLE_RIGHTS_EXCHANGE_MAGIC: &[u8; 8] = b"MORPHPR1";
pub const PORTABLE_PARTIAL_TRANSFER_MAGIC: &[u8; 8] = b"MORPHPT1";
pub const PORTABLE_PARTIAL_EXCHANGE_MAGIC: &[u8; 8] = b"MORPHPX1";
pub const PORTABLE_RENEWAL_MAGIC: &[u8; 8] = b"MORPHVR1";
pub const PORTABLE_RESERVE_EXIT_MAGIC: &[u8; 8] = b"MORPHRX1";
pub const PORTABLE_MANIFEST_LEN: usize = 101;
pub const PORTABLE_PAYOUT_TERMS_LEN: usize =
    8 + 4 * FACTORY_CLAIM_REGISTRY_BYTES_LEN + 4 * PORTABLE_MANIFEST_LEN;
pub const PORTABLE_PAYOUT_WITNESS_LEN: usize = PORTABLE_PAYOUT_TERMS_LEN + 128;
pub const PORTABLE_PARTIAL_LEG_LEN: usize =
    2 + 2 * FACTORY_CLAIM_REGISTRY_BYTES_LEN + PORTABLE_MANIFEST_LEN;
pub const PORTABLE_PARTIAL_TRANSFER_TERMS_LEN: usize = 8 + PORTABLE_PARTIAL_LEG_LEN;
pub const PORTABLE_PARTIAL_TRANSFER_WITNESS_LEN: usize = PORTABLE_PARTIAL_TRANSFER_TERMS_LEN + 64;
pub const PORTABLE_PARTIAL_EXCHANGE_TERMS_LEN: usize = 8 + 2 * PORTABLE_PARTIAL_LEG_LEN;
pub const PORTABLE_PARTIAL_EXCHANGE_WITNESS_LEN: usize = PORTABLE_PARTIAL_EXCHANGE_TERMS_LEN + 128;
pub const PORTABLE_VAULT_MARKER: u8 = 1;

pub fn portable_payout_digest(
    a_type: &[u8; 32],
    a: &FactoryMultiAssetStateHeader,
    b_type: &[u8; 32],
    b: &FactoryMultiAssetStateHeader,
    terms: &[u8],
) -> [u8; 32] {
    let anchor = |header: &FactoryMultiAssetStateHeader| {
        let raw = header.as_bytes();
        // Only the physical Vault outpoint commitment can change on renewal.
        blake2b256(&[b"MORPH_PORTABLE_PAYOUT_ALLOCATION_V1", &raw[..270], &raw[302..]])
    };
    blake2b256(&[
        b"MORPH_PORTABLE_ATOMIC_PAYOUT_V1", a_type, &anchor(a), b_type, &anchor(b), terms,
    ])
}

pub fn portable_renewal_digest(tx_hash: &[u8; 32], manifest: &[u8]) -> [u8; 32] {
    blake2b256(&[b"MORPH_PORTABLE_VAULT_RENEWAL_V1", tx_hash, manifest])
}

pub fn portable_partial_transfer_digest(
    type_hash: &[u8; 32], source: &FactoryMultiAssetStateHeader, terms: &[u8],
) -> [u8; 32] {
    blake2b256(&[b"MORPH_PORTABLE_PARTIAL_TRANSFER_V1", type_hash, source.as_bytes(), terms])
}

pub fn portable_partial_exchange_digest(
    types: &[[u8; 32]; 2], sources: [&FactoryMultiAssetStateHeader; 2], terms: &[u8],
) -> [u8; 32] {
    blake2b256(&[
        b"MORPH_PORTABLE_PARTIAL_EXCHANGE_V1",
        &types[0], sources[0].as_bytes(), &types[1], sources[1].as_bytes(), terms,
    ])
}

pub fn portable_reserve_exit_digest(tx_hash: &[u8; 32]) -> [u8; 32] {
    blake2b256(&[b"MORPH_PORTABLE_RESERVE_EXIT_V1", tx_hash])
}

pub fn factory_dispute_policy_commitment(since: u64) -> [u8; 32] {
    blake2b256(&[FACTORY_DISPUTE_DELAY_DOMAIN, &since.to_le_bytes()])
}

impl<'a> FactoryTypeProfile<'a> {
    pub fn parse(raw: &'a [u8]) -> Result<Self> {
        if !matches!(
            raw.len(),
            FACTORY_MULTI_ASSET_TYPE_ARGS_LEN | FACTORY_DISPUTE_TYPE_ARGS_LEN
        ) || &raw[..8] != FACTORY_MULTI_ASSET_TYPE_ARGS_MAGIC
            || read_u16(raw, 8) != 1
            || !matches!((raw.len(), read_u16(raw, 10)),
                (_, 0) | (FACTORY_MULTI_ASSET_TYPE_ARGS_LEN, 1))
            || raw[12..44] == [0; 32]
        {
            return mismatch();
        }
        let challenge_since = if raw.len() == FACTORY_DISPUTE_TYPE_ARGS_LEN {
            let since = read_u64(raw, 44);
            crate::validate_relative_block_since(since, crate::relative_block_since(1)?)?;
            Some(since)
        } else {
            None
        };
        Ok(Self {
            factory_id: &raw[12..44],
            challenge_since,
            portable_payout: read_u16(raw, 10) == 1,
        })
    }

    pub fn validate_header(&self, header: &FactoryMultiAssetStateHeader) -> Result<()> {
        if self.factory_id != header.factory_id()
            || match self.challenge_since {
                Some(since) => {
                    header.challenge_policy_commitment() != factory_dispute_policy_commitment(since)
                }
                None => header.phase() != FactoryPhase::Open,
            }
        {
            return mismatch();
        }
        Ok(())
    }

    pub fn validate_exact_source(&self, header: &FactoryMultiAssetStateHeader) -> Result<()> {
        self.validate_header(header)?;
        if self.challenge_since.is_some() && header.phase() != FactoryPhase::Selected {
            return mismatch();
        }
        Ok(())
    }
}

/// The exact all-member operation commits this allocation in its signing
/// digest. A portable vote on the same allocation has no spending authority.
pub fn parse_factory_cooperative_base(raw: &[u8]) -> Result<FactoryMultiAssetStateHeader<'_>> {
    if !raw.starts_with(FACTORY_COOPERATIVE_MAGIC) {
        return mismatch();
    }
    FactoryMultiAssetStateHeader::parse(&raw[FACTORY_COOPERATIVE_MAGIC.len()..])
}

pub fn validate_factory_cooperative_base(
    profile: &FactoryTypeProfile,
    live: &FactoryMultiAssetStateHeader,
    base: &FactoryMultiAssetStateHeader,
) -> Result<()> {
    profile.validate_header(live)?;
    profile.validate_header(base)?;
    if profile.challenge_since.is_none()
        || live.phase() != FactoryPhase::Open
        || !live.vaults_are_bound()
        || !live.same_identity(base)
        || !live.same_custody(base)
        || live.access_manifest_root() != base.access_manifest_root()
        || live.non_interference_digest() != base.non_interference_digest()
        || (live.as_bytes() != base.as_bytes()
            && (base.phase() != FactoryPhase::Challenging
                || base.update_number() <= live.update_number()))
    {
        return mismatch();
    }
    Ok(())
}

pub fn factory_cooperative_digest(
    base: &FactoryMultiAssetStateHeader,
    exact_operation_digest: &[u8; 32],
) -> [u8; 32] {
    blake2b256(&[
        FACTORY_COOPERATIVE_DOMAIN,
        base.as_bytes(),
        exact_operation_digest,
    ])
}

pub fn parse_factory_multi_asset_type_args(raw: &[u8]) -> Result<&[u8]> {
    Ok(FactoryTypeProfile::parse(raw)?.factory_id)
}
pub fn encode_factory_multi_asset_type_args(factory: &[u8; 32]) -> Result<[u8; 44]> {
    let mut raw = [0; 44];
    raw[..8].copy_from_slice(FACTORY_MULTI_ASSET_TYPE_ARGS_MAGIC);
    write_u16(&mut raw, 8, 1);
    raw[12..].copy_from_slice(factory);
    parse_factory_multi_asset_type_args(&raw)?;
    Ok(raw)
}

pub fn encode_factory_dispute_type_args(
    factory: &[u8; 32],
    since: u64,
) -> Result<[u8; FACTORY_DISPUTE_TYPE_ARGS_LEN]> {
    let mut raw = [0; FACTORY_DISPUTE_TYPE_ARGS_LEN];
    raw[..44].copy_from_slice(&encode_factory_multi_asset_type_args(factory)?);
    write_u64(&mut raw, 44, since);
    FactoryTypeProfile::parse(&raw)?;
    Ok(raw)
}

pub fn encode_factory_portable_payout_type_args(factory: &[u8; 32]) -> Result<[u8; 44]> {
    let mut raw = encode_factory_multi_asset_type_args(factory)?;
    write_u16(&mut raw, 10, 1);
    FactoryTypeProfile::parse(&raw)?;
    Ok(raw)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FactoryMultiAssetStateWitness<'a> {
    raw: &'a [u8],
    manifest: MultiAssetVaultManifest<'a>,
    points: &'a [u8],
    signatures: Option<FactorySignatureWitness<'a>>,
}
impl<'a> FactoryMultiAssetStateWitness<'a> {
    pub fn parse(raw: &'a [u8]) -> Result<Self> {
        if raw.len() < 24
            || raw.len() > 24 + 780 + 288 + 2068
            || &raw[..8] != FACTORY_MULTI_ASSET_STATE_WITNESS_MAGIC
            || read_u16(raw, 8) != FACTORY_MULTI_ASSET_STATE_WITNESS_FORMAT
            || read_u16(raw, 10) != 0
        {
            return mismatch();
        }
        let kind = read_u16(raw, 12);
        let count = read_u16(raw, 14) as usize;
        let len = read_u32(raw, 16) as usize;
        let siglen = read_u32(raw, 20) as usize;
        if !(1..=6).contains(&kind) || count > 8 || len > 780 || siglen > 2068 {
            return mismatch();
        }
        let end = 24 + len;
        let sigstart = end + 36 * count;
        if sigstart + siglen != raw.len() {
            return mismatch();
        }
        let manifest = MultiAssetVaultManifest::parse(&raw[24..end])?;
        let points = &raw[end..sigstart];
        let signatures = if siglen == 0 {
            None
        } else {
            Some(FactorySignatureWitness::parse(&raw[sigstart..])?)
        };
        let valid = match kind {
            FACTORY_STATE_WITNESS_ROOT => count == 0 && signatures.is_some(),
            FACTORY_STATE_WITNESS_UPDATE | FACTORY_STATE_WITNESS_PUBLISH_VOTE => {
                count == manifest.count() && signatures.is_some()
            }
            _ => count == manifest.count() && signatures.is_none(),
        };
        if !valid {
            return mismatch();
        }
        Ok(Self {
            raw,
            manifest,
            points,
            signatures,
        })
    }
    pub fn kind(&self) -> u16 {
        read_u16(self.raw, 12)
    }
    pub fn manifest(&self) -> &MultiAssetVaultManifest<'a> {
        &self.manifest
    }
    pub fn points(&self) -> &'a [u8] {
        self.points
    }
    pub fn signatures(&self) -> Result<&FactorySignatureWitness<'a>> {
        self.signatures
            .as_ref()
            .ok_or(ScriptError::ParticipantWitnessMissing)
    }
    pub fn validate_header(&self, header: &FactoryMultiAssetStateHeader) -> Result<()> {
        if self.manifest.count() != header.vault_count()
            || self.manifest.commitment() != header.content_root()
        {
            return mismatch();
        }
        if header.vaults_are_bound() {
            if multi_asset_outpoint_set_commitment(
                header.content_root(),
                header.vault_count(),
                self.points,
            )?
            .as_slice()
                != header.outpoint_root()
            {
                return mismatch();
            }
        } else if !self.points.is_empty() {
            return mismatch();
        }
        Ok(())
    }
}
