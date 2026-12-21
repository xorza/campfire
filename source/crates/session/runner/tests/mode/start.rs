use campfire_common::{DeclaredName, StableNumber, Tick};
use campfire_mode::internals::MarkerOf;
use campfire_package::LoadProblem;
use campfire_protocol::internals::TestKey;
use campfire_protocol::{InputRules, PlayerSlotPlan, SeedChain, SegmentCount};
use campfire_runner::{HostChoices, SessionRules, TermsError};
use campfire_script::CapabilityRefusal;
use campfire_sim::Position;
use campfire_sim::internals::SimWorldInternals;
use campfire_units::Deaths;
use campfire_units::internals::UnitsWorldInternals;
use campfire_values::Named;

use super::*;

#[test]
fn the_start_spawns_the_map_then_runs_on_match_start_and_timers_never_fire_early() {
    let mut game = mode_match(SCRIPT, ScriptLimits::ROOMY);
    // Before tick 0: the map's tower, 0, then the match start's spawns in order: the camp's
    // grunt, 1, at its marker; team a's spawn group of two, 2 and 3, at the path's start; team
    // b's spawn group of one, 4, at its end. Teams a and b are 0 and 1, neutral 2.
    assert_eq!(
        Mode::spawned_units(&game),
        [
            spawned(0, Vec3::from((-8, 0, 0)), 0, None),
            spawned(1, Vec3::from((0, 0, 0)), 2, None),
            spawned(2, Vec3::from((-10, 0, 0)), 0, Some(PathEnd::Start)),
            spawned(3, Vec3::from((-10, 0, 0)), 0, Some(PathEnd::Start)),
            spawned(4, Vec3::from((10, 0, 0)), 1, Some(PathEnd::End)),
        ]
    );
    let tower = Mode::entity_by_id(&game, 0);
    assert_eq!(
        game.get::<OnPath>(tower).map(|path| path.get()),
        Some(PathId::new(0))
    );
    // The match's map gives the camp's point by its tag and its param, as the script read it;
    // none for another param's value, a param no marker of the tag holds, or no such tag.
    let point = |tag, param, value| Mode::marker_point(&game, MarkerOf { tag, param, value });
    assert_eq!(point("camp", "unit_type", "grunt"), Some(Vec3::ZERO));
    assert_eq!(point("camp", "unit_type", "tower"), None);
    assert_eq!(point("spawn", "unit_type", "grunt"), None);
    assert_eq!(point("lair", "unit_type", "grunt"), None);
    // Each holds its stats from its spawn, before any refresh: a value for each of the 12 stats
    // the mode declares, the 3v3's 9 that `calc_damage` reads and its pools' health and mana and
    // `move_speed`, its type's at level 1, with no modifiers, as its first refresh derives them.
    let tower_type = *game.get::<UnitType>(tower).unwrap();
    let base = game.resource::<StatBook>().base_values(tower_type, 1);
    assert_eq!(base.len(), 12);
    assert_eq!(game.get::<UnitStats>(tower).unwrap().values(), base);
    // Beside them, the match's entity and each player's, of their named ids: players 0 and 1 of
    // team a, player 2 of b.
    let named: Vec<_> = game
        .resource::<EntityIndex>()
        .iter()
        .filter(|(id, _)| !id.is_allocated())
        .map(|(id, entity)| {
            (
                id,
                game.get::<Player>(entity).copied(),
                game.get::<Team>(entity),
            )
        })
        .collect();
    let player = |slot| {
        (
            StableId::of_player(PlayerSlot::new(slot)),
            Some(Player::new(PlayerSlot::new(slot))),
        )
    };
    let [zero, one, two] = [0, 1, 2].map(player);
    assert_eq!(
        named,
        [
            (StableId::MATCH, None, None),
            (zero.0, zero.1, Some(&Team::new(0))),
            (one.0, one.1, Some(&Team::new(0))),
            (two.0, two.1, Some(&Team::new(1))),
        ]
    );
    assert!(
        game.entity(game.match_entity().unwrap())
            .contains::<MatchEntity>()
    );
    assert_eq!(game.player_entity(PlayerSlot::new(3)), None);
    // The map's grid is the match's, for its 3 teams: a, b and the neutral one.
    let vision = game.resource::<VisionBook>().grid().unwrap();
    let grid = Grid::new(Num::int(1), bounds()).unwrap();
    assert_eq!((vision.grid, vision.teams), (grid, 3));
    assert_eq!(game.resource::<MapBook>().bounds, bounds());
    // Each unit type has the tag of the layer it moves on: the tower, of the second layer, `air`;
    // the grunt, with no body, the first's, `ground`.
    let tags = |id| {
        game.get::<UnitTags>(Mode::entity_by_id(&game, id))
            .unwrap()
            .tags
    };
    let tag = |name| game.resource::<MatchNames>().tags().named(name).unwrap();
    let layer_tags = [0, 1].map(|id| [tag("ground"), tag("air")].map(|tag| tags(id).contains(tag)));
    assert_eq!(layer_tags, [[false, true], [true, false]]);
    assert_eq!(tracked_state(&game), state("start", 0, 0, 0));

    // Set at the start, time 0: "every" is due at 1, the end of tick 0, and every tick after;
    // "once", 250 ms, 2.5 ticks rounded up to 3, at the end of tick 2, with its data.
    let mut seen = Vec::new();
    for _ in 0..4 {
        Mode::tick_inputs(&mut game, &[]);
        seen.push(tracked_state(&game));
    }
    assert_eq!(
        seen,
        [
            state("start", 0, 1, 0),
            state("start", 0, 2, 0),
            state("start", 7, 3, 0),
            state("start", 7, 4, 0),
        ]
    );
    assert!(Mode::failures(&mut game).is_empty());
}

