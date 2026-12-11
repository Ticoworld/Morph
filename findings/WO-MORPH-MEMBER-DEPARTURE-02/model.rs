//! One native-CKB Vault, three current members, two successors, one existing child.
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
const CHILD: [Member; 2] = [Bob, Dana];
const RESERVE_FLOOR: u64 = 500;
const CARRIER_FLOOR: u64 = 529;
const WALLET_FLOOR: u64 = 61;
const CHALLENGE_BLOCKS: u32 = 12;
const MAX_VALUE: u64 = 10_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Point(u32, u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Identity {
    network: u8,
    deployment: u8,
    // First input plus State output index, before applying the real CKB hash.
    anchor: (Point, u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Unbound,
    Resolved,
    Open(Point),
    Challenging {
        epoch: Point,
        sequence: u32,
        since: u32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Factory<const N: usize> {
    id: Identity,
    state: Point,
    vault: Point,
    claims: [u64; N],
    reserve: u64,
    carrier: u64,
    phase: Phase,
}

impl<const N: usize> Factory<N> {
    fn value(self) -> u64 {
        self.claims.iter().sum::<u64>() + self.reserve + self.carrier
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Payout {
    owner: Member,
    point: Point,
    value: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Fee {
    input: u8,
    change: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Bridge {
    old: Factory<3>,
    successor: Factory<2>,
    payout: Payout,
    alice_reserve: u64,
    alice_carrier: u64,
    fee: Fee,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Signed<T>(Member, T);

fn signed<T: Copy, const N: usize>(members: [Member; N], terms: T) -> [Signed<T>; N] {
    members.map(|member| Signed(member, terms))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Recovery(Bridge);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Receipt(Member, Recovery);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Packet {
    bridge: Bridge,
    recovery: [Signed<Recovery>; 2],
    receipts: [Receipt; 2],
}

impl Packet {
    fn recovery_terms(self) -> Recovery {
        Recovery(self.bridge)
    }

    fn complete(self) -> bool {
        let terms = self.recovery_terms();
        self.recovery == signed(NEW, terms)
            && self.receipts == NEW.map(|member| Receipt(member, terms))
    }
}

// Durable signer state in this abstraction lives outside canonical ledger snapshots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Journal {
    member: Member,
    sealed: Option<Bridge>,
}

impl Journal {
    fn approve(&mut self, packet: Packet, live: Factory<3>) -> Result<Signed<Bridge>> {
        if !OLD.contains(&self.member)
            || !packet.complete()
            || packet.bridge.old != live
            || !packet.bridge.valid()
            || self.sealed.is_some_and(|sealed| sealed != packet.bridge)
        {
            return Err(
                "seal requires current source, exact recovery delivery and compatible reservation",
            );
        }
        self.sealed = Some(packet.bridge);
        Ok(Signed(self.member, packet.bridge))
    }
}

impl Bridge {
    fn valid(self) -> bool {
        let prev = self.old;
        let next = self.successor;
        let tx = next.state.0;
        prev.phase == Phase::Resolved
            && next.phase == Phase::Unbound
            && next.id
                == Identity {
                    anchor: (prev.state, 0),
                    ..prev.id
                }
            && next.id != prev.id
            && tx > prev.state.0.max(prev.vault.0)
            && next.state == Point(tx, 0)
            && next.vault == Point(tx, 1)
            && self.payout.owner == Alice
            && self.payout.point == Point(tx, 2)
            && next.claims == [prev.claims[1], prev.claims[2]]
            && next.claims.iter().all(|&claim| claim >= WALLET_FLOOR)
            && (RESERVE_FLOOR..=prev.reserve).contains(&next.reserve)
            && (CARRIER_FLOOR..=prev.carrier).contains(&next.carrier)
            && prev.reserve - next.reserve == self.alice_reserve
            && prev.carrier - next.carrier == self.alice_carrier
            && self.payout.value == prev.claims[0] + self.alice_reserve + self.alice_carrier
            && self.payout.value >= WALLET_FLOOR
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Certificate<const N: usize> {
    id: Identity,
    vault: Point,
    epoch: Point,
    sequence: u32,
    claims: [u64; N],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Open<const N: usize>(Factory<N>, Point, Fee);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Release<const N: usize> {
    source: Factory<N>,
    tx: u32,
    payout: Payout,
    fee: Fee,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Ledger {
    old: Option<Factory<3>>,
    new: Option<Factory<2>>,
    alice: Option<Payout>,
    reduced: Option<Payout>,
    child: Option<Point>,
    child_paid: u64,
    spent_fees: u16,
}

type Result<T = ()> = std::result::Result<T, &'static str>;

fn check_fee(spent: u16, fee: Fee) -> Result<u16> {
    // Fixture fee cells are independent authenticated 100 CKB plain inputs.
    // Whole CKB granularity is deliberate. Each fee cell is used at most once.
    if fee.input >= 16 || !(WALLET_FLOOR..100).contains(&fee.change) {
        return Err("bad external fee or change");
    }
    let mask = 1 << fee.input;
    if spent & mask != 0 {
        return Err("external fee input spent");
    }
    Ok(spent | mask)
}

fn open<const N: usize>(
    factory: &mut Factory<N>,
    roster: [Member; N],
    terms: Open<N>,
    approvals: [Signed<Open<N>>; N],
    spent: &mut u16,
) -> Result {
    let Open(source, output, fee) = terms;
    if *factory != source
        || factory.phase != Phase::Resolved
        || output != Point(output.0, 0)
        || output.0 <= source.state.0
        || approvals != signed(roster, terms)
    {
        return Err("bad opening");
    }
    *spent = check_fee(*spent, fee)?;
    factory.phase = Phase::Open(source.state);
    factory.state = output;
    Ok(())
}

fn publish<const N: usize>(
    factory: &mut Factory<N>,
    roster: [Member; N],
    certificate: Certificate<N>,
    approvals: [Signed<Certificate<N>>; N],
    tx: u32,
    height: u32,
    fee: Fee,
    spent: &mut u16,
) -> Result {
    let (epoch, last, min_height) = match factory.phase {
        Phase::Open(epoch) => (epoch, 0, 0),
        Phase::Challenging {
            epoch,
            sequence,
            since,
        } => (epoch, sequence, since),
        _ => return Err("epoch unavailable"),
    };
    if (certificate.id, certificate.vault, certificate.epoch) != (factory.id, factory.vault, epoch)
        || certificate.sequence <= last
        || tx <= factory.state.0
        || height < min_height
        || certificate.claims.iter().any(|&claim| claim > MAX_VALUE)
        || certificate.claims.iter().sum::<u64>() != factory.claims.iter().sum::<u64>()
        || approvals != signed(roster, certificate)
    {
        return Err("bad certificate");
    }
    *spent = check_fee(*spent, fee)?;
    factory.claims = certificate.claims;
    factory.state = Point(tx, 0);
    factory.phase = Phase::Challenging {
        epoch,
        sequence: certificate.sequence,
        since: height,
    };
    Ok(())
}

fn fallback<const N: usize>(
    factory: &mut Factory<N>,
    source: Factory<N>,
    tx: u32,
    height: u32,
    fee: Fee,
    spent: &mut u16,
) -> Result {
    let Phase::Open(epoch) = source.phase else {
        return Err("no open epoch");
    };
    if *factory != source || tx <= source.state.0 {
        return Err("wrong opening allocation");
    }
    *spent = check_fee(*spent, fee)?;
    factory.state = Point(tx, 0);
    factory.phase = Phase::Challenging {
        epoch,
        sequence: 0,
        since: height,
    };
    Ok(())
}

fn mature<const N: usize>(
    factory: &mut Factory<N>,
    tx: u32,
    height: u32,
    fee: Fee,
    spent: &mut u16,
) -> Result {
    let Phase::Challenging { since, .. } = factory.phase else {
        return Err("no challenge");
    };
    if tx <= factory.state.0 || height.checked_sub(since).unwrap_or_default() < CHALLENGE_BLOCKS {
        return Err("immature selection");
    }
    *spent = check_fee(*spent, fee)?;
    factory.state = Point(tx, 0);
    factory.phase = Phase::Resolved;
    Ok(())
}

fn release<const N: usize>(
    factory: &mut Factory<N>,
    roster: [Member; N],
    terms: Release<N>,
    approval: Signed<Release<N>>,
    spent: &mut u16,
) -> Result {
    let member = roster
        .iter()
        .position(|&member| member == terms.payout.owner)
        .ok_or("recipient outside roster")?;
    if *factory != terms.source
        || factory.phase != Phase::Resolved
        || terms.tx <= factory.state.0
        || terms.payout.point != Point(terms.tx, 2)
        || terms.payout.value < WALLET_FLOOR
        || terms.payout.value > factory.claims[member]
        || approval != Signed(roster[member], terms)
    {
        return Err("bad reduced release");
    }
    *spent = check_fee(*spent, terms.fee)?;
    factory.claims[member] -= terms.payout.value;
    factory.state = Point(terms.tx, 0);
    factory.vault = Point(terms.tx, 1);
    factory.phase = Phase::Unbound;
    Ok(())
}

impl Ledger {
    fn succeed(&mut self, packet: Packet, approvals: &[Signed<Bridge>]) -> Result {
        let bridge = packet.bridge;
        if self.old != Some(bridge.old)
            || self.new.is_some()
            || self.alice.is_some()
            || !bridge.valid()
            || !packet.complete()
            || approvals != signed(OLD, bridge)
        {
            return Err("invalid succession");
        }
        self.spent_fees = check_fee(self.spent_fees, bridge.fee)?;
        self.old = None;
        self.new = Some(bridge.successor);
        self.alice = Some(bridge.payout);
        Ok(())
    }

    fn activate(&mut self, root: Factory<2>, vault: Point, tx: u32, fee: Fee) -> Result {
        if self.new != Some(root)
            || root.phase != Phase::Unbound
            || vault != root.vault
            || tx <= root.state.0
        {
            return Err("wrong activation source");
        }
        self.spent_fees = check_fee(self.spent_fees, fee)?;
        self.new = Some(Factory {
            state: Point(tx, 0),
            phase: Phase::Resolved,
            ..root
        });
        Ok(())
    }

    fn close_child(&mut self, point: Point, exit: [Signed<Point>; 2], fee: Fee) -> Result {
        if self.child != Some(point) || exit != signed(CHILD, point) {
            return Err("bad child exit");
        }
        self.spent_fees = check_fee(self.spent_fees, fee)?;
        self.child = None;
        self.child_paid = 1_500;
        Ok(())
    }

    fn value(&self) -> u64 {
        self.old.map_or(0, Factory::value)
            + self.new.map_or(0, Factory::value)
            + self.alice.map_or(0, |output| output.value)
            + self.reduced.map_or(0, |output| output.value)
            + self.child.map_or(self.child_paid, |_| 1_500)
    }
}

fn fee(input: u8) -> Fee {
    Fee { input, change: 99 }
}

fn fixture() -> Ledger {
    Ledger {
        old: Some(Factory {
            id: Identity {
                network: 1,
                deployment: 1,
                anchor: (Point(1, 0), 0),
            },
            state: Point(4, 0),
            vault: Point(2, 1),
            claims: [2_000, 3_000, 3_000],
            reserve: 800,
            carrier: 1_000,
            phase: Phase::Resolved,
        }),
        new: None,
        alice: None,
        reduced: None,
        child: Some(Point(2, 2)),
        child_paid: 0,
        spent_fees: 0,
    }
}

fn packet(old: Factory<3>) -> Packet {
    let successor = Factory {
        id: Identity {
            anchor: (old.state, 0),
            ..old.id
        },
        state: Point(20, 0),
        vault: Point(20, 1),
        claims: [old.claims[1], old.claims[2]],
        reserve: 600,
        carrier: 700,
        phase: Phase::Unbound,
    };
    let payout = Payout {
        owner: Alice,
        point: Point(20, 2),
        value: old.claims[0] + 500,
    };
    let bridge = Bridge {
        old,
        successor,
        payout,
        alice_reserve: 200,
        alice_carrier: 300,
        fee: fee(5),
    };
    delivered(bridge)
}

fn delivered(bridge: Bridge) -> Packet {
    let recovery = Recovery(bridge);
    Packet {
        bridge,
        recovery: signed(NEW, recovery),
        receipts: NEW.map(|member| Receipt(member, recovery)),
    }
}

fn journals() -> [Journal; 3] {
    OLD.map(|member| Journal {
        member,
        sealed: None,
    })
}

fn seal(journals: &mut [Journal; 3], packet: Packet) -> [Signed<Bridge>; 3] {
    journals
        .each_mut()
        .map(|journal| journal.approve(packet, packet.bridge.old).unwrap())
}

#[path = "tests.rs"]
mod tests;
