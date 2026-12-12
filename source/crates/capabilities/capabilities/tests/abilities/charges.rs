use std::sync::Arc;

use bevy_ecs::query::Without;

use campfire_abilities::*;
use campfire_actions::{
    ActionData, ActionSlots, ActionTarget, EffectTo, KillTetheredEffectData, ProgressDues,
    SlotKind, SpawnEffectData, Targeting, TimedSlots,
};
use campfire_capabilities::Match;
use campfire_capabilities::internals::*;
use campfire_common::{DeclaredName, PlayerSlot};
use campfire_math::Vec3;
use campfire_sim::internals::SimWorldInternals;
use campfire_sim::{Position, SimWorld, StableId};
use campfire_units::internals::Spawn;
use campfire_units::{Dead, Deaths, Owner, Stuck, Tethered, UnitsWorld};
use campfire_values::{FilterData, Rank, Team};

use crate::abilities::{abilities_match, effect, int};

/// A cast at any unit whose resolve spawns a combatant on its target: stuck to it, tethered to the
/// caster under `tethered`, and dying 100 ms, 3 ticks, after it spawns under `timed`.
fn plant(tethered: bool, timed: bool) -> ActionData {
    let spawn = SpawnEffectData {
        unit_type: DeclaredName::new("combatant").unwrap(),
        team: None,
        duration_ms: timed.then(|| int(100)),
        duration_ms_max: None,
        dies: timed,
        stick: true,
        tethered,
    };
    ActionData {
        on_resolve: vec![effect(Arc::new(spawn), EffectTo::Reached)],
        ..ActionData::of(
            Targeting::Unit(vec![FilterData::parse("all").unwrap()]),
            CastData::default(),
        )
    }
}

/// A cast of no target that kills the combatants tethered to its caster.
fn detonate() -> ActionData {
    let kill = KillTetheredEffectData {
        unit_type: DeclaredName::new("combatant").unwrap(),
    };
    ActionData {
        on_resolve: vec![effect(Arc::new(kill), EffectTo::Source)],
        ..ActionData::of(Targeting::None, CastData::default())
    }
}

/// The living units stuck to `host`, by stable id.
fn stuck_to(game: &mut Match, host: StableId) -> Vec<StableId> {
    let mut units = game.query_filtered::<(&StableId, &Stuck), Without<Dead>>();
    let mut stuck: Vec<_> = units
        .iter(game)
        .filter(|(_, stuck)| stuck.host() == host)
        .map(|(&id, _)| id)
        .collect();
    stuck.sort_unstable();
    stuck
}

/// Whether `id` is in the match and dead.
fn dead(game: &Match, id: StableId) -> bool {
    game.entity_of(id)
        .is_some_and(|entity| game.get::<Dead>(entity).is_some())
}

/// The units that died in the last tick.
fn died(game: &Match) -> Vec<StableId> {
    let deaths = game.resource::<Deaths>();
    deaths.iter().map(|death| death.fallen.id).collect()
}

/// Casts the ability of `caster`'s slot `slot` at `target`, in a tick.
fn cast_slot(game: &mut Match, caster: StableId, slot: u8, target: ActionTarget) {
    ProgressDues::change_unit(game, caster, |progress, dues| {
        progress.order(slot, target, dues);
    });
    game.step();
}