#[test]
fn a_script_reads_the_units_the_map_places() {
    // The arena places one unit, a tower of team a at (−8, 0) and of no name, which the map's
    // units give as its file holds it, beside the units the start spawned; its id is the one the
    // load set aside, the match's first, 0, which the start spawned it with, and its handle the
    // living tower's, which `unit` gives by its place, and none past it or before. The map's
    // bounds run from (−10, −5) to (10, 6), and it has no data file.
    let script = "fn on_match_start(ctx) { let placed = ctx.map.units; let tower = placed[0]; \
                  let min = ctx.map.min; let max = ctx.map.max; \
                  ctx.state.phase = `${placed.len()} ${tower.unit_type} ${tower.team} \
                  ${tower.position.x} ${tower.position.z} ${tower.id} ${tower.name == ()} \
                  ${tower.unit.id} ${tower.unit.is_alive} ${ctx.map.unit(0).id} \
                  ${ctx.map.unit(1) == ()} ${ctx.map.unit(-1) == ()} \
                  ${min.x} ${min.z} ${max.x} ${max.z} ${ctx.map.data == ()}`; }";
    let game = mode_match(script, ScriptLimits::ROOMY);
    assert_eq!(
        Mode::field(&game, "phase"),
        StateValue::Text("1 tower a -8 0 0 true 0 true 0 true true -10 -5 10 6 true".into())
    );
    // A data file beside the map's is its data, read in place.
    let read = "fn on_match_start(ctx) { let data = ctx.map.data; \
                ctx.state.phase = `${data.get(\"scripts\").len()} \
                ${data.get(\"scripts\").at(1).get(\"delay\")} ${data.get(\"none\") == ()}`; }";
    let mut tree = mode_packages(read);
    tree.edit(
        MAP_DATA,
        Edit::Create("[[scripts]]\ndelay = 0\n\n[[scripts]]\ndelay = 30\n"),
    );
    let game = started(&tree, ScriptLimits::ROOMY).unwrap();
    assert_eq!(
        Mode::field(&game, "phase"),
        StateValue::Text("2 30 true".into())
    );
    let first = StableId::from(StableNumber::new(0));
    let tower = Units::type_named(&game, "tower").unwrap();
    assert_eq!(game.try_part::<UnitType>(first), Some(&tower));
    // A map that places the tower dead stands it dead from the start, its health none, with no
    // death recorded, which its scripts read so, and it stays for good, as no death took it
    // (04-capabilities/00-overview.md, A placement may stand dead).
    let alive = "fn on_match_start(ctx) { ctx.state.phase = `${ctx.map.unit(0).unit.is_alive}`; }";
    let mut tree = mode_packages(alive);
    tree.edit(
        MAP,
        Edit::Replace("position = [-8, 0]\n", "position = [-8, 0]\ndead = true\n"),
    );
    let mut game = started(&tree, ScriptLimits::ROOMY).unwrap();
    assert_eq!(
        Mode::field(&game, "phase"),
        StateValue::Text("false".into())
    );
    for _ in 0..3 {
        assert!(game.try_part::<Dead>(first).is_some());
        assert_eq!(game.part::<Life>(first).current(), Num::ZERO);
        assert!(game.resource::<Deaths>().iter().next().is_none());
        Mode::tick_inputs(&mut game, &[]);
    }
    assert!(Mode::failures(&mut game).is_empty());
}

#[test]
fn a_mode_whose_start_fails_starts_no_match() {
    // A type the mode does not declare, and `bolt`, a projectile's, which the view knows and a
    // spawn does not; each named by a param, so only the call checks it.
    let failing = "fn on_match_start(ctx) { ctx.spawn_unit(ctx.params.spawned, \"a\", ctx.map.markers(\"camp\")[0].position); }";
    for unit_type in ["ghost", "bolt"] {
        let mut set = mode_packages(failing);
        set.edit(
            DATA,
            Edit::Set("params.spawned", &format!("\"{unit_type}\"")),
        );
        set.edit(
            UNITS,
            Edit::Append("[units.bolt]\nprojectile = { speed = \"10\" }\n"),
        );
        set.edit(
            MANIFEST,
            Edit::Replace("\"abilities\", ", "\"abilities\", \"projectiles\", "),
        );
        let failed = started(&set, ScriptLimits::ROOMY).err();
        assert_eq!(
            failed.as_ref().map(CallError::kind),
            Some(FailureKind::Api(ApiError::Unknown(UnitType::NAMES))),
            "{unit_type}: {failed:?}"
        );
    }
}

#[test]
fn three_teams_walk_a_path_each_from_the_end_it_names() {
    // On the test map made spatial, 3 m up: team a and the neutral team walk `mid` from its start,
    // (−10, 3, 0); b from its end, (10, 3, 0). The neutral team's end is the member data names
    // `start`.
    let script = r#"
fn on_match_start(ctx) {
    ctx.spawn_group("a", "mid", PathEnd::Start, ["grunt"]);
    ctx.spawn_group("b", "mid", PathEnd::End, ["grunt"]);
    ctx.spawn_group("neutral", "mid", PathEnd::named("start"), ["grunt"]);
}

fn on_input(ctx, player, name, value) {
    if value == "named" {
        ctx.spawn_group("a", "mid", PathEnd::named("middle"), ["grunt"]);
    } else {
        ctx.spawn_group("a", "mid", value, ["grunt"]);
    }
}
"#;
    // A box stands on a flat map alone: the crate, which no walker meets, takes none.
    let mut set = mode_packages(script);
    let spatial = raised(set.text(MAP), 3);
    set.edit(MAP, Edit::Create(&spatial));
    set.edit(
        UNITS,
        Edit::Replace("collision = { box = [\"2.0\", \"2.0\"] }\n", ""),
    );
    let mut game = started(&set, ScriptLimits::ROOMY).unwrap();
    assert_eq!(game.resource::<MapBook>().metric(), Metric::Spatial);
    let up = |x| Vec3::new(Num::int(x), Num::int(3), Num::ZERO);
    let walkers = |game: &Match| <[_; 3]>::try_from(&Mode::spawned_units(game)[1..]).unwrap();
    assert_eq!(
        walkers(&game),
        [
            spawned(1, up(-10), 0, Some(PathEnd::Start)),
            spawned(2, up(10), 1, Some(PathEnd::End)),
            spawned(3, up(-10), 2, Some(PathEnd::Start)),
        ]
    );
    // Each walks to the last waypoint from its end: a and the neutral team to (10, 3, 0), b to
    // (−10, 3, 0).
    let paths = &game.resource::<NavigationBook>().paths;
    let last =
        walkers(&game).map(|unit| paths.waypoint(PathId::new(0), 2, unit.walks_from.unwrap()));
    assert_eq!(last, [Some(up(10)), Some(up(-10)), Some(up(10))]);
    // A text that names no end fails the call of `named`, and a string in place of a member
    // fails the call of `spawn_group`, as no form of it takes one.
    Mode::tick_inputs(
        &mut game,
        &[(0, input("phase", "named")), (0, input("phase", "text"))],
    );
    assert_eq!(
        Mode::failures(&mut game),
        [
            FailureKind::Api(ApiError::UnknownMember(PathEnd::ENUM)),
            FailureKind::Runtime
        ]
    );
}

