use std::num::NonZeroI64;
use std::sync::Arc;

use bevy_ecs::query::{With, Without};
use campfire_abilities::{Abilities, CastData};
use campfire_actions::{ActionData, ActionTarget, EffectTo, Targeting};
use campfire_airfields::{FormationData, Run, RunEffectData};
use campfire_geometry::Bounds;
use campfire_navigation::{FlightData, Navigation, WingsData};
use campfire_script::ScriptLimits;
use campfire_sim::{MatchRate, Position};
use campfire_units::{Deaths, Facing, MapBook};

use super::*;
use crate::abilities::effect;

/// Square bounds of `half` meters each way from the origin.
const fn square(half: i64) -> Bounds {
    Bounds::new([Num::int(-half); 2], [Num::int(half); 2]).unwrap()
}

/// The living aircraft of runs, by stable id: each one's place and the degrees it faces.
fn aircraft(game: &mut Match) -> Vec<(Vec3, Num)> {
    let mut units =
        game.query_filtered::<(&StableId, &Position, &Facing), (With<Run>, Without<Dead>)>();
    let mut found: Vec<_> = units
        .iter(game)
        .map(|(&id, position, facing)| (id, position.get(), facing.degrees()))
        .collect();
    found.sort_unstable_by_key(|&(id, ..)| id);
    found
        .into_iter()
        .map(|(_, at, degrees)| (at, degrees))
        .collect()
}

/// An aircraft at `(x, 8, z)`, facing 90°.
const fn at(x: i64, z: i64) -> (Vec3, Num) {
    (
        Vec3::new(Num::int(x), Num::int(8), Num::int(z)),
        Num::int(90),
    )
}

#[test]
fn a_run_flies_in_from_the_edge_nearest_its_caster_in_its_v_and_leaves_past_the_bounds() {
    let mut game = Abilities::match_of(
        ScriptLimits::ROOMY,
        &[
            Capability::Stats,
            Capability::Combat,
            Capability::Abilities,
            Capability::Production,
            Capability::Navigation,
            Capability::Airfields,
        ],
    );
    MapBook::amend(&mut game, |_, map| {
        map.bounds = square(100);
        map.play = square(50);
    });
    let hawk = Units::load_type(&mut game, TypeScope::Mode, "hawk", &UnitTypeCore::default());
    Units::give_type(&mut game, hawk, MoveStep::new(Num::int(4)).unwrap());
    let hz = Num::int(NonZeroI64::from(game.resource::<MatchRate>().hz()).get());
    let wings = WingsData::new(hz, Num::int(10)).unwrap();
    let flight = FlightData::new(Num::int(8), hz, Num::int(3)).unwrap();
    Navigation::load_flight(&mut game, hawk, flight.winged(wings));
    let run = RunEffectData {
        unit_type: DeclaredName::new("hawk").unwrap(),
        lead: Num::int(46),
        formation: FormationData {
            count: NonZeroU8::new(3).unwrap(),
            spacing: Num::int(10),
        },
    };
    let data = ActionData {
        on_resolve: vec![effect(Arc::new(run), EffectTo::Reached)],
        ..ActionData::of(Targeting::Point, CastData::default())
    };
    let strike = Abilities::load_weapon(&mut game, "strike", &data);
    let caster = Spawn::named(&game, "caster", (0, 0, 40))
        .parts(Abilities::caster_parts(strike, 1))
        .place(&mut game);
    game.step();
    // From (0, 40) toward (0, −20), the run comes from the play area's most z, at (0, 50): the
    // lead 46 back at (0, 96), within the bounds, enters the tick after the cast, at its flight's
    // 8 m; each arm starts 6 past the bounds' most z, at (±10, 106), and enters 2 ticks later, at
    // (±10, 98), where its flight would be, as the lead has flown 2 steps of 4 m since. Each
    // flies from the tick after it enters, once its height makes it on wings.
    let point = ActionTarget::Point(Vec3::from((0, 0, -20)));
    Abilities::cast(&mut game, caster, point);
    assert_eq!(aircraft(&mut game), []);
    game.step();
    assert_eq!(aircraft(&mut game), [at(0, 96)]);
    game.step();
    assert_eq!(aircraft(&mut game), [at(0, 92)]);
    game.step();
    assert_eq!(aircraft(&mut game), [at(0, 88), at(10, 98), at(-10, 98)]);
    // The lead reaches the bounds' least z, −100, 47 ticks on, and leaves in the next, as its next
    // step would pass them; the arms, at −98 two ticks later, leave in the next; none dies.
    for _ in 0..47 {
        game.step();
    }
    assert_eq!(
        aircraft(&mut game),
        [at(0, -100), at(10, -90), at(-10, -90)]
    );
    game.step();
    assert_eq!(aircraft(&mut game), [at(10, -94), at(-10, -94)]);
    game.step();
    assert_eq!(aircraft(&mut game), [at(10, -98), at(-10, -98)]);
    game.step();
    assert_eq!(aircraft(&mut game), []);
    assert_eq!(game.resource::<Deaths>().iter().count(), 0);
    assert_eq!(Abilities::failed_calls(&mut game), []);
}
