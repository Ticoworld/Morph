//! Research-only ownership ledger for claims kept independent from Factory
//! governance. This model is intentionally separate from the current Factory
//! wire formats and is used to state the invariants exercised by the VM claim
//! cell fixtures.
use crate::Bytes32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExperimentalClaim {
    pub id: Bytes32,
    pub beneficiary_lock_hash: Bytes32,
    pub amount: u64,
    pub settled: u64,
    pub backing: u64,
}

impl ExperimentalClaim {
    pub fn outstanding(&self) -> Option<u64> {
        self.amount.checked_sub(self.settled)
    }

    pub fn validate(&self) -> bool {
        self.outstanding()
            .is_some_and(|remaining| self.backing >= remaining)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExperimentalOwnershipLedger {
    pub factory_unencumbered: u64,
    pub claims: Vec<ExperimentalClaim>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExperimentalClaimRegistry {
    pub claims: Vec<ExperimentalClaim>,
    pub outstanding_backing: u64,
}

impl ExperimentalClaimRegistry {
    pub fn new(claims: Vec<ExperimentalClaim>) -> Option<Self> {
        let registry = Self {
            claims,
            outstanding_backing: 0,
        };
        registry.recompute().map(|outstanding_backing| Self {
            outstanding_backing,
            ..registry
        })
    }

    fn recompute(&self) -> Option<u64> {
        let ordered = self.claims.windows(2).all(|pair| pair[0].id < pair[1].id);
        if !ordered || !self.claims.iter().all(ExperimentalClaim::validate) {
            return None;
        }
        self.claims
            .iter()
            .try_fold(0u64, |total, claim| total.checked_add(claim.outstanding()?))
    }

    pub fn validate(&self) -> bool {
        self.recompute() == Some(self.outstanding_backing)
    }

    pub fn recover(&mut self, id: Bytes32, amount: u64) -> bool {
        let Some(claim) = self.claims.iter_mut().find(|claim| claim.id == id) else {
            return false;
        };
        let Some(remaining) = claim.outstanding() else {
            return false;
        };
        if amount == 0 || amount > remaining || claim.backing < amount {
            return false;
        }
        claim.settled += amount;
        claim.backing -= amount;
        self.outstanding_backing = self.outstanding_backing.saturating_sub(amount);
        self.validate()
    }

    pub fn all_settled(&self) -> bool {
        self.validate() && self.outstanding_backing == 0
    }
}

impl ExperimentalOwnershipLedger {
    pub fn outstanding_total(&self) -> Option<u64> {
        self.claims
            .iter()
            .try_fold(0u64, |total, claim| total.checked_add(claim.outstanding()?))
    }

    pub fn settled_total(&self) -> Option<u64> {
        self.claims
            .iter()
            .try_fold(0u64, |total, claim| total.checked_add(claim.settled))
    }

    pub fn validate(&self) -> bool {
        let unique = self.claims.windows(2).all(|pair| pair[0].id < pair[1].id);
        unique
            && self.claims.iter().all(ExperimentalClaim::validate)
            && self.outstanding_total().is_some_and(|_| {
                self.claims.iter().all(|claim| {
                    claim
                        .outstanding()
                        .is_some_and(|remaining| claim.backing >= remaining)
                })
            })
            && self.factory_unencumbered > 0
    }

    pub fn recover(&mut self, id: Bytes32, amount: u64) -> bool {
        let Some(claim) = self.claims.iter_mut().find(|claim| claim.id == id) else {
            return false;
        };
        let Some(remaining) = claim.outstanding() else {
            return false;
        };
        if amount == 0 || amount > remaining || claim.backing < amount {
            return false;
        }
        claim.settled += amount;
        claim.backing -= amount;
        self.validate()
    }

    pub fn governance_continuation(&self, factory_unencumbered: u64) -> Option<Self> {
        let next = Self {
            factory_unencumbered,
            claims: self.claims.clone(),
        };
        next.validate().then_some(next)
    }

    pub fn cooperative_retirement(&self) -> bool {
        self.validate()
            && self.claims.iter().all(|claim| {
                claim
                    .outstanding()
                    .is_some_and(|remaining| claim.backing >= remaining)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn claim() -> ExperimentalClaim {
        ExperimentalClaim {
            id: [1; 32],
            beneficiary_lock_hash: [2; 32],
            amount: 50,
            settled: 0,
            backing: 50,
        }
    }

    #[test]
    fn governance_keeps_outstanding_claim_and_recovery_is_single_use() {
        let mut ledger = ExperimentalOwnershipLedger {
            factory_unencumbered: 100,
            claims: vec![claim()],
        };
        assert!(ledger.validate());
        let next = ledger.governance_continuation(90).unwrap();
        assert_eq!(next.outstanding_total(), Some(50));
        assert!(ledger.recover([1; 32], 50));
        assert_eq!(ledger.settled_total(), Some(50));
        assert!(!ledger.recover([1; 32], 1));
    }

    #[test]
    fn retirement_requires_backing_for_every_outstanding_claim() {
        let mut claim = claim();
        claim.backing = 49;
        let ledger = ExperimentalOwnershipLedger {
            factory_unencumbered: 100,
            claims: vec![claim],
        };
        assert!(!ledger.cooperative_retirement());
    }

    #[test]
    fn bounded_registry_preserves_unrelated_claims_and_aggregate() {
        let mut registry = ExperimentalClaimRegistry::new(vec![
            ExperimentalClaim {
                amount: 100,
                backing: 100,
                ..claim()
            },
            ExperimentalClaim {
                id: [3; 32],
                beneficiary_lock_hash: [4; 32],
                amount: 150,
                settled: 0,
                backing: 150,
            },
            ExperimentalClaim {
                id: [5; 32],
                beneficiary_lock_hash: [6; 32],
                amount: 250,
                settled: 0,
                backing: 250,
            },
        ])
        .unwrap();
        assert_eq!(registry.outstanding_backing, 500);
        assert!(registry.recover([5; 32], 250));
        assert_eq!(registry.outstanding_backing, 250);
        assert_eq!(registry.claims[0].outstanding(), Some(100));
        assert_eq!(registry.claims[1].outstanding(), Some(150));
        assert_eq!(registry.claims[2].outstanding(), Some(0));
        assert!(!registry.recover([5; 32], 1));
    }
}
