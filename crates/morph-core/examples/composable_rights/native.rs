//! Synthetic core adapter for the proposed Open native CKB profile.
use super::{agreement, ckb_pair, model::*, synthetic};

/// These observations stand in for independently verified core operations.
/// The harness supplies them directly. A live adapter must establish them from core.
struct RosterSource {
    factory: Id,
    round: Id,
    root: Id,
}

impl RosterSource {
    fn observed(factory: &Factory) -> Self {
        Self {
            factory: factory.core.factory,
            round: factory.core.round,
            root: factory.core.economic_root,
        }
    }

    fn check(&self, current: &Factory) -> Result<()> {
        current.validate()?;
        if (self.factory, self.round, self.root)
            != (
                current.core.factory,
                current.core.round,
                current.core.economic_root,
            )
        {
            return Err(Error::Stale);
        }
        Ok(())
    }
}

struct WithdrawalObservation {
    spent: OutPoint,
    bound: Backing,
    payment: Payment,
}

struct Core {
    factories: [Factory; 2],
}

impl Core {
    fn new(factories: [Factory; 2]) -> Result<Self> {
        for factory in &factories {
            factory.validate()?;
            if factory.core.backing.len() != 1
                || factory.core.backing[0].asset != Asset::Ckb
                || factory.core.backing[0].business > u128::from(u64::MAX)
            {
                return Err(Error::Context);
            }
        }
        let [a, b] = &factories;
        if a.core.chain != b.core.chain
            || a.core.factory == b.core.factory
            || a.core.backing[0].outpoint == b.core.backing[0].outpoint
        {
            return Err(Error::Context);
        }
        Ok(Self { factories })
    }

    fn transfer(&mut self, signed: &Agreement) -> Result<()> {
        if let [a, b] = signed.transfer.legs.as_slice() {
            if a.factory == b.factory || a.from != b.to || b.from != a.to {
                return Err(Error::Context);
            }
        }
        let successors = stage_transfer(&self.factories, signed, SourceBinding::ExactVault)?
            .into_iter()
            .map(|(side, allocation)| {
                let mut next = self.factories[side].with_allocation(allocation)?;
                advance_round(&mut next);
                Ok((side, next))
            })
            .collect::<Result<Vec<_>>>()?;
        for (side, next) in successors {
            self.factories[side] = next;
        }
        Ok(())
    }

    fn govern(&mut self, side: usize, observed: RosterSource, successor: Id) -> Result<()> {
        let current = &mut self.factories[side];
        observed.check(current)?;
        if successor == [0; 32] {
            return Err(Error::Context);
        }
        current.core.governance = successor;
        advance_round(current);
        Ok(())
    }

    fn withdraw(
        &mut self,
        side: usize,
        request: &Withdrawal,
        signature: &[u8],
        observed: WithdrawalObservation,
    ) -> Result<Payment> {
        let current = &self.factories[side];
        let (allocation, payment) =
            stage_withdrawal(current, request, signature, SourceBinding::ExactVault)?;
        let old = &current.core.backing[0];
        let peer = &self.factories[1 - side].core.backing[0];
        if observed.payment != payment
            || observed.spent != old.outpoint
            || observed.bound.outpoint != request.successor
            || observed.bound.outpoint == peer.outpoint
            || observed.bound.asset != old.asset
            || observed.bound.lock != old.lock
            || old.business.checked_sub(payment.quantity) != Some(observed.bound.business)
        {
            return Err(Error::Custody);
        }
        let mut next = current.clone();
        next.core.backing[0] = observed.bound;
        let mut next = next.with_allocation(allocation)?;
        advance_round(&mut next);
        self.factories[side] = next;
        Ok(payment)
    }

    /// Called after core has authorized the exact terminal operation.
    fn retire(&mut self, side: usize, observed: RosterSource) -> Result<(u64, u64)> {
        let current = &mut self.factories[side];
        observed.check(current)?;
        if !current.allocation.buckets.is_empty() || current.core.backing[0].business != 0 {
            return Err(Error::Custody);
        }
        current.core.phase = Phase::Retired;
        Ok((current.core.reserve_ckb, current.core.carrier_ckb))
    }
}

fn advance_round(factory: &mut Factory) {
    let core = &mut factory.core;
    core.round = morph_script_common::blake2b256(&[
        b"MORPH_NATIVE_REFERENCE_ROUND_V1",
        &core.factory,
        &core.round,
        &core.economic_root,
        &core.governance,
    ]);
}

fn native_leg(f: &Factory, from: &Owner, to: &Owner, quantity: u128) -> Result<Leg> {
    Ok(Leg {
        source: f.source(SourceBinding::ExactVault)?,
        factory: f.core.factory,
        asset: Asset::Ckb,
        from: from.clone(),
        to: to.clone(),
        amount: quantity,
    })
}

fn partial(factories: &[Factory; 2]) -> Result<Agreement> {
    let (alice_key, alice) = synthetic(7);
    let (bob_key, bob) = synthetic(9);
    agreement(
        vec![
            native_leg(&factories[0], &alice, &bob, 75)?,
            native_leg(&factories[1], &bob, &alice, 125)?,
        ],
        &[&alice_key, &bob_key],
    )
}

