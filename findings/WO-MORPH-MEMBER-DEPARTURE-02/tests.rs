use super::*;

#[test]
fn atomic_departure_preserves_custody_and_successors_recover_with_alice_offline() {
    let mut ledger = fixture();
    let initial = ledger.value();
    let packet = packet(ledger.old.unwrap());
    let approval = seal(&mut journals(), packet);
    ledger.succeed(packet, &approval).unwrap();

    let root = packet.bridge.successor;
    assert!(ledger.old.is_none());
    assert_eq!(ledger.alice.unwrap().value, 2_500);
    assert_eq!(ledger.new.unwrap().value(), 7_300);
    assert_eq!(ledger.new.unwrap().claims, [3_000, 3_000]);
    assert_eq!(ledger.value(), initial);
    assert!(ledger.activate(root, Point(19, 1), 21, fee(6)).is_err());
    ledger.activate(root, root.vault, 21, fee(6)).unwrap();

    let factory = ledger.new.as_mut().unwrap();
    let opening = Open(*factory, Point(22, 0), fee(7));
    open(
        factory,
        NEW,
        opening,
        signed(NEW, opening),
        &mut ledger.spent_fees,
    )
    .unwrap();
    let allocation = Certificate {
        id: factory.id,
        vault: factory.vault,
        epoch: Point(21, 0),
        sequence: 1,
        claims: [3_200, 2_800],
    };
    publish(
        factory,
        NEW,
        allocation,
        signed(NEW, allocation),
        23,
        50,
        fee(8),
        &mut ledger.spent_fees,
    )
    .unwrap();
    assert!(mature(factory, 24, 61, fee(9), &mut ledger.spent_fees).is_err());
    mature(factory, 24, 62, fee(9), &mut ledger.spent_fees).unwrap();
    let pay_bob = Release {
        source: *factory,
        tx: 25,
        payout: Payout {
            owner: Bob,
            point: Point(25, 2),
            value: 3_200,
        },
        fee: fee(10),
    };
    release(
        factory,
        NEW,
        pay_bob,
        Signed(Bob, pay_bob),
        &mut ledger.spent_fees,
    )
    .unwrap();
    ledger.reduced = Some(pay_bob.payout);
    assert_eq!(factory.claims, [0, 2_800]);
    assert_eq!((factory.reserve, factory.carrier), (600, 700));
    assert_eq!(ledger.value(), initial);

    let child = Point(2, 2);
    assert!(ledger
        .close_child(child, signed(NEW, child), fee(11))
        .is_err());
    ledger
        .close_child(child, signed(CHILD, child), fee(11))
        .unwrap();
    assert!(ledger
        .close_child(child, signed(CHILD, child), fee(12))
        .is_err());
    assert_eq!(ledger.value(), initial);
}

#[test]
fn departure_waits_for_old_correction_and_uses_the_matured_entitlement() {
    let mut ledger = fixture();
    let factory = ledger.old.as_mut().unwrap();
    let opening = Open(*factory, Point(5, 0), fee(0));
    open(
        factory,
        OLD,
        opening,
        signed(OLD, opening),
        &mut ledger.spent_fees,
    )
    .unwrap();
    let stale = Certificate {
        id: factory.id,
        vault: factory.vault,
        epoch: Point(4, 0),
        sequence: 1,
        claims: [1_500, 3_500, 3_000],
    };
    publish(
        factory,
        OLD,
        stale,
        signed(OLD, stale),
        6,
        40,
        fee(1),
        &mut ledger.spent_fees,
    )
    .unwrap();
    let premature = packet(*factory);
    assert!(ledger
        .succeed(premature, &signed(OLD, premature.bridge))
        .is_err());

    let latest = Certificate {
        sequence: 2,
        claims: [2_200, 2_800, 3_000],
        ..stale
    };
    let factory = ledger.old.as_mut().unwrap();
    publish(
        factory,
        OLD,
        latest,
        signed(OLD, latest),
        7,
        48,
        fee(2),
        &mut ledger.spent_fees,
    )
    .unwrap();
    assert!(publish(
        factory,
        OLD,
        stale,
        signed(OLD, stale),
        8,
        49,
        fee(3),
        &mut ledger.spent_fees
    )
    .is_err());
    assert!(mature(factory, 8, 59, fee(3), &mut ledger.spent_fees).is_err());
    mature(factory, 8, 60, fee(3), &mut ledger.spent_fees).unwrap();

    let plan = packet(*factory);
    ledger.succeed(plan, &seal(&mut journals(), plan)).unwrap();
    assert_eq!(ledger.alice.unwrap().value, 2_700);
    assert_eq!(ledger.new.unwrap().claims, [2_800, 3_000]);

    let root = plan.bridge.successor;
    ledger.activate(root, root.vault, 21, fee(6)).unwrap();
    let next = ledger.new.as_mut().unwrap();
    let opening = Open(*next, Point(22, 0), fee(7));
    open(
        next,
        NEW,
        opening,
        signed(NEW, opening),
        &mut ledger.spent_fees,
    )
    .unwrap();
    let replay = Certificate {
        id: latest.id,
        vault: latest.vault,
        epoch: latest.epoch,
        sequence: latest.sequence,
        claims: next.claims,
    };
    assert!(publish(
        next,
        NEW,
        replay,
        signed(NEW, replay),
        23,
        61,
        fee(8),
        &mut ledger.spent_fees
    )
    .is_err());
    let fresh = Certificate {
        id: next.id,
        vault: next.vault,
        epoch: Point(21, 0),
        ..replay
    };
    assert!(publish(
        next,
        NEW,
        fresh,
        signed([Alice, Bob], fresh),
        23,
        61,
        fee(8),
        &mut ledger.spent_fees
    )
    .is_err());
}

