use campfire_sim::DueIndex;
use campfire_units::{Destination, MoveStep};

use super::*;

/// A gunner of 100 health that stays as it dies, of 30 damage within 8 m, 2 ticks after an
/// attack's start every 5 ticks, that deploys
/// over `unpack` ticks and packs over `pack`, holding the modifier `deployed` meanwhile, ordered
/// to attack a target 5 m along −z, 90° from its facing of 0°, its type given what `give` gives.
fn deploy_fight(
    game: &mut Match,
    unpack: u64,
    pack: u64,
    give: impl FnOnce(&mut Match, UnitType),
) -> [StableId; 2] {
    let gunner = combatant(100, 8, 2, 5, 30).on_death(OnDeath::Stay);
    let [gunner, target] = load_types(game, [gunner, dummy()]);
    Stats::load_modifier(
        game,
        PackageIndex::MODE,
        "deployed",
        &Stats::modifier_data(None),
        None,
    );
    let modifier = Stats::modifier(game, PackageIndex::MODE, "deployed").unwrap();
    let deploy = Deploy {
        unpack: Ticks::new(unpack),
        pack: Ticks::new(pack),
        modifier,
    };
    Units::give_type(game, gunner, deploy);
    Units::give_type(game, gunner, MoveStep::new(Num::ZERO).unwrap());
    give(game, gunner);
    let gunner = Spawn::of(gunner, (0, 0, 0)).place(game);
    let target = Spawn::of(target, (0, 0, -5)).team(Team::new(1)).place(game);
    Combat::attack(game, gunner, target);
    [gunner, target]
}

/// The gunner's deployment, and whether it holds the modifier `deployed` from itself.
fn deployed(game: &Match, gunner: StableId) -> (Deployment, bool) {
    let modifier = Stats::modifier(game, PackageIndex::MODE, "deployed").unwrap();
    let modifiers = game.part::<Modifiers>(gunner);
    let holds = modifiers.get(modifier, Some(gunner)).is_some();
    (*game.part::<Deployment>(gunner), holds)
}

/// Sends the gunner walking to `to`, or stops it.
fn walk(game: &mut Match, gunner: StableId, to: Option<(i64, i64, i64)>) {
    let to = to.map(|(x, y, z)| Vec3::new(Num::int(x), Num::int(y), Num::int(z)));
    *game.part_mut::<Destination>(gunner) = Destination::to(to);
}

#[test]
fn a_unit_that_deploys_attacks_once_unpacked_and_packs_to_walk_mirroring_a_turn_back() {
    let mut game = fight_match();
    let [gunner, _] = deploy_fight(&mut game, 3, 6, |_, _| {});
    let unpacking = |at| Deployment::Unpacking {
        done_at: Tick::new(at),
    };
    let packing = |at| Deployment::Packing {
        done_at: Tick::new(at),
    };
    // Its target within reach and no walk, it unpacks in tick 0 until tick 3, holding its
    // modifier from the start, and starts no attack meanwhile.
    game.steps(3);
    assert_eq!(deployed(&game, gunner), (unpacking(3), true));
    assert_eq!(Attack::of(&game, gunner).started(), None);
    // Tick 3 deploys it at its start, and its attack starts there.
    game.step();
    assert_eq!(deployed(&game, gunner), (Deployment::Deployed, true));
    assert_eq!(Attack::of(&game, gunner).started(), Some(Tick::new(3)));
    // A walk packs it in tick 4, over its 6 ticks, to tick 10, and it holds its modifier, whose
    // tags a mode makes hold its walk.
    walk(&mut game, gunner, Some((0, 0, 10)));
    game.steps(2);
    assert_eq!(deployed(&game, gunner), (packing(10), true));
    // Stopped in tick 6, it turns back: its pack did 2 of its 6 ticks, a third, which a third of
    // its unpack's 3 ticks undoes, 1, to tick 7.
    walk(&mut game, gunner, None);
    game.step();
    assert_eq!(deployed(&game, gunner), (unpacking(7), true));
    game.step();
    assert_eq!(deployed(&game, gunner), (Deployment::Deployed, true));
    // A walk in tick 8 packs it to tick 14, and in tick 9, 1 of its 6 ticks into the pack, a
    // stop turns it back over ⌈1 · 3 ÷ 6⌉ = 1 tick, rounded up from a half: to tick 10.
    walk(&mut game, gunner, Some((0, 0, 10)));
    game.step();
    assert_eq!(deployed(&game, gunner), (packing(14), true));
    walk(&mut game, gunner, None);
    game.step();
    assert_eq!(deployed(&game, gunner), (unpacking(10), true));
    // A walk in tick 10, which deploys it at its start, packs it whole, to tick 16, and in tick
    // 16 it stands packed, its modifier gone, out of the index of the deploys due.
    walk(&mut game, gunner, Some((0, 0, 10)));
    game.step();
    assert_eq!(deployed(&game, gunner), (packing(16), true));
    game.steps(5);
    assert_eq!(deployed(&game, gunner), (packing(16), true));
    game.step();
    assert_eq!(deployed(&game, gunner), (Deployment::Packed, false));
    let due = game
        .resource::<DueIndex<Deployment>>()
        .due_at(game.unit_entity(gunner));
    assert_eq!(due, None);
    // Walking, it does not unpack.
    game.steps(3);
    assert_eq!(deployed(&game, gunner), (Deployment::Packed, false));
}

