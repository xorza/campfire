use campfire_codec::Binary;
use campfire_common::{PlayerSlot, Tick};
use campfire_sim::IdAllocator;

use super::*;

#[test]
fn a_new_attacker_forgets_the_gone_and_the_strikes_older_than_the_mode_remembers() {
    // Four attackers that exist, and one that went.
    let mut world = World::new();
    world.init_resource::<EntityIndex>();
    let mut ids = IdAllocator::default();
    let [first, second, third, fourth, gone] = [(); 5].map(|()| ids.allocate());
    for id in [first, second, third, fourth] {
        world.spawn(id);
    }
    let went = world.spawn(gone).id();
    let strike = |source, tick| RecentAttack {
        source,
        tick: Tick::new(tick),
    };
    // Strikes of ticks 0 and 1, remembered 30 ticks: another attacker at tick 30 finds the
    // first 30 ticks old, and keeps it; one at tick 31 finds it 31 old and forgets it, and
    // keeps the second, 30 old. A known attacker's strike only moves its tick, and forgets
    // none, however old.
    let kept = Some(Ticks::new(30));
    let mut attackers = RecentAttackers::default();
    attackers.record(strike(first, 0), world.resource(), kept);
    attackers.record(strike(second, 1), world.resource(), kept);
    attackers.record(strike(third, 30), world.resource(), kept);
    let held = |attackers: &RecentAttackers| attackers.iter().collect::<Vec<_>>();
    let three = [strike(first, 0), strike(second, 1), strike(third, 30)];
    assert_eq!(held(&attackers), three);
    attackers.record(strike(third, 99), world.resource(), kept);
    assert_eq!(held(&attackers), [three[0], three[1], strike(third, 99)]);
    attackers.record(strike(third, 30), world.resource(), kept);
    attackers.record(strike(fourth, 31), world.resource(), kept);
    assert_eq!(held(&attackers), [three[1], three[2], strike(fourth, 31)]);
    // A strike later than the new one's tick, as a rollback can leave, is no older.
    let mut ahead = RecentAttackers::default();
    ahead.record(strike(first, 100), world.resource(), kept);
    ahead.record(strike(second, 0), world.resource(), kept);
    assert_eq!(held(&ahead), [strike(first, 100), strike(second, 0)]);
    // With no bound every strike of an attacker that exists stays, and one that went is
    // forgotten as the next comes.
    let mut unbound = RecentAttackers::default();
    unbound.record(strike(first, 0), world.resource(), None);
    unbound.record(strike(gone, 0), world.resource(), None);
    world.despawn(went);
    unbound.record(strike(second, 1_000_000), world.resource(), None);
    assert_eq!(
        held(&unbound),
        [strike(first, 0), strike(second, 1_000_000)]
    );
}

#[test]
fn attackers_decode_in_order_each_once() {
    let mut ids = IdAllocator::default();
    let [first, second] = [ids.allocate(), ids.allocate()].map(|source| RecentAttack {
        source,
        tick: Tick::new(4),
    });
    // A struct encodes as the tuple of its fields.
    let decode = |attacks: &[RecentAttack]| {
        let bytes = Binary::encode(&(attacks, LastDamage::default()));
        Binary::decode::<RecentAttackers>(&bytes).is_ok()
    };
    assert!(decode(&[]) && decode(&[first, second]));
    assert!(!decode(&[second, first]) && !decode(&[first, first]));
}

#[test]
fn the_last_damage_is_the_last_one_and_comes_back_with_none() {
    let by = |player, unit_type| LastDamage {
        player: Some(PlayerSlot::new(player)),
        unit_type: Some(UnitType::new(unit_type)),
    };
    let mut attackers = RecentAttackers::default();
    assert_eq!(attackers.last(), LastDamage::default());
    attackers.take_damage(by(2, 5));
    assert_eq!(attackers.last(), by(2, 5));
    let bytes = Binary::encode(&attackers);
    assert_eq!(
        Binary::decode::<RecentAttackers>(&bytes).unwrap(),
        attackers
    );
    // A damage of no player's side and no unit is the last one too.
    attackers.take_damage(LastDamage::default());
    assert_eq!(attackers.last(), LastDamage::default());
    attackers.take_damage(by(3, 6));
    attackers.clear();
    assert_eq!(attackers, RecentAttackers::default());
}