#[test]
fn zero_claim_and_interrupted_delivery_leave_the_old_authority_live() {
    let mut ledger = fixture();
    let live = ledger.old.as_mut().unwrap();
    live.claims[0] = 0;
    let old = *live;
    let full = packet(old);
    let mut incomplete = full;
    incomplete.receipts[1] = incomplete.receipts[0];
    let mut journals = journals();
    assert!(journals[0].approve(incomplete, old).is_err());
    assert!(journals[0].sealed.is_none());
    assert!(ledger
        .succeed(incomplete, &signed(OLD, incomplete.bridge))
        .is_err());

    let survivors = [
        journals[1].approve(full, old).unwrap(),
        journals[2].approve(full, old).unwrap(),
    ];
    assert!(ledger.succeed(full, &survivors).is_err());
    assert_eq!(ledger.old, Some(old));
    assert!(ledger.new.is_none() && ledger.alice.is_none());

    // Charlie can use the old authorized reduced recovery with a fee.
    let terms = Release {
        source: old,
        tx: 10,
        payout: Payout {
            owner: Charlie,
            point: Point(10, 2),
            value: 1_000,
        },
        fee: fee(0),
    };
    let before = ledger.value();
    release(
        ledger.old.as_mut().unwrap(),
        OLD,
        terms,
        Signed(Charlie, terms),
        &mut ledger.spent_fees,
    )
    .unwrap();
    ledger.reduced = Some(terms.payout);
    assert!(ledger.succeed(full, &signed(OLD, full.bridge)).is_err());
    assert_eq!(ledger.value(), before);
}

#[test]
fn bridge_rejects_ownership_changes_wrong_custody_and_inadmissible_fees() {
    let initial = fixture();
    let base = packet(initial.old.unwrap()).bridge;
    let mut changed_claims = base;
    changed_claims.successor.claims = [2_999, 3_001];
    let mut underpaid = base;
    underpaid.payout.value -= 1;
    let mut wrong_recipient = base;
    wrong_recipient.payout.owner = Bob;
    let mut wrong_anchor = base;
    wrong_anchor.successor.id = base.old.id;
    let mut underfunded = base;
    underfunded.successor.carrier = CARRIER_FLOOR - 1;
    underfunded.alice_carrier = base.old.carrier - underfunded.successor.carrier;
    underfunded.payout.value = base.old.claims[0] + underfunded.alice_carrier + base.alice_reserve;
    let mut reserve_below_floor = base;
    reserve_below_floor.successor.reserve = RESERVE_FLOOR - 1;
    reserve_below_floor.alice_reserve = base.old.reserve - reserve_below_floor.successor.reserve;
    reserve_below_floor.payout.value =
        base.old.claims[0] + base.alice_carrier + reserve_below_floor.alice_reserve;
    let mut wrong_vault = base;
    wrong_vault.successor.vault = Point(19, 1);
    let mut no_fee = base;
    no_fee.fee.change = 100;
    for bridge in [
        changed_claims,
        underpaid,
        wrong_recipient,
        wrong_anchor,
        underfunded,
        reserve_below_floor,
        wrong_vault,
        no_fee,
    ] {
        let mut branch = initial.clone();
        assert!(branch
            .succeed(delivered(bridge), &signed(OLD, bridge))
            .is_err());
        assert_eq!(branch, initial);
    }
}

