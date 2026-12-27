//! Synthetic host reference. No CKB node, wallet or production keys.
mod model;
mod native;

use k256::ecdsa::SigningKey;
use model::*;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

const TOKEN: Asset = Asset::Token {
    type_hash: [0x35; 32],
};
type RunResult<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

fn synthetic(seed: u8) -> (SigningKey, Owner) {
    let key = SigningKey::from_slice(&[seed; 32]).unwrap();
    let owner = Owner::new(&key, [seed + 64; 32]);
    (key, owner)
}

fn factory(tag: u8, initial: &[(Asset, &Owner, u128)]) -> Factory {
    let mut buckets: Vec<_> = initial
        .iter()
        .map(|&(asset, owner, amount)| Bucket {
            asset,
            owner: owner.clone(),
            amount,
        })
        .collect();
    buckets.sort();
    let allocation = Allocation {
        sequence: 0,
        buckets,
    };
    let mut assets: Vec<_> = initial.iter().map(|entry| entry.0).collect();
    assets.sort();
    assets.dedup();
    Factory {
        core: CoreView {
            chain: [1; 32],
            factory: [tag; 32],
            authority_type: [tag + 1; 32],
            capability: 1,
            governance: [tag + 2; 32],
            round: [tag + 3; 32],
            phase: Phase::Open,
            reserve_ckb: 400,
            carrier_ckb: 1_000,
            backing: assets
                .into_iter()
                .enumerate()
                .map(|(index, asset)| Backing {
                    asset,
                    business: allocation.total(asset).unwrap(),
                    lock: [tag + 4; 32],
                    outpoint: OutPoint {
                        transaction: [tag + 5; 32],
                        index: index as u32,
                    },
                })
                .collect(),
            economic_root: allocation.root().unwrap(),
        },
        allocation,
    }
}

fn leg(f: &Factory, asset: Asset, from: &Owner, to: &Owner, amount: u128) -> Result<Leg> {
    Ok(Leg {
        factory: f.core.factory,
        source: f.anchor()?,
        asset,
        from: from.clone(),
        to: to.clone(),
        amount,
    })
}

fn agreement(legs: Vec<Leg>, keys: &[&SigningKey]) -> Result<Agreement> {
    let transfer = Transfer { version: 1, legs };
    let signatures = keys
        .iter()
        .map(|key| transfer.approve(key))
        .collect::<Result<_>>()?;
    Ok(Agreement {
        transfer,
        signatures,
    })
}

fn ckb_pair() -> Result<([Factory; 2], Agreement)> {
    let (alice_key, alice) = synthetic(7);
    let (bob_key, bob) = synthetic(9);
    let a = factory(10, &[(Asset::Ckb, &alice, 300)]);
    let b = factory(20, &[(Asset::Ckb, &bob, 400)]);
    let signed = agreement(
        vec![
            leg(&a, Asset::Ckb, &alice, &bob, 75)?,
            leg(&b, Asset::Ckb, &bob, &alice, 125)?,
        ],
        &[&alice_key, &bob_key],
    )?;
    Ok(([a, b], signed))
}

fn transfer(
    f: &mut Factory,
    asset: Asset,
    key: &SigningKey,
    from: &Owner,
    to: &Owner,
    units: u128,
) -> Result<()> {
    let signed = agreement(vec![leg(f, asset, from, to, units)?], &[key])?;
    apply(std::slice::from_mut(f), &signed)
}

fn settle(f: &mut Factory, asset: Asset, seed: u8, amount: u128) -> Result<()> {
    let (key, owner) = synthetic(seed);
    let request = Withdrawal {
        version: 1,
        source: f.anchor()?,
        asset,
        owner: owner.clone(),
        amount,
        successor: OutPoint {
            transaction: f.core.factory,
            index: f.allocation.sequence as u32,
        },
    };
    let payment = withdraw(f, &request, &request.approve(&key)?)?;
    assert_eq!(
        payment,
        Payment {
            asset,
            quantity: amount,
            payout_lock: owner.payout_lock
        }
    );
    assert_eq!((f.core.reserve_ckb, f.core.carrier_ckb), (400, 1_000));
    Ok(())
}

