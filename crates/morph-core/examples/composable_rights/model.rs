//! Provisional host model. A core adapter must supply authenticated live views.
use k256::ecdsa::{
    Signature, SigningKey, VerifyingKey,
    signature::hazmat::{PrehashSigner, PrehashVerifier},
};
use morph_script_common::blake2b256;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub type Id = [u8; 32];
pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("invalid or incompatible Factory context")]
    Context,
    #[error("stale allocation or missing Factory")]
    Stale,
    #[error("invalid entitlement, asset or amount")]
    Entitlement,
    #[error("quantity overflow or insufficient balance")]
    Quantity,
    #[error("operation lacks valid owner authorization")]
    Authorization,
    #[error("invalid custody backing or successor")]
    Custody,
    #[error("invalid reference encoding")]
    Encoding,
}

impl From<serde_json::Error> for Error {
    fn from(_: serde_json::Error) -> Self {
        Self::Encoding
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum Asset {
    Ckb,
    Token { type_hash: Id },
}

/// A fungible bucket may merge only when both owner key and payout lock match.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(deny_unknown_fields)]
pub struct Owner {
    pub key: Vec<u8>,
    pub payout_lock: Id,
}

impl Owner {
    pub fn new(key: &SigningKey, payout_lock: Id) -> Self {
        Self {
            key: key.verifying_key().to_sec1_point(true).as_bytes().to_vec(),
            payout_lock,
        }
    }

    fn verifier(&self) -> Result<VerifyingKey> {
        if self.key.len() != 33 || self.payout_lock == [0; 32] {
            return Err(Error::Entitlement);
        }
        VerifyingKey::from_sec1_bytes(&self.key).map_err(|_| Error::Entitlement)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(deny_unknown_fields)]
pub struct Bucket {
    pub asset: Asset,
    pub owner: Owner,
    pub amount: u128,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct OutPoint {
    pub transaction: Id,
    pub index: u32,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Backing {
    pub asset: Asset,
    pub business: u128,
    pub lock: Id,
    pub outpoint: OutPoint,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub enum Phase {
    Open,
    Challenging,
    Selected,
    Retired,
}

/// Output of a provisional core adapter, never trusted from an owner's package.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CoreView {
    pub chain: Id,
    pub factory: Id,
    pub authority_type: Id,
    pub capability: u16,
    pub governance: Id,
    pub round: Id,
    pub phase: Phase,
    pub reserve_ckb: u64,
    pub carrier_ckb: u64,
    pub backing: Vec<Backing>,
    pub economic_root: Id,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Allocation {
    pub sequence: u64,
    pub buckets: Vec<Bucket>,
}

impl Allocation {
    pub fn root(&self) -> Result<Id> {
        let bytes = serde_json::to_vec(self)?;
        Ok(blake2b256(&[
            b"MORPH_COMPOSABLE_MODEL_ALLOCATION_V1",
            &bytes,
        ]))
    }

    pub fn total(&self, asset: Asset) -> Result<u128> {
        self.buckets
            .iter()
            .filter(|b| b.asset == asset)
            .try_fold(0u128, |sum, b| {
                sum.checked_add(b.amount).ok_or(Error::Quantity)
            })
    }

    pub fn balance(&self, asset: Asset, owner: &Owner) -> u128 {
        self.buckets
            .iter()
            .find(|b| b.asset == asset && &b.owner == owner)
            .map_or(0, |b| b.amount)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Factory {
    pub core: CoreView,
    pub allocation: Allocation,
}

#[derive(Clone, Copy)]
pub enum SourceBinding {
    LogicalCustody,
    ExactVault,
}

impl Factory {
    pub fn validate(&self) -> Result<()> {
        let core = &self.core;
        if core.capability != 1
            || core.phase != Phase::Open
            || core.chain == [0; 32]
            || core.factory == [0; 32]
            || core.authority_type == [0; 32]
            || core.governance == [0; 32]
            || core.round == [0; 32]
            || core.economic_root != self.allocation.root()?
            || core.backing.is_empty()
            || !core.backing.windows(2).all(|p| p[0].asset < p[1].asset)
        {
            return Err(Error::Context);
        }
        let mut points = BTreeSet::new();
        for vault in &core.backing {
            if vault.lock == [0; 32]
                || vault.outpoint.transaction == [0; 32]
                || !points.insert((vault.outpoint.transaction, vault.outpoint.index))
                || self.allocation.total(vault.asset)? > vault.business
                || matches!(vault.asset, Asset::Token { type_hash } if type_hash == [0; 32])
            {
                return Err(Error::Custody);
            }
        }
        if !self
            .allocation
            .buckets
            .windows(2)
            .all(|p| (p[0].asset, &p[0].owner) < (p[1].asset, &p[1].owner))
        {
            return Err(Error::Entitlement);
        }
        for bucket in &self.allocation.buckets {
            bucket.owner.verifier()?;
            if bucket.amount == 0 || !core.backing.iter().any(|v| v.asset == bucket.asset) {
                return Err(Error::Entitlement);
            }
        }
        Ok(())
    }

    /// Physical Vault references are resolved by core. All other context is signed.
    pub fn anchor(&self) -> Result<Id> {
        self.source(SourceBinding::LogicalCustody)
    }

    pub fn source(&self, binding: SourceBinding) -> Result<Id> {
        self.validate()?;
        if matches!(binding, SourceBinding::ExactVault) {
            return digest(b"MORPH_NATIVE_REFERENCE_SOURCE_V1", &self.core);
        }
        let mut logical = self.core.clone();
        for vault in &mut logical.backing {
            vault.outpoint = OutPoint {
                transaction: [0; 32],
                index: 0,
            };
        }
        let bytes = serde_json::to_vec(&logical)?;
        Ok(blake2b256(&[b"MORPH_COMPOSABLE_MODEL_SOURCE_V1", &bytes]))
    }

    fn successor(&self, balances: BTreeMap<(Asset, Owner), u128>) -> Result<Allocation> {
        let sequence = self
            .allocation
            .sequence
            .checked_add(1)
            .ok_or(Error::Quantity)?;
        let buckets = balances
            .into_iter()
            .filter(|(_, amount)| *amount != 0)
            .map(|((asset, owner), amount)| Bucket {
                asset,
                owner,
                amount,
            })
            .collect();
        Ok(Allocation { sequence, buckets })
    }

    pub fn with_allocation(&self, allocation: Allocation) -> Result<Self> {
        let mut core = self.core.clone();
        core.economic_root = allocation.root()?;
        let next = Self { core, allocation };
        next.validate()?;
        Ok(next)
    }

    fn balances(&self) -> BTreeMap<(Asset, Owner), u128> {
        self.allocation
            .buckets
            .iter()
            .map(|b| ((b.asset, b.owner.clone()), b.amount))
            .collect()
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Leg {
    pub factory: Id,
    pub source: Id,
    pub asset: Asset,
    pub from: Owner,
    pub to: Owner,
    pub amount: u128,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Transfer {
    pub version: u16,
    pub legs: Vec<Leg>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Agreement {
    pub transfer: Transfer,
    /// Signature i is made by leg i's current owner over all legs.
    pub signatures: Vec<Vec<u8>>,
}

fn digest(domain: &[u8], terms: &impl Serialize) -> Result<Id> {
    Ok(blake2b256(&[domain, &serde_json::to_vec(terms)?]))
}

fn sign(key: &SigningKey, digest: &Id) -> Result<Vec<u8>> {
    let signature: Signature = key.sign_prehash(digest).map_err(|_| Error::Authorization)?;
    Ok(signature.to_bytes().to_vec())
}

fn verify(owner: &Owner, digest: &Id, signature: &[u8]) -> Result<()> {
    let signature = Signature::from_slice(signature).map_err(|_| Error::Authorization)?;
    owner
        .verifier()?
        .verify_prehash(digest, &signature)
        .map_err(|_| Error::Authorization)
}

impl Transfer {
    fn digest(&self) -> Result<Id> {
        digest(b"MORPH_COMPOSABLE_MODEL_TRANSFER_V1", self)
    }

    pub fn approve(&self, key: &SigningKey) -> Result<Vec<u8>> {
        sign(key, &self.digest()?)
    }
}

pub fn apply(factories: &mut [Factory], agreement: &Agreement) -> Result<()> {
    let successors = stage_transfer(factories, agreement, SourceBinding::LogicalCustody)?
        .into_iter()
        .map(|(index, allocation)| Ok((index, factories[index].with_allocation(allocation)?)))
        .collect::<Result<Vec<_>>>()?;
    for (index, next) in successors {
        factories[index] = next;
    }
    Ok(())
}

/// Verify all owner approvals and stage allocations indexed by the supplied source slice.
/// Core adopts the entire batch in one transition.
pub fn stage_transfer(
    factories: &[Factory],
    agreement: &Agreement,
    binding: SourceBinding,
) -> Result<Vec<(usize, Allocation)>> {
    let Transfer { version, legs } = &agreement.transfer;
    if *version != 1 || !(1..=2).contains(&legs.len()) || legs.len() != agreement.signatures.len() {
        return Err(Error::Authorization);
    }
    let digest = agreement.transfer.digest()?;
    let mut indices = Vec::with_capacity(legs.len());
    let mut staged = BTreeMap::new();
    let mut chain = None;
    // Fund every debit from the source allocation, including for same-Factory swaps.
    for (leg, signature) in legs.iter().zip(&agreement.signatures) {
        if leg.amount == 0 || leg.from == leg.to {
            return Err(Error::Entitlement);
        }
        leg.to.verifier()?;
        let mut matches = factories
            .iter()
            .enumerate()
            .filter(|(_, f)| f.core.factory == leg.factory);
        let (index, factory) = matches.next().ok_or(Error::Stale)?;
        if matches.next().is_some() || factory.source(binding)? != leg.source {
            return Err(Error::Stale);
        }
        if chain
            .replace(factory.core.chain)
            .is_some_and(|c| c != factory.core.chain)
        {
            return Err(Error::Context);
        }
        verify(&leg.from, &digest, signature)?;
        let balances = staged.entry(index).or_insert_with(|| factory.balances());
        let balance = balances
            .get_mut(&(leg.asset, leg.from.clone()))
            .ok_or(Error::Quantity)?;
        *balance = balance.checked_sub(leg.amount).ok_or(Error::Quantity)?;
        indices.push(index);
    }
    for (index, leg) in indices.into_iter().zip(legs) {
        let balance = staged
            .get_mut(&index)
            .unwrap()
            .entry((leg.asset, leg.to.clone()))
            .or_default();
        *balance = balance.checked_add(leg.amount).ok_or(Error::Quantity)?;
    }
    staged
        .into_iter()
        .map(|(index, balances)| Ok((index, factories[index].successor(balances)?)))
        .collect()
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Withdrawal {
    pub version: u16,
    pub source: Id,
    pub asset: Asset,
    pub owner: Owner,
    pub amount: u128,
    pub successor: OutPoint,
}

impl Withdrawal {
    fn digest(&self) -> Result<Id> {
        digest(b"MORPH_COMPOSABLE_MODEL_WITHDRAWAL_V1", self)
    }

    pub fn approve(&self, key: &SigningKey) -> Result<Vec<u8>> {
        sign(key, &self.digest()?)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Payment {
    pub asset: Asset,
    pub quantity: u128,
    pub payout_lock: Id,
}

/// Model an independently authorized settlement and its required custody effect.
/// An adapter must enforce the actual Vault spend and exact recipient output.
pub fn withdraw(factory: &mut Factory, request: &Withdrawal, signature: &[u8]) -> Result<Payment> {
    let (allocation, payment) =
        stage_withdrawal(factory, request, signature, SourceBinding::LogicalCustody)?;
    let mut next = factory.clone();
    let vault = next
        .core
        .backing
        .iter_mut()
        .find(|v| v.asset == payment.asset)
        .ok_or(Error::Custody)?;
    vault.business = vault
        .business
        .checked_sub(payment.quantity)
        .ok_or(Error::Custody)?;
    vault.outpoint = request.successor;
    *factory = next.with_allocation(allocation)?;
    Ok(payment)
}

/// Stage a successor allocation and the exact payment effect core must authenticate.
pub fn stage_withdrawal(
    factory: &Factory,
    request: &Withdrawal,
    signature: &[u8],
    binding: SourceBinding,
) -> Result<(Allocation, Payment)> {
    if request.version != 1 || request.source != factory.source(binding)? {
        return Err(Error::Stale);
    }
    if request.amount == 0 {
        return Err(Error::Entitlement);
    }
    verify(&request.owner, &request.digest()?, signature)?;
    if request.successor.transaction == [0; 32]
        || factory
            .core
            .backing
            .iter()
            .any(|v| v.outpoint == request.successor)
    {
        return Err(Error::Custody);
    }
    let mut balances = factory.balances();
    let source = balances
        .get_mut(&(request.asset, request.owner.clone()))
        .ok_or(Error::Quantity)?;
    *source = source.checked_sub(request.amount).ok_or(Error::Quantity)?;
    Ok((
        factory.successor(balances)?,
        Payment {
            asset: request.asset,
            quantity: request.amount,
            payout_lock: request.owner.payout_lock,
        },
    ))
}