fn settle(core: &mut Core, side: usize, seed: u8, quantity: u128) -> Result<()> {
    let (key, owner) = synthetic(seed);
    let current = &core.factories[side];
    let old = &current.core.backing[0];
    let successor = OutPoint {
        transaction: current.core.round,
        index: 0,
    };
    let request = Withdrawal {
        version: 1,
        source: current.source(SourceBinding::ExactVault)?,
        asset: Asset::Ckb,
        owner: owner.clone(),
        amount: quantity,
        successor,
    };
    let signature = request.approve(&key)?;
    let observed = WithdrawalObservation {
        spent: old.outpoint,
        bound: Backing {
            business: old.business - quantity,
            outpoint: successor,
            ..old.clone()
        },
        payment: Payment {
            asset: Asset::Ckb,
            quantity,
            payout_lock: owner.payout_lock,
        },
    };
    assert_eq!(
        core.withdraw(side, &request, &signature, observed)?
            .quantity,
        quantity
    );
    Ok(())
}

pub fn lifecycle() -> Result<()> {
    let (sources, _) = ckb_pair()?;
    let mut core = Core::new(sources.clone())?;
    let (alice_key, alice) = synthetic(7);
    let (bob_key, bob) = synthetic(9);
    let (_, carol) = synthetic(11);

    let first = partial(&core.factories)?;
    core.transfer(&first)?;
    assert_eq!(core.factories[0].allocation.balance(Asset::Ckb, &bob), 75);
    assert_eq!(
        core.factories[1].allocation.balance(Asset::Ckb, &alice),
        125
    );
    println!("partial exchange: 75 for 125; acquired balances verified");

    let reverse = agreement(
        vec![
            native_leg(&core.factories[0], &bob, &alice, 75)?,
            native_leg(&core.factories[1], &alice, &bob, 125)?,
        ],
        &[&bob_key, &alice_key],
    )?;
    core.transfer(&reverse)?;
    assert_eq!(core.factories[0].allocation.balance(Asset::Ckb, &bob), 0);
    assert_eq!(core.factories[1].allocation.balance(Asset::Ckb, &alice), 0);
    core.transfer(&partial(&core.factories)?)?;
    let local = agreement(
        vec![native_leg(&core.factories[0], &bob, &carol, 25)?],
        &[&bob_key],
    )?;
    core.transfer(&local)?;
    for (side, before) in sources.iter().enumerate() {
        let root = core.factories[side].core.economic_root;
        core.govern(
            side,
            RosterSource::observed(&core.factories[side]),
            [81 + side as u8; 32],
        )?;
        assert_eq!(core.factories[side].core.economic_root, root);
        assert_eq!(core.factories[side].core.backing, before.core.backing);
    }
    println!(
        "full acquired balances exchanged back, exchange repeated, 25 transferred locally, governance preserved backing"
    );

    for (side, seed, amount) in [
        (0, 7, 225),
        (0, 9, 50),
        (0, 11, 25),
        (1, 9, 275),
        (1, 7, 125),
    ] {
        settle(&mut core, side, seed, amount)?;
    }
    for side in 0..2 {
        let authorization = RosterSource::observed(&core.factories[side]);
        assert_eq!(core.retire(side, authorization)?, (400, 1_000));
        assert_eq!(core.factories[side].core.phase, Phase::Retired);
    }
    println!(
        "five independent settlements: A 300, B 400; both retired with separate 400 reserve and 1000 carrier"
    );
    Ok(())
}

#[test]
fn native_reference_lifecycle() -> Result<()> {
    lifecycle()
}

#[test]
fn native_shared_round_rejects_pending_operations_in_both_orders() -> Result<()> {
    let (sources, _) = ckb_pair()?;
    let signed = partial(&sources)?;
    let mut core = Core::new(sources.clone())?;
    let pending = RosterSource::observed(&sources[0]);
    core.transfer(&signed)?;
    assert_eq!(core.govern(0, pending, [81; 32]), Err(Error::Stale));
    let confirmed = core.factories;
    let mut core = Core::new(sources.clone())?;
    core.govern(0, RosterSource::observed(&sources[0]), [81; 32])?;
    let before = core.factories.clone();
    assert_eq!(core.transfer(&signed), Err(Error::Stale));
    assert_eq!(core.factories, before);

    // Supply the restored canonical predecessor and reapply the retained approval.
    let mut restored = Core::new(sources)?;
    restored.transfer(&signed)?;
    assert_eq!(restored.factories, confirmed);
    Ok(())
}

#[test]
fn native_exchange_requires_both_exact_vault_bindings() -> Result<()> {
    let (mut sources, _) = ckb_pair()?;
    let signed = partial(&sources)?;
    sources[1].core.backing[0].outpoint.index += 1;
    let mut core = Core::new(sources.clone())?;
    assert_eq!(core.transfer(&signed), Err(Error::Stale));
    assert_eq!(core.factories, sources);
    Ok(())
}