#[test]
fn a_turn_back_that_ends_past_its_unpack_packs_at_its_own_end() {
    // An unpack of 3 ticks from tick 0, turned back in tick 2 with 2 of its 3 ticks done, packs
    // two thirds of a pack of 9, 6 ticks, to tick 8: past tick 3, where the unpack would have
    // ended, it packs on, and stands packed in tick 8.
    let mut game = fight_match();
    let [gunner, _] = deploy_fight(&mut game, 3, 9, |_, _| {});
    game.steps(2);
    walk(&mut game, gunner, Some((0, 0, 10)));
    game.step();
    let packing = Deployment::Packing {
        done_at: Tick::new(8),
    };
    assert_eq!(deployed(&game, gunner), (packing, true));
    game.steps(5);
    assert_eq!(deployed(&game, gunner), (packing, true));
    game.step();
    assert_eq!(deployed(&game, gunner), (Deployment::Packed, false));
}

#[test]
fn an_unpack_of_no_time_attacks_at_once_and_a_restored_unpack_comes_due() {
    // An unpack of no ticks deploys it in tick 0, where its attack starts.
    let mut game = fight_match();
    let [gunner, target] = deploy_fight(&mut game, 0, 0, |_, _| {});
    game.step();
    assert_eq!(deployed(&game, gunner), (Deployment::Deployed, true));
    assert_eq!(Attack::of(&game, gunner).started(), Some(Tick::ZERO));
    // A deployment is of a unit whose type deploys.
    let checks = [gunner, target].map(|id| {
        let entity = game.unit_entity(id);
        Deployment::Packed.check(&game, entity)
    });
    assert_eq!(checks, [true, false]);
    // An unpack under way survives a save and a restore, and comes due at its tick.
    let mut game = fight_match();
    let [gunner, _] = deploy_fight(&mut game, 3, 6, |_, _| {});
    game.step();
    let mut restored = fight_match();
    deploy_fight(&mut restored, 3, 6, |_, _| {});
    Release::restore_into(&game, &mut restored);
    restored.steps(2);
    let unpacking = Deployment::Unpacking {
        done_at: Tick::new(3),
    };
    assert_eq!(deployed(&restored, gunner), (unpacking, true));
    restored.step();
    assert_eq!(deployed(&restored, gunner), (Deployment::Deployed, true));
    assert_eq!(Attack::of(&restored, gunner).started(), Some(Tick::new(3)));
    // A unit that dies unpacking ends its unpack dead, holding no modifier, and lives again
    // deployed, out of the index of the deploys due.
    let mut game = fight_match();
    let [gunner, _] = deploy_fight(&mut game, 3, 6, |_, _| {});
    game.step();
    let cause = DamageCause::Effect {
        death: DeathKind::FIRST,
        allegiance: None,
    };
    Combat::damage(&mut game, None, gunner, 100, cause);
    game.steps(3);
    let entity = game.unit_entity(gunner);
    assert!(game.get::<Dead>(entity).is_some());
    assert_eq!(*game.part::<Deployment>(gunner), Deployment::Deployed);
    let due = game.resource::<DueIndex<Deployment>>().due_at(entity);
    assert_eq!(due, None);
    game.entity_mut(entity).remove::<Dead>();
    game.step();
    assert_eq!(deployed(&game, gunner), (Deployment::Deployed, true));
}

#[test]
fn a_turret_of_a_unit_that_deploys_turns_only_while_it_stands_deployed() {
    // Its turret of 180° a second, 6° a tick, rests through its unpack's ticks 0 to 2, and turns
    // from tick 3, which deploys it before it aims: 6(k + 1)° after tick 3 + k, 90° after tick 17,
    // where its attack starts.
    let mut game = fight_match();
    let [gunner, _] = deploy_fight(&mut game, 3, 6, |game, gunner| {
        let rate = *game.resource::<MatchRate>();
        let slot_kind = DeclaredName::new("weapon").unwrap();
        let data = TurretData::new(Num::int(180), Num::int(2), slot_kind).unwrap();
        Units::give_type(game, gunner, Turret::of(&data, SlotKind::new(0), rate));
    });
    let angle = |game: &Match| game.part::<TurretAim>(gunner).angle();
    game.steps(3);
    assert_eq!(angle(&game), Num::ZERO);
    game.step();
    assert_eq!(angle(&game), Num::int(6));
    game.steps(13);
    assert_eq!(angle(&game), Num::int(84));
    assert_eq!(Attack::of(&game, gunner).started(), None);
    game.step();
    assert_eq!(angle(&game), Num::int(90));
    assert_eq!(Attack::of(&game, gunner).started(), Some(Tick::new(17)));
    // A walk packs it, and its turret turns back toward its rest at half its rate, 3° a tick.
    walk(&mut game, gunner, Some((0, 0, 10)));
    game.step();
    assert_eq!(angle(&game), Num::int(87));
}