#[test]
fn a_box_spawns_only_where_it_has_room() {
    // Crates of 2 by 2 m on the first layer, where the map's tower is not, at markers. The start
    // spawns one at (0, 2). An input then asks for one at (1, 2), over it; for two in one call, at
    // (4, 2) and (5, 2), the second over the first; for one at (10, 0), past the bounds at
    // x = 10; and for one at (2, 2), which touches the first, and has room. Each refused call
    // fails, and spawns nothing. A vector moves a marker's point: c0's 3 m along +z is (0, 5),
    // clear of the first. A point 2,000,000 m off is past the world's bound of 2²⁰ m, which
    // the call refuses before it reads the point.
    let script = r#"
fn crate_at(ctx, marker) {
    ctx.spawn_unit("crate", "a", ctx.map.markers(marker)[0].position)
}

fn on_match_start(ctx) {
    crate_at(ctx, "c0");
}

fn take_input(ctx, player, name, value) {
    if value == "twice" {
        crate_at(ctx, "c4");
        crate_at(ctx, "c5");
    } else if value == "shifted" {
        ctx.spawn_unit("crate", "a", ctx.map.markers("c0")[0].position + vector(0, 0, 3));
    } else if value == "far" {
        ctx.spawn_unit("crate", "a", vector(0, 0, 2000000));
    } else {
        crate_at(ctx, value);
    }
}
"#;
    let mut set = mode_packages(&format!("{script}{PICKING}"));
    for (name, (x, z)) in [("c0", (0, 2)), ("c1", (1, 2)), ("c2", (2, 2))]
        .into_iter()
        .chain([("c4", (4, 2)), ("c5", (5, 2)), ("c10", (10, 0))])
    {
        let marker = format!(
            "\n[[markers]]\nname = \"{name}\"\ntags = [\"{name}\"]\nposition = [{x}, {z}]\n"
        );
        set.edit(MAP, Edit::Append(&marker));
    }
    let mut game = started(&set, ScriptLimits::ROOMY).unwrap();
    let crates = |game: &Match| {
        let mut at: Vec<Vec3> = game
            .resource::<EntityIndex>()
            .iter()
            .map(|(_, entity)| game.entity(entity))
            .filter(|unit| {
                unit.get::<Body>()
                    .is_some_and(|body| body.half_edges().is_some())
            })
            .map(|unit| unit.get::<Position>().unwrap().get())
            .collect();
        at.sort_unstable_by_key(|position| (position.x, position.z));
        at
    };
    let ground = |x: i64, z: i64| Vec3::new(Num::int(x), Num::ZERO, Num::int(z));
    assert_eq!(crates(&game), [ground(0, 2)]);
    for value in ["c1", "twice", "c10"] {
        Mode::tick_inputs(&mut game, &[(0, input("phase", value))]);
        assert_eq!(crates(&game), [ground(0, 2)], "{value}");
        assert_eq!(
            Mode::failures(&mut game).last(),
            Some(&FailureKind::Api(ModeRefusal::NoRoom.refused())),
            "{value}"
        );
    }
    Mode::tick_inputs(&mut game, &[(0, input("phase", "c2"))]);
    assert_eq!(crates(&game), [ground(0, 2), ground(2, 2)]);
    assert!(Mode::failures(&mut game).is_empty());
    Mode::tick_inputs(&mut game, &[(0, input("phase", "shifted"))]);
    assert_eq!(crates(&game), [ground(0, 2), ground(0, 5), ground(2, 2)]);
    Mode::tick_inputs(&mut game, &[(0, input("phase", "far"))]);
    assert_eq!(crates(&game), [ground(0, 2), ground(0, 5), ground(2, 2)]);
    assert_eq!(
        Mode::failures(&mut game).last(),
        Some(&FailureKind::Api(ApiError::PastBound))
    );
    // Two calls of one batch, two players' inputs of one tick, each place a crate at c4: the
    // first takes the room, which the second finds taken, though the batch's view, read before
    // the first, holds no crate there.
    let both = [(0, input("phase", "c4")), (1, input("phase", "c4"))];
    Mode::tick_inputs(&mut game, &both);
    let placed = [ground(0, 2), ground(0, 5), ground(2, 2), ground(4, 2)];
    assert_eq!(crates(&game), placed);
    assert_eq!(
        Mode::failures(&mut game),
        [FailureKind::Api(ModeRefusal::NoRoom.refused())]
    );
}