fn assert_preserved(before: &Factory, after: &Factory) {
    let mut expected = before.core.clone();
    expected.economic_root = after.core.economic_root;
    assert_eq!(after.core, expected);
    assert_eq!(after.allocation.sequence, before.allocation.sequence + 1);
}

fn local_lifecycle() -> Result<()> {
    let (alice_key, alice) = synthetic(7);
    let (_, bob) = synthetic(9);
    let (carol_key, carol) = synthetic(11);
    let mut a = factory(10, &[(Asset::Ckb, &alice, 300), (Asset::Ckb, &bob, 200)]);
    let before = a.clone();
    transfer(&mut a, Asset::Ckb, &alice_key, &alice, &carol, 75)?;
    assert_preserved(&before, &a);
    assert_eq!(
        [&alice, &bob, &carol].map(|o| a.allocation.balance(Asset::Ckb, o)),
        [225, 200, 75]
    );
    assert_eq!(a.allocation.total(Asset::Ckb)?, 500);
    transfer(&mut a, Asset::Ckb, &carol_key, &carol, &bob, 25)?;
    for (owner, quantity) in [(7, 225), (9, 225), (11, 50)] {
        settle(&mut a, Asset::Ckb, owner, quantity)?;
    }
    assert_eq!(a.core.backing[0].business, 0);
    println!(
        "500 CKB business units: 225/200/75 after split, 225/225/50 after merge, then fully settled"
    );
    Ok(())
}

fn cross_asset_lifecycle() -> Result<()> {
    let (alice_key, alice) = synthetic(7);
    let (bob_key, bob) = synthetic(9);
    let (_, carol) = synthetic(11);
    let mut factories = [
        factory(10, &[(Asset::Ckb, &alice, 500), (TOKEN, &bob, 900)]),
        factory(20, &[(Asset::Ckb, &bob, 400), (TOKEN, &bob, 600)]),
    ];
    transfer(&mut factories[0], TOKEN, &bob_key, &bob, &carol, 100)?;
    let before = factories.clone();
    let swap = agreement(
        vec![
            leg(&factories[0], Asset::Ckb, &alice, &bob, 75)?,
            leg(&factories[1], TOKEN, &bob, &alice, 125)?,
        ],
        &[&alice_key, &bob_key],
    )?;
    apply(&mut factories, &swap)?;
    for (old, new) in before.iter().zip(&factories) {
        assert_preserved(old, new);
    }
    assert_eq!(factories[0].allocation.balance(TOKEN, &carol), 100);
    assert_eq!(factories[1].allocation.balance(Asset::Ckb, &bob), 400);
    for (side, asset, owner, amount) in [
        (0, Asset::Ckb, 7, 425),
        (0, Asset::Ckb, 9, 75),
        (0, TOKEN, 9, 800),
        (0, TOKEN, 11, 100),
        (1, Asset::Ckb, 9, 400),
        (1, TOKEN, 9, 475),
        (1, TOKEN, 7, 125),
    ] {
        settle(&mut factories[side], asset, owner, amount)?;
    }
    assert!(
        factories
            .iter()
            .flat_map(|f| &f.core.backing)
            .all(|v| v.business == 0)
    );
    println!(
        "cross-asset: A retains 500 CKB/900 token backing and B 400 CKB/600 token backing at exchange; later all business units settle"
    );
    Ok(())
}

fn durable_write(path: &Path, data: &impl Serialize) -> RunResult {
    let tmp = path.with_extension("tmp");
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&tmp)?;
    serde_json::to_writer(&mut file, data)?;
    file.sync_all()?;
    drop(file);
    // Publish the synced file without replacing an existing record.
    fs::hard_link(&tmp, path)?;
    fs::remove_file(tmp)?;
    fs::File::open(path.parent().unwrap())?.sync_all()?;
    Ok(())
}

fn read<T: DeserializeOwned>(path: &Path) -> RunResult<T> {
    Ok(serde_json::from_reader(fs::File::open(path)?)?)
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct OwnerPackage {
    version: u16,
    agreement: Agreement,
    sources: [Factory; 2],
}

fn prepare(path: &Path) -> RunResult {
    fs::create_dir(path)?;
    let (factories, signed) = ckb_pair()?;
    durable_write(&path.join("chain.json"), &factories)?;
    let package = OwnerPackage {
        version: 1,
        agreement: signed,
        sources: factories,
    };
    for owner in ["alice", "bob"] {
        durable_write(&path.join(format!("{owner}.json")), &package)?;
    }
    fs::File::open(
        path.parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new(".")),
    )?
    .sync_all()?;
    println!(
        "prepared two {} byte owner packages ({} byte agreement); synthetic chain fixtures saved separately",
        serde_json::to_vec(&package)?.len(),
        serde_json::to_vec(&package.agreement)?.len()
    );
    Ok(())
}

