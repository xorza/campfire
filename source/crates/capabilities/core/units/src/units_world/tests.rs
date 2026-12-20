use bevy_ecs::resource::Resource;
use campfire_common::PlayerSlot;
use campfire_declarations::Callbacks;
use campfire_sim::{Capability, EntityIndex, IdAllocator};

use super::*;

/// What one call of a leave callback saw.
#[derive(Debug, PartialEq, Eq)]
struct Call {
    capability: Capability,
    cause: LeaveCause,
    entities: Vec<Entity>,
    /// Whether each unit still held its stable id.
    whole: bool,
    /// The side of the first, as the call found it.
    side: (Option<Owner>, Option<Team>),
}

#[derive(Resource, Debug, Default)]
struct Calls(Vec<Call>);

fn record(world: &mut World, capability: Capability, entities: &[Entity], cause: LeaveCause) {
    let first = entities[0];
    let call = Call {
        capability,
        cause,
        entities: entities.to_vec(),
        whole: entities
            .iter()
            .all(|&at| world.get::<StableId>(at).is_some()),
        side: (
            world.get::<Owner>(first).copied(),
            world.get::<Team>(first).copied(),
        ),
    };
    world.resource_mut::<Calls>().0.push(call);
}

/// Whether a unit of `side` is in the match, as each of this test's has a team.
const fn world_holds(side: (Option<Owner>, Option<Team>)) -> bool {
    side.1.is_some()
}

fn stats(world: &mut World, entities: &[Entity], cause: LeaveCause) {
    record(world, Capability::Stats, entities, cause);
}

fn production(world: &mut World, entities: &[Entity], cause: LeaveCause) {
    record(world, Capability::Production, entities, cause);
}

#[test]
fn a_unit_leaves_through_each_capability_s_callback_then_goes() {
    let mut world = World::new();
    world.init_resource::<EntityIndex>();
    world.init_resource::<IdAllocator>();
    world.init_resource::<Calls>();
    // Registered out of the capabilities' order, which the calls follow.
    let mut callbacks = LeaveCallbacks::default();
    callbacks.register(Capability::Production, production);
    callbacks.register(Capability::Stats, stats);
    world.insert_resource(callbacks);
    let (first, second) = (Team::new(1), Team::new(2));
    let owner = Owner::new(PlayerSlot::new(3));
    let [a, b, c] = [first, first, second].map(|team| {
        let id = world.resource_mut::<IdAllocator>().allocate();
        world.spawn((id, team)).id()
    });
    let call = |capability, cause, entities: &[Entity], side| Call {
        capability,
        cause,
        entities: entities.to_vec(),
        whole: world_holds(side),
        side,
    };

    // A batch: each callback once, on the whole slice, while both hold every part.
    world.remove_units(&[a, b]);
    let seen = (None, Some(first));
    assert_eq!(
        std::mem::take(&mut world.resource_mut::<Calls>().0),
        [
            call(Capability::Stats, LeaveCause::Match, &[a, b], seen),
            call(Capability::Production, LeaveCause::Match, &[a, b], seen),
        ]
    );
    assert!(world.get_entity(a).is_err());
    assert!(world.get_entity(b).is_err());

    // No unit, no call.
    world.remove_units(&[]);
    assert_eq!(world.resource::<Calls>().0, []);

    // One already gone holds no part as the callbacks run, and nothing despawns.
    world.remove_units(&[a]);
    assert_eq!(
        std::mem::take(&mut world.resource_mut::<Calls>().0),
        [
            call(Capability::Stats, LeaveCause::Match, &[a], (None, None)),
            call(
                Capability::Production,
                LeaveCause::Match,
                &[a],
                (None, None)
            ),
        ]
    );
    assert!(world.get_entity(c).is_ok());

    // A change of side: the callbacks see the side it leaves, and are told the side it goes to,
    // then both are written; a change to no player takes the owner away.
    for (owner, team, left) in [
        (Some(owner), first, (None, Some(second))),
        (None, second, (Some(owner), Some(first))),
    ] {
        world.change_side(c, owner, team);
        let to = LeaveCause::Owner(Allegiance {
            team,
            owner: owner.map(Owner::player_slot),
        });
        assert_eq!(
            std::mem::take(&mut world.resource_mut::<Calls>().0),
            [
                call(Capability::Stats, to, &[c], left),
                call(Capability::Production, to, &[c], left),
            ]
        );
        let unit = world.entity(c);
        assert_eq!(unit.get::<Owner>().copied(), owner);
        assert_eq!(unit.get::<Team>().copied(), Some(team));
    }

    // A change of team alone leaves no player, so no callback runs.
    world.change_side(c, None, first);
    assert_eq!(world.resource::<Calls>().0, []);
    assert_eq!(world.get::<Team>(c).copied(), Some(first));
    assert_eq!(world.get::<Owner>(c), None);
}