#[test]
fn a_unit_spawns_at_the_room_nearest_a_point_clear_of_every_body() {
    // Crates of 2 by 2 m, a scout of 0.5 m that walks, and a wall of the square from (−7, −4) to
    // (−5, −2). A probe spawns a grunt, which has no body, where `room_near` finds room for a
    // crate, or records `none` (04-capabilities/navigation.md, A script finds room near a point;
    // 04-capabilities/navigation.md, Every body is tested for room).
    let script = r#"
fn probe(ctx, x, z, gap, steps) {
    let at = ctx.room_near("crate", vector(x, 0, z), gap, steps);
    if at == () {
        ctx.state.phase = "none";
    } else {
        ctx.spawn_unit("grunt", "a", at);
    }
}

fn take_input(ctx, player, name, value) {
    if value == "clear" || value == "near" {
        probe(ctx, 0, 0, 1, 4);
    } else if value == "gap" {
        probe(ctx, 0, 0, 2, 4);
    } else if value == "steps" {
        probe(ctx, 0, 0, 1, 2);
    } else if value == "wall" {
        probe(ctx, -6, -3, 1, 4);
    } else if value == "crate" {
        ctx.spawn_unit("crate", "a", vector(0, 0, 0));
    } else if value == "pair" {
        for i in 0..2 {
            ctx.spawn_unit("crate", "a", ctx.room_near("crate", vector(7, 0, 3), 1, 4));
        }
    } else if value == "scouts" {
        for i in 0..2 {
            ctx.spawn_unit("scout", "a", ctx.room_near("scout", vector(-6, 0, 3), 1, 4));
        }
    } else if value == "stacked" {
        ctx.spawn_unit("scout", "a", vector(6, 0, -3));
        ctx.spawn_unit("scout", "a", vector(6, 0, -3));
    } else if value == "over" {
        ctx.spawn_unit("scout", "a", vector(0, 0, 0));
    } else if value == "wide" {
        ctx.room_near("crate", vector(0, 0, 0), 1, 129);
    }
}
"#;
    let mut set = mode_packages(&format!("{script}{PICKING}"));
    set.edit(
        UNITS,
        Edit::Append(
            "\n[units.scout]\ntags = [\"scout\"]\npools = [\"health\"]\n\
         stats = { health = { base = 10 }, move_speed = { base = 10 } }\n\
         combat = { on_death = \"stay\" }\ncollision = { radius = \"0.5\" }\n",
        ),
    );
    set.edit(
        MAP,
        Edit::Append("\n[[navigation.walls]]\npoints = [[-7, -4], [-5, -4], [-5, -2], [-7, -2]]\n"),
    );
    let mut game = started(&set, ScriptLimits::ROOMY).unwrap();
    let ground = |x: i64, z: i64| Vec3::new(Num::int(x), Num::ZERO, Num::int(z));
    let at = |game: &mut Match, shape: fn(Option<&Body>) -> bool| {
        let mut at: Vec<Vec3> = game
            .query_filtered::<(&Position, Option<&Body>), With<UnitType>>()
            .iter(game)
            .filter(|(_, body)| shape(*body))
            .map(|(position, _)| position.get())
            .collect();
        at.sort_unstable_by_key(|position| (position.x, position.z));
        at
    };
    let grunts = |game: &mut Match| at(game, |body| body.is_none());
    let crates = |game: &mut Match| {
        at(game, |body| {
            body.is_some_and(|body| body.half_edges().is_some())
        })
    };
    let scouts = |game: &mut Match| {
        at(game, |body| {
            body.and_then(|body| body.radius()) == Some(Num::HALF)
        })
    };
    let probe = |game: &mut Match, value| {
        Mode::tick_inputs(game, &[(0, input("phase", value))]);
        assert!(Mode::failures(game).is_empty(), "{value}");
    };

    // Clear, the point itself.
    probe(&mut game, "clear");
    assert_eq!(grunts(&mut game), [ground(0, 0)]);
    // A crate at (0, 0): a crate 1 m clear of it, its 4 m square grown by the gap, stands 3 m off
    // along x or z, first at angle 0, along +x; with a gap of 2, on a grid of 2, 4 m off; and none
    // within 2 steps.
    probe(&mut game, "crate");
    probe(&mut game, "near");
    probe(&mut game, "gap");
    assert_eq!(
        grunts(&mut game),
        [ground(0, 0), ground(3, 0), ground(4, 0)]
    );
    probe(&mut game, "steps");
    assert_eq!(Mode::field(&game, "phase"), StateValue::Text("none".into()));
    // Inside the wall: every point within 2 m along each axis overlaps it, grown; the first at
    // 3 m, along +x, touches the crate at (0, 0) and has room.
    probe(&mut game, "wall");
    assert_eq!(
        grunts(&mut game),
        [ground(-3, -3), ground(0, 0), ground(3, 0), ground(4, 0)]
    );
    // Two crates of one call: the first at (7, 3); the second clear of it, the first at 3 m,
    // (10, 3), past the bounds at x = 10, so the next by angle, along −z, (7, 0).
    probe(&mut game, "pair");
    assert_eq!(
        crates(&mut game),
        [ground(0, 0), ground(7, 0), ground(7, 3)]
    );
    // Two scouts of one call, which walk: the second 2 m off the first, its 0.5 m and 1 m of gap
    // past the first's 0.5 m.
    probe(&mut game, "scouts");
    assert_eq!(scouts(&mut game), [ground(-6, 3), ground(-4, 3)]);

    // Two scouts of one call on one point, and a scout over a crate: refused, and the refused
    // call spawns nothing.
    for value in ["stacked", "over"] {
        Mode::tick_inputs(&mut game, &[(0, input("phase", value))]);
        assert_eq!(
            Mode::failures(&mut game),
            [FailureKind::Api(ModeRefusal::NoRoom.refused())],
            "{value}"
        );
    }
    assert_eq!(scouts(&mut game), [ground(-6, 3), ground(-4, 3)]);
    // A search past 128 steps is refused.
    Mode::tick_inputs(&mut game, &[(0, input("phase", "wide"))]);
    assert_eq!(
        Mode::failures(&mut game),
        [FailureKind::Api(ModeRefusal::RoomSearch.refused())]
    );
}