fn restore(path: &Path, owner: &str) -> RunResult<[Factory; 2]> {
    if !matches!(owner, "alice" | "bob") {
        return Err("owner must be alice or bob".into());
    }
    let mut factories: [Factory; 2] = read(&path.join("chain.json"))?;
    let package: OwnerPackage = read(&path.join(format!("{owner}.json")))?;
    if package.version != 1 {
        return Err("unsupported owner package version".into());
    }
    for (saved, live) in package.sources.iter().zip(&factories) {
        if saved.anchor()? != live.anchor()? {
            return Err("retained snapshot disagrees with the live allocation".into());
        }
    }
    let before = factories.clone();
    apply(&mut factories, &package.agreement)?;
    for (old, new) in before.iter().zip(&factories) {
        assert_preserved(old, new);
    }
    println!(
        "{owner} restored: A {}->{} bytes, B {}->{} bytes (allocation JSON); {} buckets",
        serde_json::to_vec(&before[0].allocation)?.len(),
        serde_json::to_vec(&factories[0].allocation)?.len(),
        serde_json::to_vec(&before[1].allocation)?.len(),
        serde_json::to_vec(&factories[1].allocation)?.len(),
        factories
            .iter()
            .map(|f| f.allocation.buckets.len())
            .sum::<usize>(),
    );
    // The restored snapshot is the modeled confirmed state. A later recovery
    // command will use beneficiary keys, separate from signature-free replay.
    durable_write(
        &path.join(format!("{owner}-settlement-view.json")),
        &factories,
    )?;
    Ok(factories)
}

fn finish(mut factories: [Factory; 2]) -> Result<()> {
    let (bob_key, bob) = synthetic(9);
    let (_, carol) = synthetic(11);
    let (_, alice) = synthetic(7);
    assert_eq!(
        [
            factories[0].allocation.balance(Asset::Ckb, &alice),
            factories[0].allocation.balance(Asset::Ckb, &bob)
        ],
        [225, 75]
    );
    assert_eq!(
        [
            factories[1].allocation.balance(Asset::Ckb, &bob),
            factories[1].allocation.balance(Asset::Ckb, &alice)
        ],
        [275, 125]
    );
    transfer(&mut factories[0], Asset::Ckb, &bob_key, &bob, &carol, 25)?;
    for (side, seed, amount) in [
        (0, 7, 225),
        (0, 9, 50),
        (0, 11, 25),
        (1, 9, 275),
        (1, 7, 125),
    ] {
        settle(&mut factories[side], Asset::Ckb, seed, amount)?;
    }
    assert!(factories.iter().all(|f| f.core.backing[0].business == 0));
    println!(
        "recovered A 225/50/25 and B 275/125; business balances zero, native reserve and carrier retained"
    );
    Ok(())
}

