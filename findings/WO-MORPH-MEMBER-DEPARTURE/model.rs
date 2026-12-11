//! Bounded policy model. Approvals stand for authenticated signatures over exact terms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Member {
    Alice,
    Bob,
    Charlie,
    Dana,
}

use Member::{Alice, Bob, Charlie, Dana};

const OLD: [Member; 3] = [Alice, Bob, Charlie];
const NEW: [Member; 2] = [Bob, Charlie];
const CHILD_KEYS: [Member; 2] = [Bob, Dana];
const VAULT_FLOOR: u64 = 161;
const MAX_LANE: u64 = 10_000;
const CHALLENGE_BLOCKS: u32 = 12;
const CARRIER_FLOOR: u64 = 529;
const WALLET_FLOOR: u64 = 61;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Point(u32, u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Cell {
    point: Point,
    owner: Member,
    value: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Resolved,
    Open,
    Challenging,
    Unbound,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Source {
    network: u32,
    deployment: u32,
    factory: Point,
    state: Point,
    vault: Point,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Factory<const N: usize> {
    source: Source,
    phase: Phase,
    claims: [u64; N],
    reserve: u64,
    carrier: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Terms {
    source: Source,
    selected: [u64; 3],
    // Explicit unanimous division of the two shared lanes.
    reserve_shares: [u64; 3],
    carrier_shares: [u64; 3],
    payouts: [Cell; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Root {
    inputs: [Cell; 2],
    factory: Factory<2>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Close(Terms),
    Root(Root),
    Fund(Root),
    Open(Factory<2>, u32),
    Update(Factory<2>, [u64; 2], u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Approval(Member, Action);

fn approvals<const N: usize>(members: [Member; N], action: Action) -> [Approval; N] {
    members.map(|member| Approval(member, action))
}

fn authorized(action: Action, members: &[Member], evidence: &[Approval]) -> bool {
    members.len() == evidence.len()
        && members
            .iter()
            .zip(evidence)
            .all(|(&member, &approval)| approval == Approval(member, action))
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Ledger {
    old: Option<Factory<3>>,
    wallet: [Option<Cell>; 3],
    new: Option<Factory<2>>,
    child: Option<Point>,
    // Independent child recovery value, including its own externally funded carrier.
    child_paid: u64,
}

type Result = std::result::Result<(), &'static str>;

impl Ledger {
    fn close(&mut self, terms: Terms, signatures: &[Approval]) -> Result {
        let old = self.old.ok_or("old State spent")?;
        if old.source != terms.source || old.phase != Phase::Resolved {
            return Err("wrong source or phase");
        }
        if !authorized(Action::Close(terms), &OLD, signatures) {
            return Err("unanimous exact close required");
        }
        if terms
            .reserve_shares
            .into_iter()
            .chain(terms.carrier_shares)
            .any(|amount| amount > MAX_LANE)
            || terms.selected != old.claims
            || terms.reserve_shares.iter().sum::<u64>() != old.reserve
            || terms.carrier_shares.iter().sum::<u64>() != old.carrier
        {
            return Err("wrong selected allocation or shared funding");
        }
        let tx = terms.payouts[0].point.0;
        for (index, owner) in OLD.into_iter().enumerate() {
            let payout = terms.payouts[index];
            if payout.owner != owner
                || payout.point != Point(tx, index as u8)
                || tx <= old.source.state.0.max(old.source.vault.0)
                || payout.value < WALLET_FLOOR
                || payout.value
                    != old.claims[index] + terms.reserve_shares[index] + terms.carrier_shares[index]
            {
                return Err("wrong recipient, amount or output");
            }
        }
        self.old = None;
        self.wallet = terms.payouts.map(Some);
        Ok(())
    }

    fn fund(&mut self, root: Root, signatures: &[Approval], delivered: &[Member]) -> Result {
        let factory = root.factory;
        let tx = factory.source.state.0;
        if self.old.is_some()
            || self.new.is_some()
            || [self.wallet[1], self.wallet[2]] != root.inputs.map(Some)
            || factory.source.factory != root.inputs[0].point
            || factory.source.state != Point(tx, 0)
            || factory.source.vault != Point(tx, 1)
            || tx <= root.inputs[0].point.0.max(root.inputs[1].point.0)
            || factory.source.network != 1
            || factory.source.deployment != 1
        {
            return Err("wrong funding inputs or fresh identity");
        }
        if !authorized(
            Action::Root(root),
            &NEW,
            signatures.get(..2).unwrap_or_default(),
        ) || !authorized(
            Action::Fund(root),
            &NEW,
            signatures.get(2..).unwrap_or_default(),
        ) || delivered != NEW
        {
            return Err("root, wallet and complete recovery delivery required");
        }
        // Bob supplies the reserve and carrier. Charlie contributes only his claim.
        if factory.phase != Phase::Unbound
            || factory
                .claims
                .into_iter()
                .chain([factory.reserve, factory.carrier])
                .any(|amount| amount > MAX_LANE)
            || factory.reserve < VAULT_FLOOR
            || factory.carrier < CARRIER_FLOOR
            || factory.claims[0] == 0
            || factory.claims[1] == 0
            || root.inputs[0].value != factory.claims[0] + factory.reserve + factory.carrier
            || root.inputs[1].value != factory.claims[1]
        {
            return Err("wrong funding lanes or recovery geometry");
        }
        self.wallet[1..].fill(None);
        self.new = Some(factory);
        Ok(())
    }

    fn activate(&mut self, vault: Point, tx: u32) -> Result {
        let factory = self.new.as_mut().ok_or("no fresh Factory")?;
        if factory.phase != Phase::Unbound
            || factory.source.vault != vault
            || tx <= factory.source.state.0
        {
            return Err("wrong activation source");
        }
        factory.source.state = Point(tx, 0);
        factory.phase = Phase::Resolved;
        Ok(())
    }

    fn update(&mut self, action: Action, signatures: &[Approval]) -> Result {
        let factory = self.new.as_mut().ok_or("no fresh Factory")?;
        let (before, claims, tx, phase) = match action {
            Action::Update(before, claims, tx) => (before, claims, tx, Phase::Resolved),
            Action::Open(before, tx) => (before, before.claims, tx, Phase::Open),
            _ => return Err("wrong signature role"),
        };
        if *factory != before
            || factory.phase != Phase::Resolved
            || tx <= factory.source.state.0
            || claims.iter().any(|&amount| amount > MAX_LANE)
            || claims.iter().sum::<u64>() != factory.claims.iter().sum::<u64>()
            || claims.iter().any(|&claim| claim < WALLET_FLOOR)
            || !authorized(action, &NEW, signatures)
        {
            return Err("invalid successor operation");
        }
        factory.claims = claims;
        factory.source.state = Point(tx, 0);
        factory.phase = phase;
        Ok(())
    }

    fn fallback(&mut self, source: Source, tx: u32) -> Result {
        let factory = self.new.as_mut().ok_or("no fresh Factory")?;
        if factory.source != source || factory.phase != Phase::Open || tx <= source.state.0 {
            return Err("wrong fallback source");
        }
        factory.source.state = Point(tx, 0);
        factory.phase = Phase::Challenging;
        Ok(())
    }

    fn mature(&mut self, source: Source, tx: u32, confirmed_blocks: u32) -> Result {
        let factory = self.new.as_mut().ok_or("no fresh Factory")?;
        if factory.source != source
            || factory.phase != Phase::Challenging
            || tx <= source.state.0
            || confirmed_blocks < CHALLENGE_BLOCKS
        {
            return Err("wrong maturity source or too early");
        }
        factory.source.state = Point(tx, 0);
        factory.phase = Phase::Resolved;
        Ok(())
    }

    fn recover_child(&mut self, point: Point, saved_exit: [Member; 2]) -> Result {
        if self.child != Some(point) || saved_exit != CHILD_KEYS {
            return Err("wrong child recovery package");
        }
        self.child = None;
        self.child_paid = 1_500;
        Ok(())
    }

    fn total(&self) -> u64 {
        let old = self
            .old
            .map_or(0, |f| f.claims.iter().sum::<u64>() + f.reserve + f.carrier);
        let new = self
            .new
            .map_or(0, |f| f.claims.iter().sum::<u64>() + f.reserve + f.carrier);
        let wallets = self
            .wallet
            .iter()
            .flatten()
            .map(|cell| cell.value)
            .sum::<u64>();
        old + new + wallets + self.child.map_or(self.child_paid, |_| 1_500)
    }
}

fn fixture() -> (Ledger, Terms, Root) {
    let source = Source {
        network: 1,
        deployment: 1,
        factory: Point(1, 0),
        state: Point(4, 0),
        vault: Point(2, 1),
    };
    let ledger = Ledger {
        old: Some(Factory {
            source,
            phase: Phase::Resolved,
            claims: [2_000, 3_000, 3_000],
            reserve: 800,
            carrier: 1_000,
        }),
        wallet: [None; 3],
        new: None,
        child: Some(Point(2, 2)),
        child_paid: 0,
    };
    let terms = Terms {
        source,
        selected: [2_000, 3_000, 3_000],
        reserve_shares: [200, 300, 300],
        carrier_shares: [300, 400, 300],
        payouts: [
            Cell {
                point: Point(8, 0),
                owner: Alice,
                value: 2_500,
            },
            Cell {
                point: Point(8, 1),
                owner: Bob,
                value: 3_700,
            },
            Cell {
                point: Point(8, 2),
                owner: Charlie,
                value: 3_600,
            },
        ],
    };
    let root = Root {
        inputs: [terms.payouts[1], terms.payouts[2]],
        factory: Factory {
            source: Source {
                factory: terms.payouts[1].point,
                state: Point(9, 0),
                vault: Point(9, 1),
                ..source
            },
            phase: Phase::Unbound,
            claims: [3_000, 3_600],
            reserve: 171,
            carrier: 529,
        },
    };
    (ledger, terms, root)
}

fn fund_signatures(root: Root) -> [Approval; 4] {
    let [bob, charlie] = approvals(NEW, Action::Root(root));
    let [bob_wallet, charlie_wallet] = approvals(NEW, Action::Fund(root));
    [bob, charlie, bob_wallet, charlie_wallet]
}

#[test]
fn alice_exits_and_bob_and_charlie_operate_with_independent_child_recovery() {
    let (mut ledger, close, root) = fixture();
    let initial_total = ledger.total();
    ledger
        .close(close, &approvals(OLD, Action::Close(close)))
        .unwrap();
    assert!(ledger.old.is_none());
    assert_eq!(ledger.wallet[0], Some(close.payouts[0]));
    ledger.fund(root, &fund_signatures(root), &NEW).unwrap();
    ledger.activate(root.factory.source.vault, 10).unwrap();

    let update = Action::Update(ledger.new.unwrap(), [3_200, 3_400], 11);
    ledger.update(update, &approvals(NEW, update)).unwrap();
    let open = Action::Open(ledger.new.unwrap(), 12);
    ledger.update(open, &approvals(NEW, open)).unwrap();
    ledger.fallback(ledger.new.unwrap().source, 13).unwrap();
    let challenge = ledger.new.unwrap().source;
    assert!(ledger.mature(challenge, 14, CHALLENGE_BLOCKS - 1).is_err());
    ledger.mature(challenge, 14, CHALLENGE_BLOCKS).unwrap();
    assert_eq!(ledger.new.unwrap().phase, Phase::Resolved);
    assert_eq!(ledger.new.unwrap().claims, [3_200, 3_400]);
    assert_eq!(ledger.wallet, [Some(close.payouts[0]), None, None]);

    assert!(ledger.recover_child(Point(2, 2), NEW).is_err());
    ledger.recover_child(Point(2, 2), CHILD_KEYS).unwrap();
    assert!(ledger.recover_child(Point(2, 2), CHILD_KEYS).is_err());
    assert_eq!(ledger.child_paid, 1_500);
    assert_eq!(ledger.total(), initial_total);
}

#[test]
fn zero_claim_does_not_authorize_removal_or_reassign_shared_funding() {
    let (mut ledger, mut close, _) = fixture();
    ledger.old.as_mut().unwrap().claims[0] = 0;
    close.selected[0] = 0;
    close.payouts[0].value = 500;
    assert_eq!(
        ledger.close(close, &approvals(NEW, Action::Close(close))),
        Err("unanimous exact close required")
    );
    let signed = approvals(OLD, Action::Close(close));
    close.payouts[0].owner = Bob;
    assert_eq!(
        ledger.close(close, &signed),
        Err("unanimous exact close required")
    );
    assert_eq!(
        ledger.close(close, &approvals(OLD, Action::Close(close))),
        Err("wrong recipient, amount or output")
    );
    assert!(ledger.old.is_some());
}

#[test]
fn settlement_rejects_unresolved_stale_and_misallocated_sources() {
    let (mut ledger, mut close, _) = fixture();
    for phase in [Phase::Open, Phase::Challenging, Phase::Unbound] {
        ledger.old.as_mut().unwrap().phase = phase;
        assert!(ledger
            .close(close, &approvals(OLD, Action::Close(close)))
            .is_err());
    }
    ledger.old.as_mut().unwrap().phase = Phase::Resolved;
    ledger.old.as_mut().unwrap().source.state = Point(5, 0);
    assert!(ledger
        .close(close, &approvals(OLD, Action::Close(close)))
        .is_err());
    close.source.state = Point(5, 0);
    close.selected = [1_900, 3_100, 3_000];
    assert!(ledger
        .close(close, &approvals(OLD, Action::Close(close)))
        .is_err());
    close.selected = [2_000, 3_000, 3_000];
    close.reserve_shares[1] += 1;
    assert!(ledger
        .close(close, &approvals(OLD, Action::Close(close)))
        .is_err());
    assert_eq!(ledger.wallet, [None; 3]);
}

#[test]
fn interrupted_funding_preserves_wallet_custody_and_rejects_bad_recovery() {
    let (mut ledger, close, root) = fixture();
    let signatures = fund_signatures(root);
    assert!(ledger.fund(root, &signatures, &NEW).is_err());
    ledger
        .close(close, &approvals(OLD, Action::Close(close)))
        .unwrap();
    let settled = ledger.clone();
    assert!(ledger.fund(root, &signatures, &[Bob]).is_err());
    assert!(ledger.fund(root, &signatures[..2], &NEW).is_err());
    let mut wrong = root;
    wrong.inputs[0] = close.payouts[0];
    assert!(ledger.fund(wrong, &fund_signatures(wrong), &NEW).is_err());
    wrong = root;
    wrong.factory.reserve -= 11;
    wrong.factory.claims[0] += 11;
    assert!(ledger.fund(wrong, &fund_signatures(wrong), &NEW).is_err());
    assert_eq!(ledger, settled);
    ledger.fund(root, &signatures, &NEW).unwrap();
    let unbound = ledger.new.unwrap();
    let open = Action::Open(unbound, 10);
    assert!(ledger.update(open, &approvals(NEW, open)).is_err());
    assert!(ledger.activate(Point(9, 2), 10).is_err());
    ledger.activate(root.factory.source.vault, 10).unwrap();
}

#[test]
fn canonical_fork_replays_exact_bodies_without_double_redemption() {
    let (initial, close, root) = fixture();
    let closed = approvals(OLD, Action::Close(close));
    let funded = fund_signatures(root);
    let mut canonical = initial.clone();
    canonical.close(close, &closed).unwrap();
    let wallet_checkpoint = canonical.clone();
    canonical.fund(root, &funded, &NEW).unwrap();
    canonical.activate(root.factory.source.vault, 10).unwrap();
    assert!(canonical.close(close, &closed).is_err());
    assert!(canonical.fund(root, &funded, &NEW).is_err());

    let old = initial.old.unwrap();
    let next = canonical.new.unwrap();
    let mut stale = next;
    stale.source = old.source;
    let stale_update = Action::Update(stale, next.claims, 11);
    assert!(canonical
        .update(stale_update, &approvals(NEW, stale_update))
        .is_err());
    let update = Action::Update(next, next.claims, 11);
    assert!(canonical.update(update, &approvals(OLD, update)).is_err());
    assert!(canonical
        .update(update, &approvals([Alice, Bob], update))
        .is_err());

    canonical = wallet_checkpoint;
    assert!(canonical.update(update, &approvals(NEW, update)).is_err());
    canonical.fund(root, &funded, &NEW).unwrap();
    canonical = initial;
    assert!(canonical.fund(root, &funded, &NEW).is_err());
    canonical.close(close, &closed).unwrap();
    canonical.fund(root, &funded, &NEW).unwrap();
    canonical.activate(root.factory.source.vault, 10).unwrap();
    canonical.update(update, &approvals(NEW, update)).unwrap();
    assert!(canonical.update(update, &approvals(NEW, update)).is_err());
}

#[test]
fn a_competing_signed_close_can_win_and_invalidate_the_planned_root() {
    let (mut ledger, planned, root) = fixture();
    let initial_total = ledger.total();
    let mut competing = planned;
    competing.carrier_shares = [400, 300, 300];
    competing.payouts[0].value += 100;
    competing.payouts[1].value -= 100;
    for payout in &mut competing.payouts {
        payout.point.0 = 7;
    }
    ledger
        .close(competing, &approvals(OLD, Action::Close(competing)))
        .unwrap();
    assert_eq!(
        ledger.close(planned, &approvals(OLD, Action::Close(planned))),
        Err("old State spent")
    );
    assert!(ledger.fund(root, &fund_signatures(root), &NEW).is_err());
    assert_eq!(ledger.wallet, competing.payouts.map(Some));
    assert_eq!(ledger.total(), initial_total);
}