#[test]
fn a_search_for_room_and_a_spawn_take_a_bodys_angle() {
    // A crate of 2 by 2 m at (0, 0), and a slab of 4 by 2 m near (3, 0), 1 m clear: unturned, its
    // 2 m and 1 m of gap reach x = 0, past the crate's side at 1, so it stands at (4, 0); turned to
    // 90°, its 1 m and the gap reach x = 1, which touches, so it stands at (3, 0)
    // (04-capabilities/navigation.md, A script finds room near a point).
    let script = r#"
fn take_input(ctx, player, name, value) {
    ctx.spawn_unit("crate", "a", vector(0, 0, 0));
    let at = vector(3, 0, 0);
    if value == "unturned" {
        ctx.spawn_unit("slab", "a", ctx.room_near("slab", at, 1, 4));
    } else {
        ctx.spawn_unit("slab", "a", ctx.room_near("slab", at, 1, 4, 90), 90);
    }
}
"#;
    let mut set = mode_packages(&format!("{script}{PICKING}"));
    set.edit(
        UNITS,
        Edit::Append(
            "\n[units.slab]\npools = [\"health\"]\nstats = { health = { base = 10 } }\n\
         combat = { on_death = \"stay\" }\ncollision = { box = [\"4\", \"2\"] }\n",
        ),
    );
    for (value, x, degrees) in [("unturned", 4, 0), ("turned", 3, 90)] {
        let mut game = started(&set, ScriptLimits::ROOMY).unwrap();
        Mode::tick_inputs(&mut game, &[(0, input("phase", value))]);
        assert!(Mode::failures(&mut game).is_empty(), "{value}");
        let mut bodies = game.query_filtered::<(&StableId, &Position, &Facing), With<Body>>();
        let slab = bodies.iter(&game).max_by_key(|(id, ..)| **id);
        let (_, at, facing) = slab.expect("the slab, spawned last");
        assert_eq!(at.get(), Vec3::from((x, 0, 0)), "{value}");
        assert_eq!(facing.degrees(), Num::int(degrees), "{value}");
    }
}

#[test]
fn a_search_for_room_keeps_a_way_for_a_walker() {
    // A hauler of 1.5 m walks, the ground's widest walker, and a U of crates of 2 by 2 m stands
    // from x = 1 to 9 and z = −5 to 3, open at z = 3 from x = 3 to 7. Inside it a hauler stands
    // only in the cells whose centers lie 1.5 m or more from each crate, the columns at x = 4.5
    // and 5.5 from z = −1.5 up, which it reaches through the mouth
    // (04-capabilities/navigation.md, A base keeps a way for each kind of walker).
    let script = r#"
fn take_input(ctx, player, name, value) {
    if value == "u" {
        for x in [2, 4, 6, 8] {
            ctx.spawn_unit("crate", "a", vector(x, 0, -4));
        }
        for z in [-2, 0, 2] {
            ctx.spawn_unit("crate", "a", vector(2, 0, z));
            ctx.spawn_unit("crate", "a", vector(8, 0, z));
        }
    } else if value == "crate" {
        ctx.spawn_unit("crate", "a", ctx.room_near("crate", vector(5, 0, 1), 1, 4));
    }
}
"#;
    let mut set = mode_packages(&format!("{script}{PICKING}"));
    set.edit(
        UNITS,
        Edit::Append(
            "\n[units.hauler]\ntags = [\"hauler\"]\npools = [\"health\"]\n\
         stats = { health = { base = 10 }, move_speed = { base = 10 } }\n\
         combat = { on_death = \"stay\" }\ncollision = { radius = \"1.5\" }\n",
        ),
    );
    let mut game = started(&set, ScriptLimits::ROOMY).unwrap();
    let probe = |game: &mut Match, value| {
        Mode::tick_inputs(game, &[(0, input("phase", value))]);
        let failures = Mode::failures(game);
        assert!(failures.is_empty(), "{value} {failures:?}");
    };
    let crates = |game: &mut Match| {
        let mut boxes = game.query_filtered::<(&Position, &Body), With<UnitType>>();
        let at = boxes
            .iter(game)
            .filter(|(_, body)| body.half_edges().is_some());
        let mut at: Vec<Vec3> = at.map(|(position, _)| position.get()).collect();
        at.sort_unstable_by_key(|position| (position.x, position.z));
        at
    };
    probe(&mut game, "u");
    assert_eq!(crates(&mut game).len(), 10);
    // The nearest room for a crate, (5, 1), its 4 m square grown by the gap touching both
    // walls, blocks the cells from z = −0.5 to 2.5 and shuts the two at z = −1.5 in; so does
    // (5, 2), the next with room by angle, which leaves those from −1.5 to −0.5. (5, 0) blocks
    // those from −1.5 to 1.5, and every cell left is reached through the mouth.
    probe(&mut game, "crate");
    let placed = crates(&mut game);
    assert_eq!(placed.len(), 11);
    assert!(placed.contains(&Vec3::from((5, 0, 0))));
}

#[test]
fn a_search_for_room_keeps_a_way_for_each_kind_of_walker() {
    // A scout of 0.5 m and a hauler of 1.5 m walk the ground. Crates of 2 by 2 m at x = 2 and 6,
    // z = −2, 0 and 2, and at (4, −4) leave a lane from x = 3 to 5 and z = −3 to 3, open at its
    // top: too narrow for the hauler, which stands only 1.5 m from each crate, and wide enough for
    // the scout, whose cells at x = 3.5 and 4.5 lie 0.5 m from them. A scout searched 0.5 m clear
    // of each body near (4, −1), on a grid of 0.5 m, stands there, 1 m from each side of the lane,
    // which its own kind reaches through the lane's top; the hauler's flood, which reaches no cell
    // of the lane, would set it outside, at (8, −1) (04-capabilities/navigation.md, A base keeps
    // a way for each kind of walker).
    let script = r#"
fn take_input(ctx, player, name, value) {
    if value == "lane" {
        ctx.spawn_unit("crate", "a", vector(4, 0, -4));
        for z in [-2, 0, 2] {
            ctx.spawn_unit("crate", "a", vector(2, 0, z));
            ctx.spawn_unit("crate", "a", vector(6, 0, z));
        }
    } else if value == "scout" {
        ctx.spawn_unit("scout", "a", ctx.room_near("scout", vector(4, 0, -1), num(1) / 2, 8));
    }
}
"#;
    let mut set = mode_packages(&format!("{script}{PICKING}"));
    set.edit(
        UNITS,
        Edit::Append(
            "\n[units.hauler]\ntags = [\"hauler\"]\npools = [\"health\"]\n\
         stats = { health = { base = 10 }, move_speed = { base = 10 } }\n\
         combat = { on_death = \"stay\" }\ncollision = { radius = \"1.5\" }\n\
         \n[units.scout]\ntags = [\"scout\"]\npools = [\"health\"]\n\
         stats = { health = { base = 10 }, move_speed = { base = 10 } }\n\
         combat = { on_death = \"stay\" }\ncollision = { radius = \"0.5\" }\n",
        ),
    );
    let mut game = started(&set, ScriptLimits::ROOMY).unwrap();
    for value in ["lane", "scout"] {
        Mode::tick_inputs(&mut game, &[(0, input("phase", value))]);
        let failures = Mode::failures(&mut game);
        assert!(failures.is_empty(), "{value} {failures:?}");
    }
    let mut boxes = game.query_filtered::<(&Position, &Body), With<UnitType>>();
    let at: Vec<Vec3> = boxes
        .iter(&game)
        .filter(|(_, body)| body.radius() == Some(Num::HALF))
        .map(|(position, _)| position.get())
        .collect();
    assert_eq!(at, [Vec3::from((4, 0, -1))]);
}