/// Player 0's caster sticks a combatant of 100 ms to an enemy 1 m off: it stands at its host's
/// place as the cast resolves, follows the host to 3 m as the next tick's moves end, and dies in
/// the third tick after its cast, at its life's end, of no killer, in that tick's deaths
/// (demolitions-and-mines.md, A charge is a unit stuck to its target; demolitions-and-mines.md, A
/// timed charge is a spawn's life). A second, stuck to a host that then dies, leaves with no
/// death as its host's death ends the tick.
#[test]
fn a_stuck_spawn_follows_its_host_dies_at_its_time_and_leaves_with_its_host() {
    let mut game = abilities_match();
    let timed = Abilities::load_weapon(&mut game, "timed", &plant(false, true));
    let stay = Abilities::load_weapon(&mut game, "stay", &plant(false, false));
    let caster = Abilities::caster(&mut game, timed, 1);
    let host = Spawn::named(&game, "combatant", (1, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    game.step();
    Abilities::cast(&mut game, caster, ActionTarget::Unit(host));
    let [charge] = stuck_to(&mut game, host)[..] else {
        panic!("one charge on its host");
    };
    let place = |game: &Match, id| game.get::<Position>(game.unit_entity(id)).unwrap().get();
    assert_eq!(place(&game, charge), Vec3::from((1, 0, 0)));
    let entity = game.unit_entity(host);
    *game.get_mut::<Position>(entity).unwrap() = Position::from(Vec3::from((3, 0, 0)));
    game.step();
    assert_eq!(place(&game, charge), Vec3::from((3, 0, 0)));
    assert!(!dead(&game, charge));
    game.step();
    assert!(!dead(&game, charge));
    game.step();
    assert!(dead(&game, charge));
    assert_eq!(died(&game), [charge]);
    assert_eq!(
        game.resource::<Deaths>().iter().next().unwrap().killer,
        None
    );

    let other = Abilities::caster(&mut game, stay, 1);
    Abilities::cast(&mut game, other, ActionTarget::Unit(host));
    let [kept] = stuck_to(&mut game, host)[..] else {
        panic!("one living charge on its host");
    };
    assert_ne!(kept, charge);
    game.drain_life(host);
    game.step();
    assert!(dead(&game, host));
    assert_eq!(game.entity_of(kept), None);
    assert_eq!(died(&game), [host]);
    assert_eq!(Abilities::failed_calls(&mut game), []);
}

/// Player 0's caster plants a tethered combatant on each of two enemies, and a second caster one on
/// the first: the first caster's detonation, of no target, kills its two in the tick it
/// resolves, in that tick's deaths, and spares the second caster's (demolitions-and-mines.md, A
/// remote charge waits for its maker). Then the second caster's death takes its tethered combatant
/// out with no death as the tick ends.
#[test]
fn a_detonation_kills_its_casters_bound_spawns_and_its_casters_death_takes_them() {
    let mut game = abilities_match();
    let remote = Abilities::load_weapon(&mut game, "remote", &plant(true, false));
    let blow = Abilities::load_weapon(&mut game, "detonate", &detonate());
    let slots = TimedSlots::new(ActionSlots::new([
        (remote, SlotKind::new(0), Rank::new(1)),
        (blow, SlotKind::new(1), Rank::new(1)),
    ]));
    let caster = Spawn::named(&game, "caster", Vec3::ZERO)
        .parts((Owner::new(PlayerSlot::new(0)), slots))
        .place(&mut game);
    let other = Abilities::caster(&mut game, remote, 1);
    let [first, second] = [1, 2].map(|x| {
        Spawn::named(&game, "combatant", (x, 0, 0))
            .team(Team::new(1))
            .place(&mut game)
    });
    game.step();
    Abilities::casts(
        &mut game,
        &[
            (caster, ActionTarget::Unit(first)),
            (other, ActionTarget::Unit(first)),
        ],
    );
    Abilities::cast(&mut game, caster, ActionTarget::Unit(second));
    let tethered_to = |game: &mut Match, maker: StableId| {
        let mut units = game.query::<(&StableId, &Tethered)>();
        let mut tethered: Vec<_> = units
            .iter(game)
            .filter(|(_, tethered)| tethered.maker() == maker)
            .map(|(&id, _)| id)
            .collect();
        tethered.sort_unstable();
        tethered
    };
    let mine = tethered_to(&mut game, caster);
    let [kept] = tethered_to(&mut game, other)[..] else {
        panic!("one charge of the other caster");
    };
    assert_eq!(mine.len(), 2);
    assert_eq!(stuck_to(&mut game, first).len(), 2);
    assert!(mine.iter().all(|&charge| !dead(&game, charge)));

    cast_slot(&mut game, caster, 1, ActionTarget::None);
    assert!(mine.iter().all(|&charge| dead(&game, charge)));
    assert_eq!(died(&game), mine);
    assert!(!dead(&game, kept));

    game.drain_life(other);
    game.step();
    assert!(dead(&game, other));
    assert_eq!(game.entity_of(kept), None);
    assert_eq!(died(&game), [other]);
    assert_eq!(Abilities::failed_calls(&mut game), []);
}