fn main() -> RunResult {
    let args: Vec<_> = env::args().skip(1).collect();
    match args.as_slice() {
        [cmd] if cmd == "demo" => { local_lifecycle()?; cross_asset_lifecycle()?; }
        [cmd] if cmd == "native" => native::lifecycle()?,
        [cmd, dir] if cmd == "prepare" => prepare(&PathBuf::from(dir))?,
        [cmd, dir, owner] if cmd == "restore" => { restore(Path::new(dir), owner)?; }
        [cmd, dir, owner] if cmd == "recover" && matches!(owner.as_str(), "alice" | "bob") => {
            finish(read(&Path::new(dir).join(format!("{owner}-settlement-view.json")))?)?;
        }
        _ => return Err("usage: native | demo | prepare NEW_DIRECTORY | restore DIRECTORY alice|bob | recover DIRECTORY alice|bob".into()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intra_factory_swap_keeps_asset_lanes_separate_above_u64() {
        let (alice_key, alice) = synthetic(7);
        let (bob_key, bob) = synthetic(9);
        let amount = u128::from(u64::MAX) + 125;
        let mut live = [factory(
            10,
            &[(Asset::Ckb, &alice, 500), (TOKEN, &bob, amount)],
        )];
        let before = live[0].clone();
        let swap = agreement(
            vec![
                leg(&live[0], Asset::Ckb, &alice, &bob, 75).unwrap(),
                leg(&live[0], TOKEN, &bob, &alice, amount - 100).unwrap(),
            ],
            &[&alice_key, &bob_key],
        )
        .unwrap();
        let bytes = serde_json::to_vec(&swap).unwrap();
        apply(&mut live, &serde_json::from_slice(&bytes).unwrap()).unwrap();
        assert_preserved(&before, &live[0]);
        assert_eq!(live[0].allocation.balance(TOKEN, &alice), amount - 100);
        assert_eq!(live[0].allocation.balance(Asset::Ckb, &bob), 75);
        assert_eq!(live[0].allocation.total(TOKEN).unwrap(), amount);
    }

    #[test]
    fn divisible_and_cross_asset_lifecycle() {
        local_lifecycle().unwrap();
        cross_asset_lifecycle().unwrap();
        let (mut factories, signed) = ckb_pair().unwrap();
        apply(&mut factories, &signed).unwrap();
        finish(factories).unwrap();
    }

    #[test]
    fn failing_second_leg_has_no_effect_and_signatures_cover_both_legs() {
        let (mut factories, signed) = ckb_pair().unwrap();
        let before = factories.clone();
        let mut changed = signed.clone();
        changed.transfer.legs[1].amount -= 1;
        assert_eq!(apply(&mut factories, &changed), Err(Error::Authorization));
        assert_eq!(factories, before);
        let mut absent = signed.clone();
        absent.transfer.legs.pop();
        absent.signatures.pop();
        assert_eq!(apply(&mut factories, &absent), Err(Error::Authorization));
        assert_eq!(factories, before);
        let mut overspend = signed.transfer.clone();
        overspend.legs[1].amount = 401;
        let overspend = agreement(overspend.legs, &[&synthetic(7).0, &synthetic(9).0]).unwrap();
        assert_eq!(apply(&mut factories, &overspend), Err(Error::Quantity));
        assert_eq!(factories, before);
        apply(&mut factories, &signed).unwrap();
        let after = factories.clone();
        assert_eq!(apply(&mut factories, &signed), Err(Error::Stale));
        assert_eq!(factories, after);
    }

    #[test]
    fn live_core_view_defines_portability() {
        let (mut factories, signed) = ckb_pair().unwrap();
        let mut changed_round = factories.clone();
        changed_round[1].core.round = [99; 32];
        assert_eq!(apply(&mut changed_round, &signed), Err(Error::Stale));
        let mut changed_backing = factories.clone();
        changed_backing[1].core.backing[0].business -= 1;
        assert_eq!(apply(&mut changed_backing, &signed), Err(Error::Custody));
        factories[1].core.backing[0].outpoint.transaction = [88; 32];
        let before = factories.clone();
        apply(&mut factories, &signed).unwrap();
        for (old, new) in before.iter().zip(&factories) {
            assert_preserved(old, new);
        }
    }

    #[test]
    fn withdrawal_requires_owner_and_preserves_other_backing() {
        let (mut factories, _) = ckb_pair().unwrap();
        let request = Withdrawal {
            version: 1,
            source: factories[0].anchor().unwrap(),
            asset: Asset::Ckb,
            owner: synthetic(7).1,
            amount: 50,
            successor: OutPoint {
                transaction: [80; 32],
                index: 0,
            },
        };
        let before = factories.clone();
        assert_eq!(
            withdraw(
                &mut factories[0],
                &request,
                &request.approve(&synthetic(9).0).unwrap()
            ),
            Err(Error::Authorization)
        );
        assert_eq!(factories, before);
        withdraw(
            &mut factories[0],
            &request,
            &request.approve(&synthetic(7).0).unwrap(),
        )
        .unwrap();
        assert_eq!(factories[0].core.backing[0].business, 250);
        assert_eq!(factories[0].allocation.total(Asset::Ckb).unwrap(), 250);
        assert_eq!(factories[1], before[1]);
    }
}