#[test]
fn a_unit_spawns_on_the_first_ring_with_room_and_faces_its_angle() {
    // A scout of 0.5 m rings (5, 2), whose wall stands 2 m from it each way along x and z. Each
    // point of its ring of 2 m lies 2 m or less from the center along x and z, on the wall or in
    // it, so none has room; on its ring of 3 m, 1 m out, a point 2.5 m or more out along x or z
    // lies 0.5 m clear of the wall, and the scout spawns at the first such, 3 m from the center,
    // facing the 90° its spawn gives it (09-zero-hour.md, A start is turned and ringed).
    let script = r#"
fn take_input(ctx, player, name, value) {
    if value == "ring" {
        let at = ctx.room_around("scout", vector(5, 0, 2), [2, 3], 1);
        ctx.spawn_unit("scout", player.team, at, player, 90);
    } else if value == "inner" {
        ctx.state.phase = if ctx.room_around("scout", vector(5, 0, 2), [2, 2], 1) == () { "none" } else { "room" };
    } else if value == "one" {
        ctx.room_around("scout", vector(5, 0, 2), [2], 1);
    } else if value == "reversed" {
        ctx.room_around("scout", vector(5, 0, 2), [3, 2], 1);
    } else if value == "flat" {
        ctx.room_around("scout", vector(5, 0, 2), [2, 3], 0);
    }
}
"#;
    let mut set = mode_packages(&format!("{script}{PICKING}"));
    set.edit(
        UNITS,
        Edit::Append(
            "\n[units.scout]\ntags = [\"scout\"]\npools = [\"health\"]\n\
         stats = { health = { base = 10 }, move_speed = { base = 10 } }\n\
         combat = { on_death = \"stay\" }\ncollision = { radius = \"0.5\" }\n",
        ),
    );
    set.edit(
        MAP,
        Edit::Append("\n[[navigation.walls]]\npoints = [[3, 0], [7, 0], [7, 4], [3, 4]]\n"),
    );
    let mut game = started(&set, ScriptLimits::ROOMY).unwrap();
    Mode::tick_inputs(&mut game, &[(0, input("phase", "ring"))]);
    assert!(Mode::failures(&mut game).is_empty());
    let scouts: Vec<(Vec3, Num)> = game
        .query_filtered::<(&Position, &Facing, &Body), With<UnitType>>()
        .iter(&game)
        .filter(|(_, _, body)| body.radius() == Some(Num::HALF))
        .map(|(position, facing, _)| (position.get(), facing.degrees()))
        .collect();
    let [(at, degrees)] = scouts[..] else {
        panic!("one scout spawns, not {scouts:?}");
    };
    let off = at - Vec3::new(Num::int(5), Num::ZERO, Num::int(2));
    // The ring's points stand at its radius by the sine and cosine of a fixed-point angle, each a
    // bit or two off: a thousandth of a meter holds them.
    let bit = Num::int(1) / Num::int(1000);
    assert!((off.ground().length() - Num::int(3)).abs() < bit, "{off:?}");
    assert!(
        off.x.abs().max(off.z.abs()) >= Num::int(5) / Num::int(2),
        "{off:?}"
    );
    assert_eq!(degrees, Num::int(90));
    Mode::tick_inputs(&mut game, &[(0, input("phase", "inner"))]);
    assert_eq!(Mode::field(&game, "phase"), StateValue::Text("none".into()));
    // Radii of one number, out of order, or rings of no gap are refused.
    for value in ["one", "reversed", "flat"] {
        Mode::tick_inputs(&mut game, &[(0, input("phase", value))]);
        assert_eq!(
            Mode::failures(&mut game),
            [FailureKind::Api(ModeRefusal::RingSearch.refused())],
            "{value}"
        );
    }
}

#[test]
fn a_placed_unit_stands_at_its_height_and_faces_its_angle() {
    // The tower placed 3 m above the ground at (-8, 0), turned by -90°: it faces 270°, and every
    // unit the start spawns faces 0°.
    let mut set = mode_packages(SCRIPT);
    let tower = "position = [-8, 0]\n";
    set.edit(
        MAP,
        Edit::Replace(tower, &format!("{tower}height = 3\nangle = -90\n")),
    );
    let game = started(&set, ScriptLimits::ROOMY).unwrap();
    let tower = game.entity(Mode::entity_by_id(&game, 0));
    let raised = Vec3::new(Num::int(-8), Num::int(3), Num::ZERO);
    assert_eq!(
        tower.get::<Position>().map(|position| position.get()),
        Some(raised)
    );
    assert_eq!(
        tower.get::<Facing>().map(|facing| facing.degrees()),
        Some(Num::int(270))
    );
    let grunt = game.entity(Mode::entity_by_id(&game, 1));
    assert_eq!(
        grunt.get::<Facing>().map(|facing| facing.degrees()),
        Some(Num::ZERO)
    );

    // A height past the world's bound; and on a spatial map, whose points hold their own, any
    // height but 0.
    let map = MapData::planar(bounds());
    let ground = MapPoint::ground(0, 0);
    assert_eq!(
        map.placed_at(&ground, Num::int(1 << 21)),
        Err(ModeError::OutOfBounds)
    );
    let map = map.with(MetricData(Metric::Spatial));
    let space = MapPoint::Space([Num::ZERO, Num::ONE, Num::ZERO]);
    let lifted = Vec3::new(Num::ZERO, Num::int(1), Num::ZERO);
    assert_eq!(map.placed_at(&space, Num::ZERO), Ok(lifted));
    assert_eq!(
        map.placed_at(&space, Num::int(3)),
        Err(ModeError::SpatialHeight)
    );
}