#[test]
fn rollback_replays_exact_packet_but_a_canonical_competitor_can_defeat_it() {
    let old_chain = fixture();
    let old = old_chain.old.unwrap();
    let plan = packet(old);
    let mut signers = journals();
    let approval = seal(&mut signers, plan);
    let mut branch = old_chain.clone();
    branch.succeed(plan, &approval).unwrap();
    let bridge_only = branch.clone();
    let root = plan.bridge.successor;
    assert!(branch.succeed(plan, &approval).is_err());
    assert!(branch.activate(root, root.vault, 21, fee(5)).is_err());
    branch.activate(root, root.vault, 21, fee(6)).unwrap();

    // Activation orphaned. A fresh sponsor can authorize a new activation.
    branch = bridge_only;
    branch.activate(root, root.vault, 22, fee(7)).unwrap();
    // Succession orphaned. Chain observation rolls back, signer memory survives.
    branch = old_chain.clone();
    assert!(branch.activate(root, root.vault, 22, fee(7)).is_err());
    let mut changed = plan.bridge;
    changed.fee = fee(15);
    changed.successor.state = Point(21, 0);
    changed.successor.vault = Point(21, 1);
    changed.payout.point = Point(21, 2);
    assert!(signers[0].approve(delivered(changed), old).is_err());
    assert!(branch.succeed(delivered(changed), &approval).is_err());
    branch.succeed(plan, &approval).unwrap();
    branch.activate(root, root.vault, 21, fee(6)).unwrap();

    let mut competitor = old_chain;
    let terms = Release {
        source: old,
        tx: 10,
        payout: Payout {
            owner: Bob,
            point: Point(10, 2),
            value: 1_000,
        },
        fee: fee(0),
    };
    release(
        competitor.old.as_mut().unwrap(),
        OLD,
        terms,
        Signed(Bob, terms),
        &mut competitor.spent_fees,
    )
    .unwrap();
    competitor.reduced = Some(terms.payout);
    assert!(competitor.succeed(plan, &approval).is_err());
    assert!(competitor.new.is_none() && competitor.alice.is_none());
    assert_eq!(competitor.value(), branch.value());
}

#[test]
fn one_survivor_can_activate_and_recover_from_the_delivered_snapshot() {
    let mut ledger = fixture();
    let total = ledger.value();
    let plan = packet(ledger.old.unwrap());
    let approvals = seal(&mut journals(), plan);
    ledger.succeed(plan, &approvals).unwrap();
    let Recovery(saved_bridge) = plan.recovery[0].1;
    let root = saved_bridge.successor;
    ledger.activate(root, root.vault, 21, fee(6)).unwrap();
    let factory = ledger.new.as_mut().unwrap();
    let opening = Open(*factory, Point(22, 0), fee(7));
    // Both survivors signed the opening while available. Bob leaves afterward.
    open(
        factory,
        NEW,
        opening,
        signed(NEW, opening),
        &mut ledger.spent_fees,
    )
    .unwrap();
    let live = *factory;
    let mut false_snapshot = live;
    false_snapshot.claims.swap(0, 1);
    false_snapshot.claims[0] -= 1;
    false_snapshot.claims[1] += 1;
    assert!(fallback(
        factory,
        false_snapshot,
        23,
        100,
        fee(8),
        &mut ledger.spent_fees
    )
    .is_err());
    fallback(factory, live, 23, 100, fee(8), &mut ledger.spent_fees).unwrap();
    mature(factory, 24, 112, fee(9), &mut ledger.spent_fees).unwrap();
    let terms = Release {
        source: *factory,
        tx: 25,
        payout: Payout {
            owner: Charlie,
            point: Point(25, 2),
            value: root.claims[1],
        },
        fee: fee(10),
    };
    release(
        factory,
        NEW,
        terms,
        Signed(Charlie, terms),
        &mut ledger.spent_fees,
    )
    .unwrap();
    ledger.reduced = Some(terms.payout);
    assert_eq!(factory.claims, [root.claims[0], 0]);
    assert_eq!(ledger.value(), total);
}