#[test]
fn a_mode_asks_who_came_into_who_left_and_who_stands_in_a_region_its_map_watches() {
    // The tower, unit 0, stands in the pad, 2 by 4 m from (4, 0), from tick 1, and out of it from
    // tick 3. An input runs ahead of its tick's visits, so it reads those of the tick before: the
    // tower came in as tick 2's asks and left as tick 4's does, and in no other, and stands in it
    // as ticks 2 and 3 ask. An id of no unit came in and left never, and the yard, which the map
    // does not watch, is refused.
    let script = r#"
fn take_input(ctx, player, name, value) {
    let marker = ctx.map.markers(if value == "yard" { "yard" } else { "pad" })[0];
    let id = if value == "none" { 999 } else { 0 };
    ctx.state.phase = `${marker.has_entered(id)} ${marker.has_left(id)} ${marker.has_unit(id)}`;
}
"#;
    let mut set = mode_packages(&format!("{script}{PICKING}"));
    set.edit(
        MAP,
        Edit::Append(
            "\n[[markers]]\nname = \"pad\"\ntags = [\"pad\"]\n\
             region = [[4, 0], [6, 0], [6, 4], [4, 4]]\nwatched = true\n\
             \n[[markers]]\nname = \"yard\"\ntags = [\"yard\"]\n\
             region = [[4, 0], [6, 0], [6, 4], [4, 4]]\n",
        ),
    );
    let mut game = started(&set, ScriptLimits::ROOMY).unwrap();
    let tower = Mode::entity_by_id(&game, 0);
    let mut asked = |to: Option<(i32, i32, i32)>, value| {
        if let Some(to) = to {
            game.entity_mut(tower).insert(Position::from(to));
        }
        Mode::tick_inputs(&mut game, &[(0, input("phase", value))]);
        let StateValue::Text(phase) = Mode::field(&game, "phase") else {
            panic!("the phase is a text");
        };
        (phase, Mode::failures(&mut game))
    };
    let said = |text: &str| (text.to_owned(), Vec::new());
    assert_eq!(asked(None, "tower"), said("false false false"));
    assert_eq!(asked(Some((5, 0, 2)), "tower"), said("false false false"));
    assert_eq!(asked(None, "tower"), said("true false true"));
    assert_eq!(asked(Some((9, 0, 2)), "tower"), said("false false true"));
    assert_eq!(asked(None, "tower"), said("false true false"));
    assert_eq!(asked(Some((5, 0, 2)), "none"), said("false false false"));
    let refused = vec![FailureKind::Api(ModeRefusal::Unwatched.refused())];
    assert_eq!(asked(None, "yard").1, refused);
}

#[test]
fn a_region_finds_the_living_units_a_player_owns_in_it() {
    // Player 0's hero spawns at team a's spawn, (0, −5), on the edge of the gate, 2 by 1 m north
    // of it; player 1, who picks nothing, has none there, nor does a point. The hero dead, the
    // gate holds none of player 0's either.
    let script = "
fn take_input(ctx, player, name, value) {
    let marker = ctx.map.markers(value)[0];
    ctx.state.phase = `${marker.units_of(player).len()}`;
}
";
    let mut set = mode_packages(&format!("{script}{PICKING}"));
    set.edit(
        MAP,
        Edit::Append(
            "\n[[markers]]\nname = \"gate\"\ntags = [\"gate\"]\n\
             region = [[-1, -5], [1, -5], [1, -4], [-1, -4]]\n",
        ),
    );
    let mut game = started(&set, ScriptLimits::ROOMY).unwrap();
    Mode::tick_inputs(&mut game, &[(0, input("hero", "hero-x"))]);
    let asked = |game: &mut Match, player, value| {
        Mode::tick_inputs(game, &[(player, input("phase", value))]);
        assert_eq!(Mode::failures(game), []);
        Mode::field(game, "phase")
    };
    let count = |count: &str| StateValue::Text(count.into());
    assert_eq!(asked(&mut game, 0, "gate"), count("1"));
    assert_eq!(asked(&mut game, 1, "gate"), count("0"));
    assert_eq!(asked(&mut game, 0, "spawn"), count("0"));
    let hero = game.avatar_of(PlayerSlot::new(0)).unwrap().entity;
    game.entity_mut(hero).insert(Dead);
    assert_eq!(asked(&mut game, 0, "gate"), count("0"));
}

#[test]
fn a_name_set_again_restarts_its_timer_and_a_cancel_ends_it_and_no_other() {
    // `every` set to repeat each tick, then again each 2 ticks, which restarts it as the second,
    // and `once`, due in 3. The input of tick 2 sets `every` again, then cancels it, which ends
    // it.
    let script = r#"
fn on_match_start(ctx) {
    ctx.every("every", 100);
    ctx.every("every", 200);
    ctx.after("once", 300, 5);
}

fn on_timer(ctx, name, data) {
    if name == "every" {
        ctx.state.count += 1;
    } else {
        ctx.state.seen = data;
    }
}

fn on_input(ctx, player, name, value) {
    ctx.every("every", 100);
    ctx.cancel_timer("every");
}
"#;
    // It fires at the end of tick 1 alone, as the first set fired at the end of tick 0 too: 1.
    let mut game = mode_match(script, ScriptLimits::ROOMY);
    Mode::tick_inputs(&mut game, &[]);
    Mode::tick_inputs(&mut game, &[]);
    assert_eq!(Mode::field(&game, "count"), StateValue::Int(1));
    // Then no `every` fires, and `once` does, at the end of tick 2, with its data.
    Mode::tick_inputs(&mut game, &[(0, input("probe", ""))]);
    for _ in 0..3 {
        Mode::tick_inputs(&mut game, &[]);
    }
    assert_eq!(Mode::failures(&mut game), []);
    assert_eq!(Mode::field(&game, "count"), StateValue::Int(1));
    assert_eq!(Mode::field(&game, "seen"), StateValue::Int(5));
    assert!(game.resource::<Timers>().due(Tick::new(u64::MAX)).is_none());
}

#[test]
fn a_timer_its_own_call_cancels_ends_alone() {
    // `every` repeats each 3 ticks, and `late` is due once, 10 ticks from the start; the third
    // call of `every` cancels it, as the last timer of the list is `late`.
    let script = r#"
fn on_match_start(ctx) {
    ctx.every("every", 300);
    ctx.after("late", 1000);
}

fn on_timer(ctx, name, data) {
    if name == "every" {
        ctx.state.count += 1;
        if ctx.state.count == 3 {
            ctx.cancel_timer("every");
        }
    } else {
        ctx.state.seen += 1;
    }
}
"#;
    let mut game = mode_match(script, ScriptLimits::ROOMY);
    // A timer due n ticks from the start fires at the end of tick n − 1, as the timers of the
    // test before: `every` at the ends of ticks 2, 5 and 8 and never after its cancel, and
    // `late` once, at the end of tick 9.
    let mut ran = Vec::new();
    for _ in 0..13 {
        Mode::tick_inputs(&mut game, &[]);
        ran.push(["count", "seen"].map(|name| Mode::field(&game, name)));
    }
    let every = [0, 0, 1, 1, 1, 2, 2, 2, 3, 3, 3, 3, 3];
    let late = [0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1];
    let expected: Vec<_> = (every.into_iter().zip(late))
        .map(|(count, seen)| [count, seen].map(StateValue::Int))
        .collect();
    assert_eq!(ran, expected);
    assert_eq!(Mode::failures(&mut game), []);
    assert!(game.resource::<Timers>().due(Tick::new(u64::MAX)).is_none());
}

#[test]
fn a_session_on_a_map_of_players_plays_them_and_their_units() {
    // The arena declares three players: Alpha of team a, whom a person plays, Bravo of a and
    // Charlie of b, whom no one plays; its tower, of a, is Bravo's. The map makes a and b neutral,
    // where the mode leaves them hostile, and keeps the mode's a and neutral.
    let script = "fn on_match_start(ctx) { let players = ctx.map.players; \
                  ctx.state.phase = `${players.len()} ${players[0]} ${players[2]}`; }";
    let mut tree = mode_packages(script);
    tree.edit(
        MAP,
        Edit::Replace("path = \"mid\"\n", "path = \"mid\"\nowner = 1\n"),
    );
    tree.edit(MAP, Edit::Append(MAP_PLAYERS));
    let packages = tree.packages();
    let rules = SessionRules::of(&packages);
    let map = rules.map_players(PlayerSlotPlan::Open).unwrap();
    assert_eq!(
        map.plans,
        [
            PlayerSlotPlan::Open,
            PlayerSlotPlan::Bot,
            PlayerSlotPlan::Bot
        ]
    );
    assert_eq!(map.picks.teams.places(), [0, 0, 1]);
    // The terms of the map's plan, its open player slot taken or not, check; a bot in the
    // person's player slot, the host's own picks, or two player slots do not.
    let terms = |plans: &[PlayerSlotPlan], picks: &HostPicks| {
        rules.terms(HostChoices {
            server_key: TestKey::public(&TestKey::server()),
            seed_commitment: SeedChain::new([7; 32], SegmentCount::MIN).commitment(),
            tick_hz: packages.manifest().tick_hz.default(),
            inputs: InputRules::LAN,
            player_slots: plans.to_vec(),
            visibility: rules.visibility().settings(),
            picks,
        })
    };
    let [open, bot, player] = [
        PlayerSlotPlan::Open,
        PlayerSlotPlan::Bot,
        PlayerSlotPlan::Player,
    ];
    assert!(terms(&[open, bot, bot], &map.picks).is_ok());
    assert!(terms(&[player, bot, bot], &map.picks).is_ok());
    let refused =
        |plans: &[PlayerSlotPlan], picks: &HostPicks| terms(plans, picks).map(|_| ()).unwrap_err();
    assert_eq!(
        refused(&[bot, bot, bot], &map.picks),
        TermsError::OtherPlayers
    );
    let picks = HostPicks::defaults(packages.data(), 3);
    assert_eq!(refused(&[open, bot, bot], &picks), TermsError::OtherPlayers);
    let picks = HostPicks::defaults(packages.data(), 2);
    assert_eq!(refused(&[open, bot], &picks), TermsError::OtherPlayers);

    let mut game = MatchBuild::test_target_picked(&packages, 3, &map.picks);
    Mode::start_held(&mut game).unwrap();
    assert_eq!(
        Mode::field(&game, "phase"),
        StateValue::Text("3 Alpha Charlie".into())
    );
    let tower = Mode::entity_by_id(&game, 0);
    let owner = game.get::<Owner>(tower).copied().map(Owner::player_slot);
    assert_eq!(owner, Some(PlayerSlot::new(1)));
    let relations = game.relations();
    let [a, b, neutral] = [0, 1, 2].map(Team::new);
    assert_eq!(relations.between(a, b), Relation::Neutral);
    assert_eq!(relations.between(a, neutral), Relation::Neutral);
    assert_eq!(relations.between(b, neutral), Relation::Hostile);

    // A player's pick of a choice the mode lacks refuses the mode's load.
    let mut picking = mode_packages(script);
    let picks = MAP_PLAYERS.replace("team = \"b\"\n", "team = \"b\"\npicks = { nope = \"x\" }\n");
    picking.edit(MAP, Edit::Append(&picks));
    let error = picking.load().unwrap_err();
    let unknown = PlayerSlotPickError::Unknown(DeclaredName::new("nope").unwrap());
    assert!(matches!(
        &*error.problem,
        LoadProblem::MapPlayers(HostPickError::PlayerSlot(error)) if *error == unknown
    ));
}

/// The players a test of a map of players gives the arena, and a and b's relation there.
const MAP_PLAYERS: &str = r#"
[[players]]
name = "Alpha"
team = "a"
plays = "person"

[[players]]
name = "Bravo"
team = "a"

[[players]]
name = "Charlie"
team = "b"

[[relations]]
teams = ["a", "b"]
relation = "neutral"
"#;
