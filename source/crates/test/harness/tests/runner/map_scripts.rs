//! A map's own scripts, as Zero Hour's rules package's mode runs them, played by a test mode
//! (09-zero-hour.md, A map's scripts run as its mode's).

use bevy_ecs::world::World;
use campfire_actions::{ActionBook, BarredOrder, PlayerBars, SlotTimes, UnitCommand};
use campfire_common::{PlayerSlot, StableNumber, Tick, Ticks};
use campfire_geometry::Bounds;
use campfire_harness::{FixedMatch, FixedSession, MatchUnits};
use campfire_interaction::Riders;
use campfire_math::{Num, Vec3};
use campfire_mode::internals::ModeWorldInternals;
use campfire_mode::{
    CameraChange, CameraFacing, CameraPlace, CameraSpan, CameraSpot, CaptionId, Cue, CueTremor,
    MatchCamera, MatchCaption, MatchCues, MatchEnd, MatchMix, MatchMusic, MatchResult, MatchStage,
    MatchTallies, MinimapMark, MixPart, ModeMusicId, ModeSoundId, ModeWorld, SoundVolume,
    StageFade, TallyId, WreckTimes,
};
use campfire_names::MatchNames;
use campfire_orders::{PrioritySetId, PrioritySets, TargetPriorities};
use campfire_players::PlayersWorld;
use campfire_progression::{Experience, PerkBar, PerkBook, PlayerPerks, PlayerPoints};
use campfire_script::StateValue;
use campfire_sim::internals::SimWorldInternals;
use campfire_sim::{Position, SimWorld, StableId};
use campfire_stats::PoolMeters;
use campfire_test_packages::{Edit, PackageTree, TestMode};
use campfire_units::{Body, Destination, Facing, PlayArea, PoolId, Units, UnitsWorld};
use campfire_values::{
    Allegiance, NameId, PackageIndex, Relation, Relations, Team, UnitTags, UnitType,
};
use campfire_vision::{ExploredCells, RevealArea, Reveals, Sight, Watch};

#[test]
fn a_map_of_players_runs_its_scripts_at_the_picked_level_and_ends_by_them() {
    // The field declares Hero, a person's, of the faction base, and Enemy, no one's, of no
    // faction, so it holds no unit and its player is destroyed; the scripts alone end the match.
    // Of the normal level, the default, its defeat runs: Enemy's team, the first hostile to Hero's,
    // wins. Of the hard level, its victory runs: Hero's team wins. A destroyed check of Hero, who
    // holds its center, holds at no level, and one of a name of no player holds at each.
    let mut tree = PackageTree::of(TestMode::Skirmish);
    let map = "test/engine/modes/skirmish/map/field/map.toml";
    tree.edit(map, Edit::Set("victory", "\"scripts\""));
    tree.edit(map, Edit::Append(MAP_PLAYERS));
    tree.edit(
        "test/engine/modes/skirmish/map/field/data.toml",
        Edit::Create(MAP_SCRIPTS),
    );
    let packages = tree.packages();
    let ended = |places: &[u8]| {
        let session = FixedSession::of_map(tree.packages()).picked(places);
        let mut fixed = session.start();
        fixed.step();
        fixed.game().match_end().map(MatchEnd::result)
    };
    let teams = |name: &str| {
        let teams = &packages.manifest().teams;
        let at = teams
            .iter()
            .position(|team| team.name.as_str() == name)
            .unwrap();
        Team::new(u8::try_from(at).unwrap())
    };
    assert_eq!(ended(&[1, 0, 0]), Some(MatchResult::Won(teams("player_2"))));
    assert_eq!(ended(&[2, 0, 0]), Some(MatchResult::Won(teams("player_1"))));
    // Of the easy level, no script of the hard or the normal runs, and the match goes on.
    assert_eq!(ended(&[0, 0, 0]), None);
}

#[test]
fn a_maps_scripts_keep_flags_call_subroutines_read_named_units_and_relate_players() {
    // Start, one shot, sets the flag and calls Sub, which sets counter 0 to 5, the subroutine
    // group Folder, whose script InGroup adds 1 to counter 1 and whose subroutine script it skips,
    // and Loop, which adds 1 to counter 2 and calls itself, run sixteen deep, the bound; then Hero
    // takes Enemy as an ally. Flagged, past it, sees the flag and Tank, Enemy's, living, and adds
    // 10 to counter 0; NotMine sees Tank of no Hero's and struck by none, and sets counter 3 to 7.
    // Hero takes Enemy as an ally, and Enemy Hero as neutral: their teams turn friendly.
    let mut tree = PackageTree::of(TestMode::Skirmish);
    let map = "test/engine/modes/skirmish/map/field/map.toml";
    tree.edit(map, Edit::Set("victory", "\"scripts\""));
    tree.edit(map, Edit::Append(MAP_PLAYERS));
    tree.edit(map, Edit::Append(TANK));
    tree.edit(
        "test/engine/modes/skirmish/map/field/data.toml",
        Edit::Create(CALLS),
    );
    let packages = tree.packages();
    let mut fixed = FixedSession::of_map(tree.packages()).start();
    fixed.step();
    let world = fixed.game();
    assert_eq!(world.match_end(), None);
    let state = world.mode_state();
    // State in the order of its fields' names.
    let field = |name: &str| {
        let names = packages.data().state.keys();
        let at = names.into_iter().position(|field| field.as_str() == name);
        &state[at.unwrap()]
    };
    assert_eq!(field("map_flags"), &StateValue::BoolList(vec![true]));
    assert_eq!(
        field("map_counters"),
        &StateValue::IntList(vec![15, 1, 16, 7])
    );
    assert_eq!(field("map_regards"), &StateValue::IntList(vec![2, 2, 1, 2]));
    let teams = |name: &str| {
        let teams = &packages.manifest().teams;
        let at = teams.iter().position(|team| team.name.as_str() == name);
        Team::new(u8::try_from(at.unwrap()).unwrap())
    };
    let relations = world
        .get::<Relations>(world.match_entity().unwrap())
        .unwrap();
    assert_eq!(
        relations.between(teams("player_1"), teams("player_2")),
        Relation::Friendly
    );
}

#[test]
fn a_maps_scripts_make_merge_move_and_delete_their_teams_units() {
    // Make creates Lead, Enemy's dozer of Convoy, at Road_1, but no second Tank while Tank lives,
    // nor a unit of a type the package has none of; then Raiders, Tank's team, merges into Convoy.
    // A frame on, Go moves Convoy to Road_2, as one group, then sets Tank on the road from its
    // waypoint nearest it, Road_1, 5 m off: Tank walks to Road_1, and Lead, at Road_1, of no body,
    // keeps none of its offset from the pair's middle, as the rules package's `[group_offset]`
    // holds it to 6 of its radii, so walks to Road_2 itself (04-capabilities/navigation.md,
    // Formation only away from the group; 04-capabilities/navigation.md, A group's offset reaches a
    // few of its unit's radii). Two frames on, Halt
    // stops Convoy, which stands from the next frame on; two frames later Gone deletes Convoy, Tank
    // and Lead, and Dead then sees Lead, made by a script, destroyed.
    let mut tree = PackageTree::of(TestMode::Skirmish);
    let map = "test/engine/modes/skirmish/map/field/map.toml";
    tree.edit(map, Edit::Set("victory", "\"scripts\""));
    tree.edit(map, Edit::Append(MAP_PLAYERS));
    tree.edit(map, Edit::Append(TANK));
    tree.edit(map, Edit::Append(ROAD));
    // The dozers walk 1 m a second, the most the mode allows.
    tree.edit(
        "test/engine/modes/skirmish/data/units.toml",
        Edit::Set("units.dozer.stats.move_speed", "{ base = 1 }"),
    );
    tree.edit(
        "test/engine/modes/skirmish/map/field/data.toml",
        Edit::Create(TEAMS),
    );
    let packages = tree.packages();
    let mut fixed = FixedSession::of_map(tree.packages()).start();
    let field = |world: &World, name: &str| {
        let names = packages.data().state.keys();
        let at = names.into_iter().position(|field| field.as_str() == name);
        world.mode_state()[at.unwrap()].clone()
    };
    fixed.step();
    fixed.step();
    let world = fixed.game();
    let StateValue::IntList(ids) = field(world, "map_unit_ids") else {
        panic!("the kept units are a list of ids");
    };
    let id = |id: i64| StableId::from(StableNumber::new(u64::try_from(id).unwrap()));
    // Raiders' Tank joined Convoy after Lead: Convoy's one instance, made by Lead's create,
    // holds the two, active, and Raiders' instance, left empty and active, went at the frame's end.
    let [lead, tank] = ids[..] else {
        panic!("Tank and Lead are kept: {ids:?}");
    };
    let (lead, tank) = (id(lead), id(tank));
    assert_eq!(
        field(world, "map_team_starts"),
        StateValue::IntList(vec![0, 2])
    );
    assert_eq!(
        field(world, "map_team_slots"),
        StateValue::IntList(vec![0, 0, 1])
    );
    assert_eq!(
        field(world, "map_team_states"),
        StateValue::IntList(vec![1])
    );
    assert_eq!(
        field(world, "map_name_holders"),
        StateValue::IntList(vec![-1, u64::from(lead).cast_signed()])
    );
    let enemy = |unit| world.allegiance_of(unit).unwrap().owner;
    assert_eq!(enemy(lead), enemy(tank));
    fixed.step();
    let world = fixed.game();
    let goal = |world: &World, unit| {
        let entity = world.entity_of(unit).unwrap();
        world
            .get::<Destination>(entity)
            .unwrap()
            .get()
            .map(|at| [at.x, at.z])
    };
    assert_eq!(goal(world, tank), Some([Num::ZERO, Num::int(-15)]));
    assert_eq!(goal(world, lead), Some([Num::ZERO, Num::int(15)]));
    assert_eq!(
        field(world, "map_counters"),
        StateValue::IntList(vec![-1, 1, 0, 0])
    );
    fixed.step();
    fixed.step();
    fixed.step();
    let world = fixed.game();
    assert_eq!(goal(world, tank), None);
    assert_eq!(goal(world, lead), None);
    fixed.step();
    fixed.step();
    let world = fixed.game();
    assert_eq!(world.entity_of(tank), None);
    assert_eq!(world.entity_of(lead), None);
    assert_eq!(
        field(world, "map_unit_ids"),
        StateValue::IntList(Vec::new())
    );
    assert_eq!(
        field(world, "map_team_slots"),
        StateValue::IntList(vec![0, 0, 0])
    );
    assert_eq!(
        field(world, "map_counters"),
        StateValue::IntList(vec![-1, -1, 9, -1])
    );
}

#[test]
fn a_maps_scripts_reinforce_their_teams_and_run_for_each_instance() {
    // Call brings Wave twice, two instances of 2 of Enemy's dozers each, from Road_1 to Road_2,
    // the newer first, and Guard, a singleton, whose one instance, inactive since the load, takes
    // its dozer at Road_2, its destination. Each, of Wave's instances, counts each in counter 1.
    // As the next frame starts, each new instance of Wave runs Arrived as the calling team, which
    // counts it in counter 0 and stops it, so the older stands from the frame after; then Cut
    // deletes Wave, its newest instance's units: that instance stays to the frame's end, so Each
    // counts it, then goes, and the older one is left.
    let mut tree = PackageTree::of(TestMode::Skirmish);
    let map = "test/engine/modes/skirmish/map/field/map.toml";
    tree.edit(map, Edit::Set("victory", "\"scripts\""));
    tree.edit(map, Edit::Append(MAP_PLAYERS));
    tree.edit(map, Edit::Append(ROAD));
    tree.edit(
        "test/engine/modes/skirmish/data/units.toml",
        Edit::Set("units.dozer.stats.move_speed", "{ base = 1 }"),
    );
    tree.edit(
        "test/engine/modes/skirmish/map/field/data.toml",
        Edit::Create(REINFORCE),
    );
    let packages = tree.packages();
    let mut fixed = FixedSession::of_map(tree.packages()).start();
    let field = |world: &World, name: &str| {
        let names = packages.data().state.keys();
        let at = names.into_iter().position(|field| field.as_str() == name);
        world.mode_state()[at.unwrap()].clone()
    };
    let ints = |values: &[i64]| StateValue::IntList(values.to_vec());
    let world = fixed.game();
    assert_eq!(field(world, "map_team_slots"), ints(&[0, 0, 1]));
    assert_eq!(field(world, "map_team_states"), ints(&[0]));
    fixed.step();
    let world = fixed.game();
    let StateValue::IntList(ids) = field(world, "map_unit_ids") else {
        panic!("the kept units are a list of ids");
    };
    let [newer_1, newer_2, older_1, older_2, guard] = ids[..] else {
        panic!("two instances of 2 and Guard's 1 are kept: {ids:?}");
    };
    assert!(older_2 < newer_1);
    assert_eq!(field(world, "map_team_starts"), ints(&[0, 2, 4, 5]));
    assert_eq!(field(world, "map_team_slots"), ints(&[0, 2, 3]));
    assert_eq!(field(world, "map_team_states"), ints(&[3, 3, 3]));
    assert_eq!(field(world, "map_counters"), ints(&[0, 2, 1]));
    fixed.step();
    let world = fixed.game();
    let id = |id: i64| StableId::from(StableNumber::new(u64::try_from(id).unwrap()));
    assert_eq!(
        field(world, "map_unit_ids"),
        ints(&[older_1, older_2, guard])
    );
    assert_eq!(field(world, "map_team_starts"), ints(&[0, 2, 3]));
    assert_eq!(field(world, "map_team_slots"), ints(&[0, 1, 2]));
    assert_eq!(field(world, "map_team_states"), ints(&[1, 1]));
    assert_eq!(field(world, "map_counters"), ints(&[2, 4, 0]));
    let goal = |unit| {
        let entity = world.entity_of(id(unit)).unwrap();
        world
            .get::<Destination>(entity)
            .unwrap()
            .get()
            .map(|at| [at.x, at.z])
    };
    // Wave's older instance walks to Road_2 as one group, from one point, as a dozer of the test
    // mode has no body; Guard stands at its destination.
    let road_2 = Some([Num::ZERO, Num::int(15)]);
    assert_eq!(goal(older_1), road_2);
    assert_eq!(goal(older_2), road_2);
    assert_eq!(goal(guard), None);
    fixed.step();
    let world = fixed.game();
    assert_eq!(world.entity_of(id(newer_1)), None);
    assert_eq!(world.entity_of(id(newer_2)), None);
    assert_eq!(field(world, "map_counters"), ints(&[2, 5, -1]));
    let stopped = |unit| {
        let entity = world.entity_of(id(unit)).unwrap();
        world.get::<Destination>(entity).unwrap().get()
    };
    assert_eq!(stopped(older_1), None);
    assert_eq!(stopped(older_2), None);
}

#[test]
fn a_maps_reinforcements_ride_their_transports_and_start_inside_their_own() {
    // Call brings Drop, 3 of Enemy's troopers in trucks of 2 from Road_1, and Full, 2 troopers
    // and a jeep of 2 that starts full. Drop's first truck takes 2, a second its third; the
    // trucks drive to Road_2 while the instance stays inactive, let them out there, which sets it
    // active, then drive back to Road_1 and are gone there. Full's jeep, made first, takes its 2,
    // and the instance, set active at once, drives to Road_2 (campaign.md, A reinforcement's
    // transport delivers it).
    let mut tree = PackageTree::of(TestMode::Skirmish);
    let map = "test/engine/modes/skirmish/map/field/map.toml";
    tree.edit(map, Edit::Set("victory", "\"scripts\""));
    tree.edit(map, Edit::Append(MAP_PLAYERS));
    tree.edit(map, Edit::Append(ROAD));
    tree.edit(
        "test/engine/modes/skirmish/data/units.toml",
        Edit::Append(TRANSPORTS),
    );
    tree.edit(
        "test/engine/modes/skirmish/manifest.toml",
        Edit::Replace("max_move_speed = \"1.0\"", "max_move_speed = \"10.0\""),
    );
    tree.edit(
        "test/engine/modes/skirmish/data/mode.toml",
        Edit::Append(ENTRY),
    );
    tree.edit(
        "test/engine/modes/skirmish/map/field/data.toml",
        Edit::Create(DELIVER),
    );
    let packages = tree.packages();
    let mut fixed = FixedSession::of_map(tree.packages()).start();
    let field = |world: &World, name: &str| {
        let names = packages.data().state.keys();
        let at = names.into_iter().position(|field| field.as_str() == name);
        world.mode_state()[at.unwrap()].clone()
    };
    let ints = |values: &[i64]| StateValue::IntList(values.to_vec());
    let id = |id: i64| StableId::from(StableNumber::new(u64::try_from(id).unwrap()));
    fixed.step();
    let world = fixed.game();
    let StateValue::IntList(ids) = field(world, "map_unit_ids") else {
        panic!("the kept units are a list of ids");
    };
    let [truck_1, a, b, truck_2, c, jeep, d, e] = ids[..] else {
        panic!("Drop's trucks and troopers and Full's jeep and troopers are kept: {ids:?}");
    };
    assert_eq!(field(world, "map_team_starts"), ints(&[0, 5, 8]));
    assert_eq!(field(world, "map_team_states"), ints(&[0, 3]));
    let riders = |world: &World, unit| {
        let entity = world.entity_of(id(unit));
        let riders = entity.and_then(|entity| world.get::<Riders>(entity));
        let riders = riders.into_iter().flat_map(Riders::iter);
        riders
            .map(|rider| u64::from(rider.id).cast_signed())
            .collect::<Vec<_>>()
    };
    assert_eq!(riders(world, truck_1), [a, b]);
    assert_eq!(riders(world, truck_2), [c]);
    assert_eq!(riders(world, jeep), [d, e]);
    assert_eq!(
        field(world, "map_deliveries"),
        ints(&[truck_1, 0, 0, truck_2, 0, 0])
    );
    // The trucks drive 1/3 m a tick from the order's Inputs at tick 1, so cover the 30 m to
    // Road_2 by tick 90's end: tick 91's frame finds them there and orders them out, which
    // tick 92's Inputs carries out at once, so its frame finds them empty, sets Drop active and
    // sends them back, the 90 ticks from tick 93 to tick 182; tick 183's frame finds them there
    // and removes them, gone the tick after.
    let until = |fixed: &mut FixedMatch, tick: u64| {
        while fixed.next_tick() <= Tick::new(tick) {
            fixed.step();
        }
    };
    until(&mut fixed, 90);
    let world = fixed.game();
    assert_eq!(
        field(world, "map_deliveries"),
        ints(&[truck_1, 0, 0, truck_2, 0, 0])
    );
    until(&mut fixed, 91);
    let world = fixed.game();
    assert_eq!(
        field(world, "map_deliveries"),
        ints(&[truck_1, 0, 1, truck_2, 0, 1])
    );
    assert_eq!(field(world, "map_team_states"), ints(&[0, 1]));
    assert_eq!(riders(world, truck_1), [a, b]);
    until(&mut fixed, 92);
    let world = fixed.game();
    assert_eq!(
        field(world, "map_deliveries"),
        ints(&[truck_1, 0, 2, truck_2, 0, 2])
    );
    assert_eq!(field(world, "map_team_states"), ints(&[3, 1]));
    assert!(riders(world, truck_1).is_empty());
    assert!(riders(world, truck_2).is_empty());
    let road_2 = Num::int(15);
    let at = |world: &World, unit| {
        let entity = world.entity_of(id(unit)).unwrap();
        world.get::<Position>(entity).unwrap().get().z
    };
    // Out at the center of a free cell by its truck, which stands on the line z = 15 between
    // two (04-capabilities/interaction.md, A rider leaves at a free cell by the container).
    let out = road_2 - Num::HALF;
    assert_eq!([a, b, c].map(|unit| at(world, unit)), [out; 3]);
    until(&mut fixed, 93);
    assert_eq!(field(fixed.game(), "map_team_states"), ints(&[1, 1]));
    until(&mut fixed, 182);
    assert_eq!(
        field(fixed.game(), "map_deliveries"),
        ints(&[truck_1, 0, 2, truck_2, 0, 2])
    );
    until(&mut fixed, 183);
    let world = fixed.game();
    assert_eq!(field(world, "map_deliveries"), ints(&[]));
    assert!(world.entity_of(id(truck_1)).is_some());
    until(&mut fixed, 184);
    let world = fixed.game();
    assert_eq!(world.entity_of(id(truck_1)), None);
    assert_eq!(world.entity_of(id(truck_2)), None);
    // Full's jeep stands at Road_2 with its two inside, as a team that starts full drives in.
    assert_eq!(riders(world, jeep), [d, e]);
    assert_eq!(at(world, jeep), road_2);
    // At the 200th frame Full joins Escort, Hero's: its jeep and the two inside it are Hero's, of
    // its team, the two still riding (campaign.md, A merge gives its units the other team's
    // player).
    let side = |world: &World, unit| world.allegiance_of(id(unit)).unwrap();
    let before = side(world, jeep);
    assert_eq!(before.owner, Some(PlayerSlot::new(1)));
    assert_eq!([d, e].map(|unit| side(world, unit)), [before; 2]);
    until(&mut fixed, 201);
    let world = fixed.game();
    let hero = Allegiance {
        owner: Some(PlayerSlot::new(0)),
        ..before
    };
    assert_ne!(side(world, jeep).team, before.team);
    let hero = Allegiance {
        team: side(world, jeep).team,
        ..hero
    };
    assert_eq!([jeep, d, e].map(|unit| side(world, unit)), [hero; 3]);
    assert_eq!(riders(world, jeep), [d, e]);
}

#[test]
fn a_maps_scripts_turn_hold_and_hand_over_their_units() {
    // Make puts First, a slab of 6 by 2 m turned to 90°, so 2 m along x and 6 m along z, at
    // (10, 5), and Second, turned alike, at (14, 5), 2 m clear of it, where an unturned one, from
    // x = 11, would not stand 1 m clear; Third, at Second's point, takes the room nearest it, 10 m
    // clear of each on the grid of 10: (14, -15), the first by angle of those 20 m off. Tank, held,
    // is ordered to Road_2 and stands. Let go at the timer's end, it walks there, 1/30 m a tick;
    // then Raiders, with a dozer made in that frame, joins Heroes, so each is Hero's, and Tank
    // stops. Its train is held with it, and let go with it, and its riders' side is the left until
    // then and the right from then on (campaign.md, A made unit takes the room nearest its point;
    // campaign.md, A hold is a modifier; campaign.md, A held train is a modifier; campaign.md, A
    // car's side is a modifier; campaign.md, A merge gives its units the other team's player).
    let mut tree = PackageTree::of(TestMode::Skirmish);
    let map = "test/engine/modes/skirmish/map/field/map.toml";
    tree.edit(map, Edit::Set("victory", "\"scripts\""));
    tree.edit(map, Edit::Append(MAP_PLAYERS));
    tree.edit(map, Edit::Append(TANK));
    tree.edit(map, Edit::Append(ROAD));
    let units = "test/engine/modes/skirmish/data/units.toml";
    tree.edit(
        units,
        Edit::Set("units.dozer.stats.move_speed", "{ base = 1 }"),
    );
    tree.edit(units, Edit::Append(SLAB));
    tree.edit(
        "test/engine/modes/skirmish/map/field/data.toml",
        Edit::Create(HOLD),
    );
    let mut fixed = FixedSession::of_map(tree.packages()).start();
    fixed.step();
    let units = MatchUnits::of(fixed.game());
    let slabs: Vec<_> = (units.all())
        .filter(|(_, unit)| unit.contains::<Body>())
        .map(|(id, unit)| {
            let at = units.position(id);
            (at.x, at.z, unit.get::<Facing>().unwrap().degrees())
        })
        .collect();
    let slab = |x, z| (Num::int(x), Num::int(z), Num::int(90));
    assert_eq!(slabs, [slab(10, 5), slab(14, 5), slab(14, -15)]);
    let tank = units.standing_at((0, 0, -10))[0];
    let walked = |fixed: &FixedMatch| MatchUnits::of(fixed.game()).position(tank).z + Num::int(10);
    let goal = |world: &World| {
        let entity = world.entity_of(tank).unwrap();
        world.get::<Destination>(entity).unwrap().get()
    };
    let owner = |world: &World| world.allegiance_of(tank).unwrap().owner;
    let until = |fixed: &mut FixedMatch, tick: u64| {
        while fixed.next_tick() <= Tick::new(tick) {
            fixed.step();
        }
    };
    let tags = |fixed: &FixedMatch| {
        let units = MatchUnits::of(fixed.game());
        let held = units.unit(tank).get::<UnitTags>().unwrap().tags;
        ["train_held", "evac_left", "evac_right"]
            .map(|name| held.contains(units.tag(name).unwrap()))
    };
    until(&mut fixed, 2);
    assert_eq!(walked(&fixed), Num::ZERO);
    assert_eq!(tags(&fixed), [true, true, false]);
    // The frame of tick 3 lets it go, so it walks from tick 4 on; the frame of tick 8 merges, and
    // the stop holds from tick 9 on: 5 ticks.
    until(&mut fixed, 7);
    assert_eq!(owner(fixed.game()), Some(PlayerSlot::new(1)));
    assert_eq!(tags(&fixed), [false, false, true]);
    until(&mut fixed, 8);
    assert_eq!(owner(fixed.game()), Some(PlayerSlot::new(0)));
    let made = MatchUnits::of(fixed.game()).standing_at((0, 0, -15))[0];
    let side = |unit| fixed.game().allegiance_of(unit);
    assert_eq!(side(made), side(tank));
    until(&mut fixed, 12);
    assert_eq!(goal(fixed.game()), None);
    let step = Num::ONE / Num::int(30);
    assert_eq!(walked(&fixed), step * Num::int(5));
}

#[test]
fn a_maps_scripts_give_away_unman_and_unhide_their_teams_and_make_units() {
    // In the first frame the scripts give the set of attack priorities 0 the dozers' 5, the
    // infantry's 3 and the rest's 2, Squad and B the set; give Crew, of B, to Hero, with Hero's
    // team; unman Wrecks, of C, which goes to the neutral team of no player, with the modifier of
    // an unmanned vehicle; bar A from hiding; make an unnamed trooper on Squad at (6, 6), facing
    // 90°, which takes Squad's set; stop the weather; add 2 s, 60 frames, to counter 1; and send
    // Squad, of A at (2, 0), to the dozer nearest A within the area, Far at (0, -6), not Near at
    // (3, 3) nor C at (8, 0), outside it. A frame on, they give Crew the set 3, which no script
    // named, so B takes the mode's default, 255, and Crew's next unit none; let A hide and the weather fall again, make a
    // trooper on Crew at (-6, 6), Hero's as Crew is now, and set Crew apart for Enemy, its units
    // Hero's still on a team of their own (campaign.md, A script's stealth is a modifier;
    // campaign.md, An unmanned team is the neutral team's; campaign.md, A transfer gives the team
    // its player; campaign.md, A team's set of attack priorities is its units').
    const UNITS: &str = r#"
[[units]]
unit_type = "trooper"
team = "player_2"
owner = 1
name = "A"
position = [2, 0]

[[units]]
unit_type = "trooper"
team = "player_2"
owner = 1
name = "B"
position = [4, 0]

[[units]]
unit_type = "dozer"
team = "player_2"
owner = 1
name = "C"
position = [8, 0]

[[units]]
unit_type = "dozer"
team = "player_2"
owner = 1
name = "Far"
position = [0, -6]

[[units]]
unit_type = "dozer"
team = "player_2"
owner = 1
name = "Near"
position = [3, 3]
"#;
    let of = |kind: &str, params: &str| format!("{{ kind = \"{kind}\", params = [{params}] }}");
    let a = "{ name = 0, unit = 0 }";
    let first = [
        of(
            "set_attack_priority_thing",
            "0, { unit_type = \"dozer\" }, 5",
        ),
        of(
            "set_attack_priority_kind_of",
            "0, { tag = \"infantry\" }, 3",
        ),
        of("set_default_attack_priority", "0, 2"),
        of("team_apply_attack_priority_set", "{ team = 0 }, 0"),
        of(
            "named_apply_attack_priority_set",
            "{ name = 1, unit = 1 }, 0",
        ),
        of("team_transfer_to_player", "{ team = 1 }, { player = 0 }"),
        of("team_set_unmanned_status", "{ team = 2 }"),
        of("named_set_stealth_enabled", &format!("{a}, false")),
        of(
            "create_object",
            "{ unit_type = \"trooper\" }, { team = 0 }, { point = [\"6\", \"6\"] }, \"90\"",
        ),
        of("show_weather", "false"),
        of("add_to_msec_timer", "60, 1"),
        of(
            "team_move_towards_nearest_object_type",
            "{ team = 0 }, { unit_type = \"dozer\" }, { area = 0 }",
        ),
        of("set_timer", "0, 1"),
    ];
    let second = [
        of("team_apply_attack_priority_set", "{ team = 1 }, 3"),
        of("named_set_stealth_enabled", &format!("{a}, true")),
        of("show_weather", "true"),
        of(
            "create_object",
            "{ unit_type = \"trooper\" }, { team = 1 }, { point = [\"-6\", \"6\"] }, \"0\"",
        ),
        of(
            "player_set_override_relation_to_team",
            "{ player = 1 }, { team = 1 }, 1",
        ),
    ];
    let mut scripts = "counters = 2\nflags = 0\nnames = 5\nsounds = []\ngroups = []\n\
                       regards = [[2, 0], [0, 2]]\nteams = [\
                       { name = \"Squad\", team = \"player_2\", player = 1, units = [0] }, \
                       { name = \"Crew\", team = \"player_2\", player = 1, units = [1] }, \
                       { name = \"Wrecks\", team = \"player_2\", player = 1, units = [2] }]\n"
        .to_owned();
    scripts.push_str(&script(
        true,
        "{ kind = \"condition_true\" }",
        &first.join(", "),
    ));
    let expired = of("timer_expired", "0");
    scripts.push_str(&script(true, &expired, &second.join(", ")));
    let mut tree = PackageTree::of(TestMode::Skirmish);
    let map = "test/engine/modes/skirmish/map/field/map.toml";
    tree.edit(map, Edit::Set("victory", "\"scripts\""));
    for added in [MAP_PLAYERS, UNITS, AREA] {
        tree.edit(map, Edit::Append(added));
    }
    let units = "test/engine/modes/skirmish/data/units.toml";
    tree.edit(units, Edit::Append(GARRISONS));
    let mode = "test/engine/modes/skirmish/data/mode.toml";
    tree.edit(mode, Edit::Append(ENTRY));
    tree.edit(
        "test/engine/modes/skirmish/map/field/data.toml",
        Edit::Create(&scripts),
    );
    let packages = tree.packages();
    let mut fixed = FixedSession::of_map(tree.packages()).start();
    let [a, b, c] = ["A", "B", "C"].map(|name| fixed.game().map_unit_named(name).unwrap());
    let tagged = |fixed: &FixedMatch, unit, tag| {
        let units = MatchUnits::of(fixed.game());
        let held = units.unit(unit).get::<UnitTags>().unwrap().tags;
        held.contains(units.tag(tag).unwrap())
    };
    let weather_hidden = |fixed: &FixedMatch| {
        let world = fixed.game();
        let stage = world.get::<MatchStage>(world.match_entity().unwrap());
        stage.is_some_and(|stage| stage.weather_hidden)
    };
    fixed.step();
    let world = fixed.game();
    let hero = PlayerSlot::new(0);
    let names = world.resource::<MatchNames>();
    let team = |name: &str| names.named::<Team>(name).unwrap();
    let crew = Allegiance {
        team: team("player_1"),
        owner: Some(hero),
    };
    assert_eq!(world.allegiance_of(b), Some(crew));
    let wrecks = Allegiance {
        team: team("neutral"),
        owner: None,
    };
    assert_eq!(world.allegiance_of(c), Some(wrecks));
    assert!(tagged(&fixed, c, "unmanned"));
    assert!(tagged(&fixed, a, "script_unstealthed"));
    assert!(weather_hidden(&fixed));
    let units = MatchUnits::of(world);
    let made = units.standing_at((6, 0, 6));
    assert_eq!(made.len(), 1);
    let facing = units.unit(made[0]).get::<Facing>().unwrap().degrees();
    assert_eq!(facing, Num::int(90));
    let enemy = world.allegiance_of(made[0]).unwrap().owner;
    assert_eq!(enemy, Some(PlayerSlot::new(1)));
    let names = packages.data().state.keys();
    let at = (names.into_iter()).position(|field| field.as_str() == "map_counters");
    let StateValue::IntList(counters) = &world.mode_state()[at.unwrap()] else {
        panic!("the counters are a list");
    };
    assert_eq!(counters[1], 60);
    let set = PrioritySetId::from_int(0).unwrap();
    assert_eq!(
        priorities(world, [a, made[0], b, c]),
        [Some(set), Some(set), Some(set), None]
    );
    let sets = world.resource::<PrioritySets>().get(set);
    let of = |name| sets.of(Units::type_named(world, name).unwrap());
    assert_eq!([of("dozer"), of("trooper"), of("bunker")], [5, 3, 2]);
    // The move, ordered in the first frame, holds from the next tick on.
    fixed.step();
    let world = fixed.game();
    let goal = world.get::<Destination>(world.entity_of(a).unwrap());
    assert_eq!(
        goal.unwrap().get().map(|at| (at.x, at.z)),
        Some((Num::ZERO, Num::int(-6)))
    );
    assert!(!weather_hidden(&fixed));
    assert!(!tagged(&fixed, a, "script_unstealthed"));
    let made = MatchUnits::of(world).standing_at((-6, 0, 6))[0];
    let apart = world.allegiance_of(b).unwrap();
    assert_eq!(apart.owner, Some(hero));
    assert_ne!(apart.team, crew.team);
    assert_eq!(world.allegiance_of(made), Some(apart));
    assert_eq!(
        priorities(world, [b, made]),
        [PrioritySetId::from_int(255), None]
    );
}

/// The id of the set of target priorities each of `units` ranks by, none for a unit of none.
fn priorities<const N: usize>(world: &World, units: [StableId; N]) -> [Option<PrioritySetId>; N] {
    units.map(|unit| {
        let held = world.get::<TargetPriorities>(world.entity_of(unit).unwrap());
        held.map(|held| held.0)
    })
}

#[test]
fn a_players_own_team_holds_its_units_of_no_other() {
    // Enemy's own team lists no unit of the map's: it holds Tank, at z = -10, which no team lists,
    // and the truck and the trooper the truck starts with, so it stands in the area about the
    // truck, where nothing else of Enemy's does; the dozer of Raiders, at z = 10, is not its.
    // Seeing the truck there, the first frame hands Enemy's own team over to Heroes: Tank, the
    // truck and its rider are Hero's, and Raiders' dozer stays Enemy's (campaign.md, A player's
    // own team is its units of no other).
    let mut tree = PackageTree::of(TestMode::Skirmish);
    let map = "test/engine/modes/skirmish/map/field/map.toml";
    tree.edit(map, Edit::Set("victory", "\"scripts\""));
    tree.edit(map, Edit::Append(MAP_PLAYERS));
    tree.edit(map, Edit::Append(TANK));
    tree.edit(map, Edit::Append(OWN_UNITS));
    tree.edit(map, Edit::Append(AREA));
    let units = "test/engine/modes/skirmish/data/units.toml";
    tree.edit(units, Edit::Append(TRANSPORTS));
    tree.edit(
        units,
        Edit::Set(
            "units.truck.enter.payload",
            "[{ unit = \"trooper\", count = 1 }]",
        ),
    );
    tree.edit(
        "test/engine/modes/skirmish/manifest.toml",
        Edit::Replace("max_move_speed = \"1.0\"", "max_move_speed = \"10.0\""),
    );
    tree.edit(
        "test/engine/modes/skirmish/data/mode.toml",
        Edit::Append(ENTRY),
    );
    let hand_over = script(
        true,
        "{ kind = \"team_inside_area_partially\", params = [{ team = 0 }, { area = 0 }, 1] }",
        "{ kind = \"team_merge_into_team\", params = [{ team = 0 }, { team = 2 }] }",
    );
    let data = [OWN_TEAMS, &hand_over].concat();
    tree.edit(
        "test/engine/modes/skirmish/map/field/data.toml",
        Edit::Create(&data),
    );
    let mut fixed = FixedSession::of_map(tree.packages()).start();
    let world = fixed.game();
    let [tank, raider, truck] = ["Tank", "Raider", "Truck"].map(|name| {
        let unit = world.map_unit_named(name);
        unit.unwrap()
    });
    let riders = world.part::<Riders>(truck);
    let riders: Vec<StableId> = riders.iter().map(|rider| rider.id).collect();
    let [rider] = riders[..] else {
        panic!("the truck starts with one trooper: {riders:?}");
    };
    let owners = |fixed: &FixedMatch| {
        [tank, raider, truck, rider].map(|unit| {
            let side = fixed.game().allegiance_of(unit).unwrap();
            side.owner.unwrap().get()
        })
    };
    assert_eq!(owners(&fixed), [1; 4]);
    fixed.step();
    assert_eq!(owners(&fixed), [0, 1, 0, 0]);
}

/// Enemy's dozer Raider and its truck, the map's units 1 and 2.
const OWN_UNITS: &str = r#"
[[units]]
unit_type = "dozer"
team = "player_2"
owner = 1
name = "Raider"
position = [0, 10]

[[units]]
unit_type = "truck"
team = "player_2"
owner = 1
name = "Truck"
position = [0, -6]
"#;

/// The teams of `a_players_own_team_holds_its_units_of_no_other`: Enemy's own, Raiders, of Raider,
/// which its scripts name nowhere, and Heroes, Hero's.
const OWN_TEAMS: &str = r#"
counters = 0
flags = 0
names = 0
sounds = []
groups = []
teams = [
    { name = "teamEnemy", team = "player_2", player = 1, units = [], kept = true },
    { name = "Raiders", team = "player_2", player = 1, units = [1] },
    { name = "Heroes", team = "player_1", player = 0, units = [] },
]
"#;

#[test]
fn a_maps_units_hold_what_their_params_and_its_scripts_flags_give_them() {
    // Tank, a dozer of 5 life, starts switched off, a target of plain clicks, at half its life and
    // a level up; First, with no params but the 3 life its own most health adds, as its type makes
    // it but of 8 life, and a quarter of that 8, 2, its share taken of the new most a tick on
    // (campaign.md, A map's object holds its own most health), and a sight of 7 m and a watch of
    // 4 m (campaign.md, A map's object sees by its own range), where Tank watches as far as its
    // type sees, 6 m, its type naming no watch of its own (04-capabilities/vision.md, A unit
    // watches to its own range). A frame on, the map's script switches
    // Tank on, makes it and First, its team, take no damage, and leaves a flag the mode gives
    // nothing for; one more, First is out of the selection and takes damage again. Each of these
    // frames kills First while it takes none, in vain; the next, it dies (campaign.md, A panel flag
    // is a modifier; campaign.md, A placed unit's state is its params).
    const PARAMS: &str = "params = { modifiers = [\"script_disabled\", \"targetable\"], \
                          life = \"0.5\", track = \"veterancy\", levels = 1 }\n";
    let flag = |modifier: &str, when| format!("{{ modifier = \"{modifier}\", when = {when} }}");
    let flagged = |of: &str, named: &str, flag: &str, value: bool| {
        format!(
            "{{ kind = \"{of}_affect_object_panel_flags\", params = [{named}, {flag}, {value}] }}"
        )
    };
    let [tank, first] = ["{ name = 0, unit = 0 }", "{ name = 1, unit = 1 }"];
    let indestructible = flag("indestructible", true);
    let timer = |timer| format!("{{ kind = \"set_timer\", params = [{timer}, 1] }}");
    let expired = |timer| format!("{{ kind = \"timer_expired\", params = [{timer}] }}");
    let kill = format!("{{ kind = \"named_kill\", params = [{first}] }}");
    let make = [
        flagged("unit", tank, &flag("script_disabled", false), true),
        flagged("team", "{ team = 0 }", &indestructible, true),
        flagged("unit", tank, "{ lost = \"AI Recruitable\" }", false),
        kill.clone(),
        timer(1),
    ];
    let later = [
        flagged("unit", first, &flag("unselectable", false), false),
        kill.clone(),
        flagged("unit", first, &indestructible, false),
        timer(2),
    ];
    let mut scripts = "counters = 3\nflags = 0\nnames = 2\nsounds = []\ngroups = []\nteams = [{ \
                       name = \"Raiders\", team = \"player_2\", player = 1, units = [0, 1] }]\n"
        .to_owned();
    // Each script of a timer sleeps, as the import marks it: until its timer expires, or a script
    // sets a timer.
    let sleeping =
        |script: String| script.replace("delay_frames = 0\n", "delay_frames = 0\nsleeps = true\n");
    scripts.push_str(&script(true, "{ kind = \"condition_true\" }", &timer(0)));
    scripts.push_str(&sleeping(script(true, &expired(0), &make.join(", "))));
    scripts.push_str(&sleeping(script(true, &expired(1), &later.join(", "))));
    scripts.push_str(&sleeping(script(true, &expired(2), &kill)));
    let mut tree = PackageTree::of(TestMode::Skirmish);
    let map = "test/engine/modes/skirmish/map/field/map.toml";
    tree.edit(map, Edit::Set("victory", "\"scripts\""));
    let first = TANK
        .replace("Tank", "First")
        .replace("[0, -10]", "[10, -10]")
        + "params = { life_gain = \"3\", life = \"0.25\", sight = \"7\", watch = \"4\" }\n";
    for added in [MAP_PLAYERS, TANK, PARAMS, &first] {
        tree.edit(map, Edit::Append(added));
    }
    tree.edit(
        "test/engine/modes/skirmish/data/units.toml",
        Edit::Set("units.dozer.tracks", "[\"veterancy\"]"),
    );
    tree.edit(
        "test/engine/modes/skirmish/data/units.toml",
        Edit::Set("units.dozer.vision", "{ sight_range = \"6\" }"),
    );
    tree.edit(
        "test/engine/modes/skirmish/data/mode.toml",
        Edit::Append("\n[tracks.veterancy]\nlevels = [100]\n"),
    );
    tree.edit(
        "test/engine/modes/skirmish/map/field/data.toml",
        Edit::Create(&scripts),
    );
    let mut fixed = FixedSession::of_map(tree.packages()).start();
    let units = MatchUnits::of(fixed.game());
    let [tank, first] = [0, 10].map(|x| units.standing_at((x, 0, -10))[0]);
    let held = |fixed: &FixedMatch, unit| {
        let units = MatchUnits::of(fixed.game());
        let tags = units.unit(unit).get::<UnitTags>().unwrap().tags;
        let named = ["disabled", "targetable", "indestructible", "unselectable"];
        named.map(|tag| tags.contains(units.tag(tag).unwrap()))
    };
    let life = |fixed: &FixedMatch, unit| {
        let entity = fixed.game().entity_of(unit).unwrap();
        PoolMeters::of(fixed.game(), entity).current(PoolId::new(0).unwrap())
    };
    let levels = |fixed: &FixedMatch, unit| {
        let experience = fixed.game().part::<Experience>(unit);
        experience
            .iter()
            .map(|held| held.level.get())
            .collect::<Vec<_>>()
    };
    fixed.step();
    assert_eq!(held(&fixed, tank), [true, true, false, false]);
    assert_eq!(held(&fixed, first), [false; 4]);
    assert_eq!(life(&fixed, tank), Some(Num::int(5) / Num::int(2)));
    assert_eq!(life(&fixed, first), Some(Num::int(2)));
    let sight = |fixed: &FixedMatch, unit| {
        fixed
            .game()
            .try_part::<Sight>(unit)
            .map(|sight| sight.range())
    };
    assert_eq!(sight(&fixed, first), Some(Num::int(7)));
    let watch = |fixed: &FixedMatch, unit| {
        fixed
            .game()
            .try_part::<Watch>(unit)
            .map(|watch| watch.range())
    };
    assert_eq!(watch(&fixed, first), Some(Num::int(4)));
    assert_eq!(sight(&fixed, tank), Some(Num::int(6)));
    assert_eq!(watch(&fixed, tank), Some(Num::int(6)));
    assert_eq!([tank, first].map(|unit| levels(&fixed, unit)), [[2], [1]]);
    fixed.step();
    assert_eq!(held(&fixed, tank), [false, true, true, false]);
    assert_eq!(held(&fixed, first), [false, false, true, false]);
    fixed.step();
    assert_eq!(held(&fixed, tank), [false, true, true, false]);
    assert_eq!(held(&fixed, first), [false, false, false, true]);
    assert_eq!(life(&fixed, first), Some(Num::int(2)));
    fixed.step();
    assert_eq!(life(&fixed, first), Some(Num::ZERO));
}

#[test]
fn a_maps_scripts_know_who_stands_in_who_comes_into_and_who_leaves_an_area() {
    // Trooper rides Truck, 1 m beside it, which the timer's end sends along z from -10 to 15,
    // 1/3 m a tick: of the area from -7.5 to -4.5 it stands in 9 frames, the 8th to the 16th of its
    // way, 2.67 to 5.33 m on. Stay, a dozer of Raiders with Trooper, stands at (15, -15). So of the
    // frames `all` the scripts run, each condition holds in those said beside it: a rider counts
    // where its truck stands for itself and for its team, and not among its player's units, which
    // are Truck alone there. The list is filled in the first frame Truck stands in the area, after
    // its count, and emptied of Truck's type in the third, ahead of it, so it counts one in the second.
    let trooper = "{ name = 0, unit = 1 }";
    let raiders = "{ team = 0 }";
    let enemy = "{ player = 1 }";
    let area = "{ area = 0 }";
    let more = "\">\", 0";
    let conditions: [(&str, String, Frames); 22] = [
        (
            "named_inside_area",
            format!("{trooper}, {area}"),
            Frames::Of(9),
        ),
        (
            "named_outside_area",
            format!("{trooper}, {area}"),
            Frames::But(9),
        ),
        (
            "named_entered_area",
            format!("{trooper}, {area}"),
            Frames::Of(1),
        ),
        (
            "named_exited_area",
            format!("{trooper}, {area}"),
            Frames::Of(1),
        ),
        (
            "team_inside_area_partially",
            format!("{raiders}, {area}, 3"),
            Frames::Of(9),
        ),
        (
            "team_inside_area_partially",
            format!("{raiders}, {area}, 2"),
            Frames::Of(0),
        ),
        (
            "team_inside_area_entirely",
            format!("{raiders}, {area}, 1"),
            Frames::Of(0),
        ),
        (
            "team_inside_area_entirely",
            format!("{{ team = 1 }}, {area}, 1"),
            Frames::Of(9),
        ),
        (
            "team_outside_area_entirely",
            format!("{raiders}, {area}, 1"),
            Frames::But(9),
        ),
        (
            "team_entered_area_partially",
            format!("{raiders}, {area}, 1"),
            Frames::Of(1),
        ),
        (
            "team_entered_area_entirely",
            format!("{raiders}, {area}, 1"),
            Frames::Of(0),
        ),
        (
            "team_entered_area_entirely",
            format!("{{ team = 1 }}, {area}, 1"),
            Frames::Of(1),
        ),
        (
            "team_exited_area_partially",
            format!("{raiders}, {area}, 1"),
            Frames::Of(1),
        ),
        (
            "player_has_comparison_unit_type_in_trigger_area",
            format!("{enemy}, {more}, {{ unit_type = \"truck\" }}, {area}"),
            Frames::Of(9),
        ),
        (
            "player_has_comparison_unit_type_in_trigger_area",
            format!("{enemy}, {more}, {{ unit_type = \"trooper\" }}, {area}"),
            Frames::Of(0),
        ),
        (
            "player_has_comparison_unit_type_in_trigger_area",
            format!("{enemy}, {more}, {{ list = 0 }}, {area}"),
            Frames::Of(1),
        ),
        (
            "player_has_comparison_unit_kind_in_trigger_area",
            format!("{enemy}, \"==\", 0, {{ tag = \"vehicle\" }}, {area}"),
            Frames::But(9),
        ),
        (
            "skirmish_player_has_units_in_area",
            format!("{enemy}, {area}"),
            Frames::Of(9),
        ),
        (
            "skirmish_player_is_outside_area",
            format!("{enemy}, {area}"),
            Frames::But(9),
        ),
        (
            "skirmish_player_is_outside_area",
            format!("{{ player = 0 }}, {area}"),
            Frames::But(0),
        ),
        (
            "skirmish_value_in_area",
            format!("{enemy}, \"==\", 70, {area}"),
            Frames::Of(9),
        ),
        (
            "named_outside_area",
            format!("{trooper}, {{ lost = \"Nowhere\" }}"),
            Frames::But(0),
        ),
    ];
    let all = 100;
    let counts = conditions.len();
    let mut scripts = format!(
        "counters = {}\nflags = 0\nnames = 2\n{AREA_TEAMS}",
        counts + 2
    );
    scripts.push_str(&script(
        true,
        "{ kind = \"timer_expired\", params = [0] }",
        "{ kind = \"move_named_unit_to\", params = [{ name = 1, unit = 0 }, { waypoint = 1 }] }",
    ));
    let inside = "named_inside_area\", params = [{ name = 1, unit = 0 }, { area = 0 }] }";
    scripts.push_str(&script(
        true,
        "{ kind = \"counter\", params = [1, \">=\", 2] }",
        "{ kind = \"objectlist_removeobjecttype\", params = [{ member = 1 }] }",
    ));
    for (at, (kind, params, _)) in conditions.iter().enumerate() {
        scripts.push_str(&script(
            false,
            &format!("{{ kind = \"{kind}\", params = [{params}] }}"),
            &format!(
                "{{ kind = \"increment_counter\", params = [1, {}] }}",
                at + 2
            ),
        ));
    }
    scripts.push_str(&script(
        false,
        &format!("{{ kind = \"{inside}"),
        "{ kind = \"increment_counter\", params = [1, 1] }",
    ));
    scripts.push_str(&script(
        true,
        &format!("{{ kind = \"{inside}"),
        "{ kind = \"objectlist_addobjecttype\", params = [{ member = 1 }] }",
    ));
    let start = "{ kind = \"condition_true\" }";
    let enter = "{ kind = \"named_enter_named\", params = [{ name = 0, unit = 1 }, \
                 { name = 1, unit = 0 }] }, { kind = \"set_timer\", params = [0, 30] }";
    scripts.push_str(&script(true, start, enter));
    let mut tree = PackageTree::of(TestMode::Skirmish);
    let map = "test/engine/modes/skirmish/map/field/map.toml";
    tree.edit(map, Edit::Set("victory", "\"scripts\""));
    for added in [MAP_PLAYERS, ROAD, AREA, AREA_UNITS] {
        tree.edit(map, Edit::Append(added));
    }
    tree.edit(
        "test/engine/modes/skirmish/data/units.toml",
        Edit::Append(TRANSPORTS),
    );
    let mode = "test/engine/modes/skirmish/data/mode.toml";
    tree.edit(mode, Edit::Append(TRAIN_TRUCK));
    tree.edit(mode, Edit::Append(ENTRY));
    let manifest = "test/engine/modes/skirmish/manifest.toml";
    tree.edit(
        manifest,
        Edit::Replace("max_move_speed = \"1.0\"", "max_move_speed = \"10.0\""),
    );
    tree.edit(mode, Edit::Set("resources", "[\"money\"]"));
    tree.edit(
        "test/engine/modes/skirmish/map/field/data.toml",
        Edit::Create(&scripts),
    );
    let packages = tree.packages();
    let mut fixed = FixedSession::of_map(tree.packages()).start();
    for _ in 0..all {
        fixed.step();
    }
    let state = fixed.game().mode_state();
    let field = |name: &str| {
        let names = packages.data().state.keys();
        let at = names.into_iter().position(|field| field.as_str() == name);
        &state[at.unwrap()]
    };
    assert_eq!(field("map_frame"), &StateValue::Int(all));
    let StateValue::IntList(counters) = field("map_counters") else {
        panic!("the counters are whole numbers");
    };
    for ((kind, params, frames), &counted) in conditions.iter().zip(&counters[2..]) {
        let held = match frames {
            Frames::Of(held) => *held,
            Frames::But(rest) => all - rest,
        };
        assert_eq!(counted, held, "{kind} of {params}");
    }
    assert_eq!(field("map_listed"), &StateValue::BoolList(vec![false; 2]));
}

#[test]
fn a_maps_scripts_send_a_team_against_an_area_and_know_whom_it_sees_and_strikes() {
    // Gunner, Hero's, 3 m short of the area along z, attacks it: it strikes Tank, 5 of life, in it
    // for 5, and no other, as Far, 4 m past it, stands in its sight and out of the area. Before, it
    // sees Tank 7 m off, within its 8, and not Far, 12 m off. Enemy is attacked by Hero and Hero by
    // no one; Raiders, of Tank alone, falls, and Rear, of Far, stands, as Empty, of none, neither
    // falls nor holds a unit.
    let gunner = "{ name = 0, unit = 0 }";
    let tank = "{ name = 1, unit = 1 }";
    let far = "{ name = 2, unit = 2 }";
    let enemy = "{ player = 1 }";
    let hero = "{ player = 0 }";
    let gunner_type = "{ unit_type = \"gunner\" }";
    let attacked = "skirmish_player_has_been_attacked_by_player";
    let conditions: [(&str, String, bool); 21] = [
        (attacked, format!("{enemy}, {hero}"), true),
        (attacked, format!("{hero}, {enemy}"), false),
        (attacked, format!("{enemy}, {{ lost = \"Nobody\" }}"), false),
        ("team_destroyed", "{ team = 1 }".to_owned(), true),
        ("team_destroyed", "{ team = 2 }".to_owned(), false),
        ("team_destroyed", "{ team = 3 }".to_owned(), false),
        ("team_has_units", "{ team = 3 }".to_owned(), false),
        ("named_discovered", format!("{tank}, {hero}"), true),
        ("named_discovered", format!("{far}, {hero}"), false),
        ("named_discovered", format!("{gunner}, {hero}"), true),
        ("team_discovered", format!("{{ team = 1 }}, {hero}"), true),
        (
            "type_sighted",
            format!("{gunner}, {{ unit_type = \"dozer\" }}, {enemy}"),
            true,
        ),
        (
            "type_sighted",
            format!("{gunner}, {gunner_type}, {enemy}"),
            false,
        ),
        (
            "type_sighted",
            format!("{far}, {gunner_type}, {hero}"),
            false,
        ),
        ("enemy_sighted", format!("{gunner}, 0, {enemy}"), true),
        ("enemy_sighted", format!("{gunner}, 1, {enemy}"), false),
        ("enemy_sighted", format!("{gunner}, 2, {hero}"), true),
        (
            "named_attacked_by_objecttype",
            format!("{tank}, {gunner_type}"),
            true,
        ),
        (
            "team_attacked_by_objecttype",
            format!("{{ team = 1 }}, {gunner_type}"),
            true,
        ),
        (
            "team_attacked_by_player",
            format!("{{ team = 1 }}, {hero}"),
            true,
        ),
        (
            "team_attacked_by_player",
            format!("{{ team = 0 }}, {enemy}"),
            false,
        ),
    ];
    let counts = conditions.len();
    let mut scripts = format!("counters = {counts}\nflags = 0\nnames = 3\n{ATTACK_TEAMS}");
    for (at, (kind, params, _)) in conditions.iter().enumerate() {
        scripts.push_str(&script(
            true,
            &format!("{{ kind = \"{kind}\", params = [{params}] }}"),
            &format!("{{ kind = \"set_counter\", params = [{at}, 1] }}"),
        ));
    }
    scripts.push_str(&script(
        true,
        "{ kind = \"condition_true\" }",
        "{ kind = \"team_attack_area\", params = [{ team = 0 }, { area = 0 }] }",
    ));
    let mut tree = PackageTree::of(TestMode::Skirmish);
    let map = "test/engine/modes/skirmish/map/field/map.toml";
    tree.edit(map, Edit::Set("victory", "\"scripts\""));
    for added in [MAP_PLAYERS, AREA, ATTACK_UNITS] {
        tree.edit(map, Edit::Append(added));
    }
    let units = "test/engine/modes/skirmish/data/units.toml";
    tree.edit(units, Edit::Append(GUNNER));
    tree.edit(units, Edit::Set("units.dozer.stats.life", "{ base = 10 }"));
    let mode = "test/engine/modes/skirmish/data/mode.toml";
    tree.edit(mode, Edit::Append(GUN));
    tree.edit(
        "test/engine/modes/skirmish/map/field/data.toml",
        Edit::Create(&scripts),
    );
    let packages = tree.packages();
    let mut fixed = FixedSession::of_map(tree.packages()).start();
    fixed.step();
    let units = MatchUnits::of(fixed.game());
    let [tank, far] = [-6, 1].map(|z| units.standing_at((0, 0, z))[0]);
    for _ in 1..300 {
        fixed.step();
    }
    let units = MatchUnits::of(fixed.game());
    assert!(units.all().all(|(id, _)| id != tank));
    assert!(units.all().any(|(id, _)| id == far));
    let state = fixed.game().mode_state();
    let names = packages.data().state.keys();
    let at = names
        .into_iter()
        .position(|field| field.as_str() == "map_counters");
    let StateValue::IntList(counters) = &state[at.unwrap()] else {
        panic!("the counters are whole numbers");
    };
    for ((kind, params, holds), &counted) in conditions.iter().zip(counters) {
        assert_eq!(counted, i64::from(*holds), "{kind} of {params}");
    }
}

#[test]
fn a_maps_scripts_move_the_camera_and_know_when_it_arrives() {
    // Scene, one shot, moves the camera over a second, 30 frames, its height with it, to a waypoint
    // the map lacks not at all, and turns it toward Tank over 200 ms, 6 frames, and 3 more on it.
    // Arrived counts the frames no change runs in; Follow, 35 frames on, follows Tank, no unit of
    // a name of none, then no more.
    let tank = "{ name = 0, unit = 0 }";
    let scene = format!(
        r#"{{ kind = "camera", params = [{{ at = [3, 4], yaw = "0.5", height = 40, ms = 1000, ease_in_ms = 100, ease_out_ms = 200 }}] }},
        {{ kind = "camera", params = [{{ lost = "Nowhere" }}] }},
        {{ kind = "camera", params = [{{ tilt = "0.5", ms = 0 }}] }},
        {{ kind = "camera_look_toward_object", params = [{tank}, {{ ms = 200, hold_ms = 100 }}] }},
        {{ kind = "camera_look_toward_object", params = [{{ name = 1 }}, {{ ms = 200 }}] }},
        {{ kind = "set_timer", params = [1, 35] }}"#
    );
    let follow = format!(
        r#"{{ kind = "camera_follow_named", params = [{tank}, true] }},
        {{ kind = "camera_follow_named", params = [{{ name = 1 }}, true] }},
        {{ kind = "camera_stop_follow" }},
        {{ kind = "camera", params = [{{ toward = [5, 6], ms = 0 }}] }},
        {{ kind = "camera", params = [{{ turn = -90, ms = 0 }}] }}"#
    );
    let mut scripts = format!("counters = 2\nflags = 0\nnames = 2\n{CAMERA}");
    scripts.push_str(&script(true, "{ kind = \"condition_true\" }", &scene));
    scripts.push_str(&script(
        false,
        "{ kind = \"camera_movement_finished\" }",
        "{ kind = \"increment_counter\", params = [1, 0] }",
    ));
    let expired = "{ kind = \"timer_expired\", params = [1] }";
    scripts.push_str(&script(true, expired, &follow));
    let mut tree = PackageTree::of(TestMode::Skirmish);
    let map = "test/engine/modes/skirmish/map/field/map.toml";
    tree.edit(map, Edit::Set("victory", "\"scripts\""));
    for added in [MAP_PLAYERS, TANK] {
        tree.edit(map, Edit::Append(added));
    }
    tree.edit(
        "test/engine/modes/skirmish/map/field/data.toml",
        Edit::Create(&scripts),
    );
    let packages = tree.packages();
    let mut fixed = FixedSession::of_map(tree.packages()).start();
    for _ in 0..40 {
        fixed.step();
    }
    let world = fixed.game();
    let camera = world.get::<MatchCamera>(world.match_entity().unwrap());
    let given = camera.unwrap().log().since(0);
    let given: Vec<_> = given.map(|given| (given.tick.get(), given.value)).collect();
    let spot = |x, z| CameraSpot::Point(Vec3::new(Num::int(x), Num::ZERO, Num::int(z)));
    let tank = world.map_unit_named("Tank").unwrap();
    let span = |lasts, ease_in, ease_out| {
        let [lasts, ease_in, ease_out] = [lasts, ease_in, ease_out].map(Ticks::new);
        CameraSpan {
            lasts,
            ease_in,
            ease_out,
        }
    };
    let none = CameraChange {
        place: None,
        facing: None,
        height: None,
        tilt: None,
        span: span(0, 0, 0),
    };
    let start = given[0].0;
    let at = |at: CameraSpot| Some(CameraPlace::Spot(at));
    let toward = |spot, hold| {
        Some(CameraFacing::Toward {
            spot,
            hold: Ticks::new(hold),
        })
    };
    // 100 ms are 3 ticks, and 200 are 6. The frame of the timer is 34 after the first, as a timer
    // of 35 ends in the frame it comes to 0 in, the last one later.
    assert_eq!(
        given,
        [
            (
                start,
                CameraChange {
                    place: at(spot(1, 2)),
                    ..none
                }
            ),
            (
                start + 1,
                CameraChange {
                    place: at(spot(3, 4)),
                    facing: Some(CameraFacing::Yaw(Num::HALF)),
                    height: Some(Num::int(40)),
                    span: span(30, 3, 6),
                    ..none
                }
            ),
            (
                start + 1,
                CameraChange {
                    tilt: Some(Num::HALF),
                    ..none
                }
            ),
            (
                start + 1,
                CameraChange {
                    facing: toward(CameraSpot::Unit(tank), 3),
                    span: span(6, 0, 0),
                    ..none
                }
            ),
            (
                start + 36,
                CameraChange {
                    place: at(CameraSpot::Unit(tank)),
                    ..none
                }
            ),
            (start + 36, CameraChange::STAND),
            (
                start + 36,
                CameraChange {
                    facing: toward(spot(5, 6), 0),
                    ..none
                }
            ),
            (
                start + 36,
                CameraChange {
                    facing: Some(CameraFacing::Turn(Num::int(-90))),
                    ..none
                }
            ),
        ]
    );
    // The turn runs 9 frames and the height 30: of frames 0 to 39, the last 10 find it arrived,
    // but the one after the instant changes, which end the next frame.
    let state = fixed.game().mode_state();
    let names = packages.data().state.keys();
    let counters = (names.into_iter()).position(|field| field.as_str() == "map_counters");
    let StateValue::IntList(counters) = &state[counters.unwrap()] else {
        panic!("the counters are whole numbers");
    };
    assert_eq!(counters[0], 10);
}

#[test]
fn a_maps_scripts_take_the_screen_and_freeze_time() {
    // Scene, in the first frame, takes the screen, makes a dozer of Raiders at Road_1, freezes time
    // and orders Tank to Road_2; Order, a frame on, orders the dozer there too, made and held
    // then. Back, 3 frames on, gives each back, so both walk from tick 4 on, 1/30 m a tick
    // (campaign.md, A frozen time holds every unit).
    let tank = "{ name = 0, unit = 0 }";
    let call =
        |(kind, params): (&str, &str)| format!("{{ kind = \"{kind}\", params = [{params}] }},");
    let scene: String = [
        ("camera_letterbox_begin", ""),
        ("camera_bw_mode_begin", "100"),
        ("disable_input", ""),
        ("options_set_drawicon_ui_mode", "false"),
        ("draw_skybox_begin", ""),
        ("freeze_time", ""),
        ("freeze_time", ""),
        (
            "create_unnamed_on_team_at_waypoint",
            "{ unit_type = \"dozer\" }, { team = 0 }, { waypoint = 0 }",
        ),
        ("move_named_unit_to", &format!("{tank}, {{ waypoint = 1 }}")),
        ("set_timer", "0, 1"),
        ("set_timer", "1, 3"),
    ]
    .into_iter()
    .map(call)
    .collect();
    let order = call(("move_team_to", "{ team = 0 }, { waypoint = 1 }"));
    let back: String = [
        ("camera_letterbox_end", ""),
        ("camera_bw_mode_end", "0"),
        ("enable_input", ""),
        ("options_set_drawicon_ui_mode", "true"),
        ("draw_skybox_end", ""),
        ("unfreeze_time", ""),
    ]
    .into_iter()
    .map(call)
    .collect();
    let raiders = r#"teams = [{ name = "Raiders", team = "player_2", player = 1, units = [] }]"#;
    let mut scripts = format!("counters = 2\nflags = 0\nnames = 1\n{raiders}{CAMERA}");
    for (condition, actions) in [
        ("{ kind = \"condition_true\" }", &scene),
        ("{ kind = \"timer_expired\", params = [0] }", &order),
        ("{ kind = \"timer_expired\", params = [1] }", &back),
    ] {
        scripts.push_str(&script(true, condition, actions));
    }
    let mut tree = PackageTree::of(TestMode::Skirmish);
    let map = "test/engine/modes/skirmish/map/field/map.toml";
    tree.edit(map, Edit::Set("victory", "\"scripts\""));
    for added in [MAP_PLAYERS, TANK, ROAD] {
        tree.edit(map, Edit::Append(added));
    }
    tree.edit(
        "test/engine/modes/skirmish/data/units.toml",
        Edit::Set("units.dozer.stats.move_speed", "{ base = 1 }"),
    );
    tree.edit(
        "test/engine/modes/skirmish/map/field/data.toml",
        Edit::Create(&scripts),
    );
    let mut fixed = FixedSession::of_map(tree.packages()).start();
    let stage = |fixed: &FixedMatch| {
        let world = fixed.game();
        *world
            .get::<MatchStage>(world.match_entity().unwrap())
            .unwrap()
    };
    // A map of players hides its sky from its start.
    let hidden = MatchStage {
        sky_hidden: true,
        border_lit: false,
        ..MatchStage::default()
    };
    assert_eq!(stage(&fixed), hidden);
    fixed.step();
    let units = MatchUnits::of(fixed.game());
    let walkers = [-10, -15].map(|z| (units.standing_at((0, 0, Num::int(z)))[0], z));
    let walked = |fixed: &FixedMatch| {
        let units = MatchUnits::of(fixed.game());
        walkers.map(|(id, z)| units.position(id).z - Num::int(z))
    };
    let until = |fixed: &mut FixedMatch, tick: u64| {
        while fixed.next_tick() <= Tick::new(tick) {
            fixed.step();
        }
    };
    let fade = |on, lasts| StageFade {
        on,
        lasts: Ticks::new(lasts),
    };
    until(&mut fixed, 2);
    // A letterbox comes and goes over a second, 30 ticks, and 100 ms are 3.
    let taken = MatchStage {
        letterbox: fade(true, 30),
        gray: fade(true, 3),
        input_held: true,
        marks_hidden: true,
        sky_hidden: false,
        border_lit: false,
        minimap_forced: false,
        minimap_hidden: false,
        weather_hidden: false,
        wrecks: None,
    };
    assert_eq!(stage(&fixed), taken);
    until(&mut fixed, 3);
    assert_eq!(walked(&fixed), [Num::ZERO; 2]);
    let given_back = MatchStage {
        letterbox: fade(false, 30),
        ..hidden
    };
    assert_eq!(stage(&fixed), given_back);
    until(&mut fixed, 8);
    let step = Num::ONE / Num::int(30);
    assert_eq!(walked(&fixed), [step * Num::int(5); 2]);
}

#[test]
fn a_maps_scripts_reveal_and_shroud_it_and_switch_its_border() {
    // Open, in the first frame, explores for Hero all of the field, shows Enemy all of it and Hero 3
    // m round Road_2, and plays in its east from x -10 with its border lit; a border and a waypoint
    // the map lacks, and an undo of a reveal none made, change nothing. Close, a frame on, takes
    // each back, and shrouds all but what Hero sees.
    let call =
        |(kind, params): (&str, &str)| format!("{{ kind = \"{kind}\", params = [{params}] }},");
    let calls = |of: &[(&str, &str)]| of.iter().copied().map(call).collect::<String>();
    let open = calls(&[
        ("map_reveal_all", "{ player = 0 }"),
        ("map_reveal_all_perm", "{ player = 1 }"),
        (
            "map_reveal_permanently_at_waypoint",
            "{ waypoint = 1 }, 3, { player = 0 }",
        ),
        (
            "map_reveal_permanently_at_waypoint",
            "{ lost = \"Nowhere\" }, 3, { player = 0 }",
        ),
        ("map_switch_border", "{ corners = [[-10, -20], [20, 20]] }"),
        ("map_switch_border", "{ lost = \"9\" }"),
        ("disable_border_shroud", ""),
        ("set_timer", "0, 1"),
        ("set_timer", "1, 2"),
    ]);
    let close = calls(&[
        ("map_reveal_all_undo_perm", "{ player = 1 }"),
        ("map_reveal_all_undo_perm", "{ lost = \"Nobody\" }"),
        (
            "map_undo_reveal_permanently_at_waypoint",
            "{ waypoint = 1 }, 3, { player = 0 }",
        ),
        (
            "map_undo_reveal_permanently_at_waypoint",
            "{ lost = \"None\" }",
        ),
        ("map_shroud_all", "{ player = 0 }"),
        ("enable_border_shroud", ""),
    ]);
    // Then 1 m round Road_2 explored, and a frame on shrouded.
    let place = "{ waypoint = 1 }, 1, { player = 0 }";
    let explore = calls(&[("map_reveal_at_waypoint", place), ("set_timer", "2, 1")]);
    let cover = calls(&[("map_shroud_at_waypoint", place)]);
    let mut scripts = format!("counters = 3\nflags = 0\nnames = 0\nteams = []{CAMERA}");
    let expired = |timer| format!("{{ kind = \"timer_expired\", params = [{timer}] }}");
    for (condition, actions) in [
        ("{ kind = \"condition_true\" }".to_owned(), &open),
        (expired(0), &close),
        (expired(1), &explore),
        (expired(2), &cover),
    ] {
        scripts.push_str(&script(true, &condition, actions));
    }
    let mut tree = PackageTree::of(TestMode::Skirmish);
    let map = "test/engine/modes/skirmish/map/field/map.toml";
    tree.edit(map, Edit::Set("victory", "\"scripts\""));
    tree.edit(map, Edit::Set("grid.shroud", "true"));
    for added in [MAP_PLAYERS, TANK, ROAD] {
        tree.edit(map, Edit::Append(added));
    }
    tree.edit(
        "test/engine/modes/skirmish/map/field/data.toml",
        Edit::Create(&scripts),
    );
    let mut fixed = FixedSession::of_map(tree.packages()).start();
    let corner = |x, z| [Num::int(x), Num::int(z)];
    let area = |x| Bounds::new(corner(x, -20), corner(20, 20)).unwrap();
    assert_eq!(PlayArea::of_match(fixed.game()), area(-20));
    let stand = |fixed: &FixedMatch| {
        let world = fixed.game();
        let reveals = world.resource::<Reveals>().iter();
        let stage = world.get::<MatchStage>(world.match_entity().unwrap());
        (
            reveals
                .map(|reveal| (reveal.team, reveal.area))
                .collect::<Vec<_>>(),
            stage.unwrap().border_lit,
        )
    };
    let explored = |fixed: &FixedMatch| {
        let world = fixed.game();
        let hero = world.player_entity(PlayerSlot::new(0)).unwrap();
        let cells = world.get::<ExploredCells>(hero).unwrap().cells();
        (0..1600).filter(|&cell| cells.holds(cell)).count()
    };
    fixed.step();
    let road = Vec3::new(Num::ZERO, Num::ZERO, Num::int(15));
    let round = RevealArea::Disc {
        position: road,
        radius: Num::int(3),
    };
    let shown = vec![(Team::new(1), RevealArea::All), (Team::new(0), round)];
    assert_eq!(stand(&fixed), (shown, true));
    assert_eq!(PlayArea::of_match(fixed.game()), area(-10));
    // The whole field's 40 by 40 cells, explored before its border moved.
    assert_eq!(explored(&fixed), 1600);
    fixed.step();
    assert_eq!(stand(&fixed), (Vec::new(), false));
    let seen = explored(&fixed);
    assert!(seen < 1600);
    // The four cells within 1 m of the point, √0.5 m off, come and go.
    fixed.step();
    assert_eq!(explored(&fixed), seen + 4);
    fixed.step();
    assert_eq!(explored(&fixed), seen);
}

#[test]
fn a_maps_scripts_take_and_add_a_panels_buttons_and_bar_a_players_sciences() {
    // A center trains a dozer, and a spare, which its type bars until a script adds its button.
    // In the first frame the dozer's button and the sale's go, the drill is hidden from Hero and
    // the walls dimmed; a button added at no place and a science of no perk change nothing. A
    // frame on the sale's comes back, and the spare's takes the dozer's place. A frame on the
    // spare's goes as no bot's, so Enemy, no person's, keeps it, and Hero may learn the drill.
    const UNITS: &str = "stats = { life = { base = 10 } }\n\
                         production = { queue = 1, exit = [\"0\", \"5\"] }\n\
                         sell = { refund = {}, time_ms = 1000 }\n\
                         slots = { command = [\"train_dozer\", \"train_spare\"] }\n\
                         barred = [\"train_spare\"]";
    const MODE: &str = "[actions.train_dozer]\nname = \"mode-name\"\nkind = \"train\"\ntargeting = \"none\"\n\
                        unit_type = \"dozer\"\nwindup_ms = 1000\n\n\
                        [actions.train_spare]\nname = \"mode-name\"\nkind = \"train\"\ntargeting = \"none\"\n\
                        unit_type = \"dozer\"\nwindup_ms = 1000\n\n\
                        [perks.drill]\nmodifier = \"drill\"\n\n\
                        [perks.walls]\nmodifier = \"walls\"\n\n\
                        [modifiers.drill]\n\n[modifiers.walls]\n";
    const BUTTONS: &str = r#"
buttons = [
    { orders = [{ unit_type = "center", action = "train_dozer", bots = true }] },
    { orders = [{ unit_type = "center", command = "Sell", bots = true }] },
    { orders = [{ unit_type = "center", action = "train_spare" }], replaced = [{ unit_type = "center", action = "train_dozer", bots = true }] },
    { orders = [{ unit_type = "center", action = "train_spare" }] },
]
perks = [{ perk = "drill" }, { perk = "walls" }, { lost = "SCIENCE_Gone" }]
"#;
    let calls = |of: &[(&str, &str)]| -> String {
        let call = |(kind, params): &(&str, &str)| {
            format!("{{ kind = \"{kind}\", params = [{params}] }},")
        };
        of.iter().map(call).collect()
    };
    let (remove, add, science) = (
        "commandbar_remove_button_objecttype",
        "commandbar_add_button_objecttype_slot",
        "player_science_availability",
    );
    let first = calls(&[
        (remove, "{ button = 0 }"),
        (remove, "{ button = 1 }"),
        (add, "{ lost = \"Command_Gone\" }"),
        (science, "{ player = 0 }, 0, 2"),
        (science, "{ player = 0 }, 1, 1"),
        (science, "{ player = 0 }, 2, 2"),
        (science, "{ lost = \"Nobody\" }, 0, 2"),
        ("set_timer", "0, 1"),
        ("set_timer", "1, 2"),
    ]);
    let second = calls(&[(add, "{ button = 1 }"), (add, "{ button = 2 }")]);
    let third = calls(&[
        (remove, "{ button = 3 }"),
        (science, "{ player = 0 }, 0, 0"),
    ]);
    let mut scripts = format!("counters = 2\nflags = 0\nnames = 0\nteams = []{CAMERA}{BUTTONS}");
    let expired = |timer| format!("{{ kind = \"timer_expired\", params = [{timer}] }}");
    for (condition, actions) in [
        ("{ kind = \"condition_true\" }".to_owned(), &first),
        (expired(0), &second),
        (expired(1), &third),
    ] {
        scripts.push_str(&script(true, &condition, actions));
    }
    let mut tree = PackageTree::of(TestMode::Skirmish);
    let map = "test/engine/modes/skirmish/map/field/map.toml";
    tree.edit(map, Edit::Set("victory", "\"scripts\""));
    tree.edit(map, Edit::Append(MAP_PLAYERS));
    tree.edit(
        "test/engine/modes/skirmish/data/units.toml",
        Edit::Replace("stats = { life = { base = 10 } }", UNITS),
    );
    tree.edit(
        "test/engine/modes/skirmish/data/units.toml",
        Edit::Set("units.dozer.stats.move_speed", "{ base = 1 }"),
    );
    tree.edit(
        "test/engine/modes/skirmish/data/mode.toml",
        Edit::Append(MODE),
    );
    tree.edit(
        "test/engine/modes/skirmish/map/field/data.toml",
        Edit::Create(&scripts),
    );
    let mut fixed = FixedSession::of_map(tree.packages()).start();
    // Whether Hero, then Enemy, is barred from a center's dozer, its spare and its sale.
    let bars = |fixed: &FixedMatch| {
        let world = fixed.game();
        let center = Units::type_named(world, "center").unwrap();
        let action = |name| {
            let book = world.resource::<ActionBook>().names();
            BarredOrder::Action(book.named((PackageIndex::MODE, name)).unwrap())
        };
        let orders = [
            action("train_dozer"),
            action("train_spare"),
            BarredOrder::Command(UnitCommand::Sell),
        ];
        [0, 1].map(|slot| {
            let player = world.player_entity(PlayerSlot::new(slot)).unwrap();
            let bars = world.get::<PlayerBars>(player).unwrap();
            orders.map(|order| bars.bars(center, order))
        })
    };
    let perks = |fixed: &FixedMatch| -> Vec<(String, PerkBar)> {
        let world = fixed.game();
        let hero = world.player_entity(PlayerSlot::new(0)).unwrap();
        let names = world.resource::<PerkBook>().names();
        let barred = world.get::<PlayerPerks>(hero).unwrap().barred().iter();
        barred
            .map(|bar| (names.name(bar.perk).unwrap().to_owned(), bar.shown))
            .collect()
    };
    let walls = ("walls".to_owned(), PerkBar::Dimmed);
    assert_eq!(bars(&fixed), [[false, true, false]; 2]);
    fixed.step();
    assert_eq!(bars(&fixed), [[true, true, true]; 2]);
    assert_eq!(
        perks(&fixed),
        [("drill".to_owned(), PerkBar::Hidden), walls.clone()]
    );
    fixed.step();
    assert_eq!(bars(&fixed), [[true, false, false]; 2]);
    fixed.step();
    assert_eq!(bars(&fixed), [[true, true, false], [true, false, false]]);
    assert_eq!(perks(&fixed), [walls]);
}

#[test]
fn a_maps_scripts_press_buttons_fire_powers_and_set_their_countdowns() {
    // A battery's buttons: a salvo at none and a snipe of an enemy, each ready 10 s, 300 ticks,
    // after it fires, and a barrage of a point, of 600 ticks, that cools from its battery's start
    // and that its science's tag arms; each leaves a mark where it lands. The snipe is a power its
    // unit is ordered, the barrage one that goes off at once.
    //
    // The frame that ends tick 0, at time 1, has the map's battery press the snipe at none, the salvo
    // at Tank and a button of no orders, which do nothing; it sets its barrage's countdown to 2 s, so
    // ready at 61, and stops it; and Made, a battery made in that frame, ready at 600, fires its
    // barrage at Road_1 and at Road_2, both of which tick 1 casts though it was neither ready nor
    // armed, ready again at 601. The frame of tick 2 fires the stopped barrage, which does nothing,
    // and has Made snipe a foe made in that frame at Road_2, ready at 3, so cast in tick 3. The frame
    // of tick 9, at time 10, starts the countdown again, 9 ticks behind, at 70, and has Guns, of both
    // batteries, press the salvo. The frame of tick 14 has Made snipe the foe again, ready at 15
    // though it cooled until 303. The frame of tick 19 fires the battery's barrage at Tank, so where
    // it stands, and has Made attack-move to Road_2, 1/30 m a tick (campaign.md, A press is its
    // unit's order; campaign.md, A script's power fires at once; campaign.md, A stopped countdown is
    // a modifier; campaign.md, A made unit takes orders in its frame).
    const UNITS: &str = r#"
[units.battery]
pools = ["life"]
stats = { life = { base = 10 }, move_speed = { base = 1 } }
slots = { command = ["salvo", "snipe", "barrage"] }
combat = { on_death = "despawn" }

[units.scout]
pools = ["life"]
stats = { life = { base = 10 }, move_speed = { base = 1 } }
combat = { on_death = "despawn" }

[units.salvo_mark]

[units.snipe_mark]

[units.barrage_mark]
"#;
    const MODE: &str = r#"
[tags.barrage_science]

[modifiers.barrage_science]
tags = ["barrage_science"]

[actions.salvo]
name = "mode-name"
targeting = "none"
cooldown_ms = 10000
on_resolve = [{ spawn = { unit_type = "salvo_mark" }, to = "source" }]

[actions.snipe]
name = "mode-name"
targeting = "hostiles"
range = "global"
cooldown_ms = 10000
on_resolve = [{ spawn = { unit_type = "snipe_mark" } }]

[actions.barrage]
name = "mode-name"
targeting = "point"
range = "global"
cooldown_ms = 20000
starts_cooling = true
cooldown_waits = true
when = "all:barrage_science"
on_resolve = [{ spawn = { unit_type = "barrage_mark" } }]
"#;
    const BATTERY: &str = r#"
[[units]]
unit_type = "battery"
team = "player_1"
owner = 0
name = "Battery"
position = [5, 5]
"#;
    const PRESSES: &str = r#"
teams = [
    { name = "Guns", team = "player_1", player = 0, units = [1] },
    { name = "Foes", team = "player_2", player = 1, units = [] },
]
presses = [
    { orders = [{ unit_type = "battery", action = "salvo", takes = "none" }] },
    { orders = [{ unit_type = "battery", action = "snipe", takes = "unit", power = { at_once = false, own = true } }] },
    { orders = [{ unit_type = "battery", action = "barrage", takes = "point", power = { at_once = true, own = true } }] },
    { orders = [{ unit_type = "battery", command = "AttackMove", takes = "point" }] },
    { orders = [] },
]
"#;
    let calls = |of: &[(&str, &str)]| -> String {
        let call = |(kind, params): &(&str, &str)| {
            format!("{{ kind = \"{kind}\", params = [{params}] }},")
        };
        of.iter().map(call).collect()
    };
    let (press, at_named, at_waypoint) = (
        "named_use_commandbutton_ability",
        "named_use_commandbutton_ability_on_named",
        "named_use_commandbutton_ability_at_waypoint",
    );
    let (fire_named, fire_waypoint) = (
        "named_fire_special_power_at_named",
        "named_fire_special_power_at_waypoint",
    );
    let (tank, battery) = ("{ name = 0, unit = 0 }", "{ name = 1, unit = 1 }");
    let (made, scout, foe) = ("{ name = 2 }", "{ name = 3 }", "{ name = 4 }");
    let of = |unit: &str, press: u8, at: &str| format!("{unit}, {{ press = {press} }}{at}");
    let road = |at: u8| format!(", {{ waypoint = {at} }}");
    let at_tank = format!(", {tank}");
    let frames = [
        calls(&[
            (press, &of(battery, 1, "")),
            (at_named, &of(battery, 0, &at_tank)),
            (press, &of(battery, 4, "")),
            ("named_set_special_power_countdown", &of(battery, 2, ", 2")),
            ("named_stop_special_power_countdown", &of(battery, 2, "")),
            (
                "create_named_on_team_at_waypoint",
                &format!(
                    "{made}, {{ unit_type = \"battery\" }}, {{ team = 0 }}{}",
                    road(0)
                ),
            ),
            (fire_waypoint, &of(made, 2, &road(0))),
            (fire_waypoint, &of(made, 2, &road(1))),
            (
                "create_named_on_team_at_waypoint",
                &format!(
                    "{scout}, {{ unit_type = \"scout\" }}, {{ team = 0 }}{}",
                    road(0)
                ),
            ),
            (
                "named_follow_waypoints",
                &format!("{scout}, {{ path = \"road\" }}"),
            ),
            ("object_create_radar_event", &format!("{scout}, 1")),
            ("set_timer", "0, 2"),
            ("set_timer", "1, 9"),
            ("set_timer", "2, 14"),
            ("set_timer", "3, 19"),
        ]),
        calls(&[
            (fire_waypoint, &of(battery, 2, &road(1))),
            (
                "create_named_on_team_at_waypoint",
                &format!(
                    "{foe}, {{ unit_type = \"scout\" }}, {{ team = 1 }}{}",
                    road(1)
                ),
            ),
            (at_named, &of(made, 1, &format!(", {foe}"))),
        ]),
        calls(&[
            ("named_start_special_power_countdown", &of(battery, 2, "")),
            ("team_use_commandbutton_ability", &of("{ team = 0 }", 0, "")),
        ]),
        calls(&[(at_named, &of(made, 1, &format!(", {foe}")))]),
        calls(&[
            (fire_named, &of(battery, 2, &at_tank)),
            (at_waypoint, &of(made, 3, &road(1))),
        ]),
    ];
    let mut scripts = format!("counters = 4\nflags = 0\nnames = 5{CAMERA}{PRESSES}");
    for (at, actions) in frames.iter().enumerate() {
        let condition = match at.checked_sub(1) {
            None => "{ kind = \"condition_true\" }".to_owned(),
            Some(timer) => format!("{{ kind = \"timer_expired\", params = [{timer}] }}"),
        };
        scripts.push_str(&script(true, &condition, actions));
    }
    let mut tree = PackageTree::of(TestMode::Skirmish);
    let map = "test/engine/modes/skirmish/map/field/map.toml";
    tree.edit(map, Edit::Set("victory", "\"scripts\""));
    for part in [MAP_PLAYERS, TANK, BATTERY, ROAD] {
        tree.edit(map, Edit::Append(part));
    }
    tree.edit(
        "test/engine/modes/skirmish/data/units.toml",
        Edit::Append(UNITS),
    );
    tree.edit(
        "test/engine/modes/skirmish/data/mode.toml",
        Edit::Append(MODE),
    );
    tree.edit(
        "test/engine/modes/skirmish/map/field/data.toml",
        Edit::Create(&scripts),
    );
    let mut fixed = FixedSession::of_map(tree.packages()).start();
    let of_type = |fixed: &FixedMatch, name: &str| -> Vec<StableId> {
        let of_type = Units::type_named(fixed.game(), name).unwrap();
        (MatchUnits::of(fixed.game()).all())
            .filter(|(_, unit)| unit.get::<UnitType>() == Some(&of_type))
            .map(|(id, _)| id)
            .collect()
    };
    let mut seen = Vec::new();
    for tick in 0..24 {
        fixed.step();
        let units = MatchUnits::of(fixed.game());
        // The map's battery, then Made.
        let ready = |id| {
            let times = units.unit(id).get::<SlotTimes>().unwrap();
            times.iter().map(|time| time.ready_at.get()).collect()
        };
        let ready: Vec<Vec<u64>> = (of_type(&fixed, "battery").into_iter())
            .map(ready)
            .collect();
        let marks = ["salvo_mark", "snipe_mark", "barrage_mark"].map(|name| {
            let marks = of_type(&fixed, name).into_iter();
            marks.map(|id| units.position(id)).collect::<Vec<Vec3>>()
        });
        let now = (ready, marks);
        if seen.last().is_none_or(|(_, last)| *last != now) {
            seen.push((tick, now));
        }
    }
    let at = |x, z| Vec3::new(Num::int(x), Num::ZERO, Num::int(z));
    let (own, road, far, tank) = (at(5, 5), at(0, -15), at(0, 15), at(0, -10));
    // The ticks at which what is ready or what landed changed: each battery's slots, then the
    // salvos', the snipes' and the barrages' marks.
    let seen_at = |tick, ready: [[u64; 3]; 2], marks: [&[Vec3]; 3]| {
        let ready: Vec<Vec<u64>> = ready.map(Vec::from).into();
        (tick, (ready, marks.map(<[Vec3]>::to_vec)))
    };
    let (salvos, roads, landed) = ([own, road], [road, far], [road, far, tank]);
    assert_eq!(
        seen,
        [
            seen_at(0, [[0, 0, 61], [0, 0, 600]], [&[], &[], &[]]),
            seen_at(1, [[0, 0, 61], [0, 0, 601]], [&[], &[], &roads]),
            seen_at(2, [[0, 0, 61], [0, 3, 601]], [&[], &[], &roads]),
            seen_at(3, [[0, 0, 61], [0, 303, 601]], [&[], &[far], &roads]),
            seen_at(
                10,
                [[310, 0, 70], [310, 303, 601]],
                [&salvos, &[far], &roads]
            ),
            seen_at(
                14,
                [[310, 0, 70], [310, 15, 601]],
                [&salvos, &[far], &roads]
            ),
            seen_at(
                15,
                [[310, 0, 70], [310, 315, 601]],
                [&salvos, &[far, far], &roads]
            ),
            seen_at(
                20,
                [[310, 0, 620], [310, 315, 601]],
                [&salvos, &[far, far], &landed]
            ),
        ]
    );
    // Made 4 ticks on its way, 20 to 23, and Scout, made in the first frame and sent along the road
    // in it, 22, as its first tick takes it to Road_1, where it stands.
    let units = MatchUnits::of(fixed.game());
    let walked = |id| units.position(id).z + Num::int(15);
    let step = Num::ONE / Num::int(30);
    let (made, scout) = (of_type(&fixed, "battery")[1], of_type(&fixed, "scout")[0]);
    assert_eq!(walked(made), step * Num::int(4));
    assert_eq!(walked(scout), step * Num::int(22));
}

#[test]
fn a_maps_scripts_play_its_sounds_set_its_music_and_show_its_captions() {
    // The mode declares the sounds alarm, brief and rain, 0 to 2 in the order of their names, the
    // music score and its own name as a caption; the map's places are its own: brief, 0, of 100 ms
    // and a subtitle, one lost, alarm, 2, of 50 ms, and rain, 3. Play, one shot, gives each cue in
    // the first frame; Mix, a frame on, and Later, 20 on, the mixes, the music and the captions.
    let tank = "{ name = 0, unit = 0 }";
    let play = [
        ("speech_play", "0, false"),
        ("speech_play", "0, true"),
        ("speech_play", "1, false"),
        ("play_sound_effect", "2"),
        ("play_sound_effect", "1"),
        ("play_sound_effect_at", "2, { waypoint = 1 }"),
        ("play_sound_effect_at", "2, { lost = \"Nowhere\" }"),
        ("sound_play_named", &format!("2, {tank}")),
        ("sound_play_named", "2, { name = 1 }"),
        ("sound_remove_type", "3"),
        ("sound_remove_all_disabled", ""),
        ("radar_create_event", "{ point = [3, 4] }, 3"),
        ("object_create_radar_event", &format!("{tank}, 4")),
        ("team_create_radar_event", "{ team = 0 }, 3"),
        ("team_create_radar_event", "{ team = 1 }, 3"),
        ("music_set_track", "0, 2000, 1000"),
        ("screen_shake", "\"2.5\""),
        ("camera_add_shaker_at", "{ waypoint = 1 }, 2, 3000, 300"),
        (
            "camera_add_shaker_at",
            "{ lost = \"Nowhere\" }, 2, 3000, 300",
        ),
        ("named_flash", &format!("{tank}, 1")),
        ("team_flash_white", "{ team = 0 }, 0"),
        ("set_timer", "0, 1"),
        ("set_timer", "1, 20"),
    ];
    let mix = [
        ("audio_override_volume_type", "0, \"0.5\""),
        ("audio_override_volume_type", "2, 2"),
        ("sound_disable_type", "3"),
        ("audio_restore_volume_type", "0"),
        ("sound_set_volume", "\"0.25\""),
        ("speech_set_volume", "\"0.5\""),
        ("music_set_volume", "0"),
        ("eva_set_enabled_disabled", "false"),
        ("show_military_caption", "0, 3000"),
        ("show_military_caption", "1, 3000"),
    ];
    let later = [
        ("sound_enable_type", "3"),
        ("eva_set_enabled_disabled", "true"),
        ("music_set_track", "1, 2000, 0"),
    ];
    // Of 20 frames: a speech of 100 ms, 3 frames, is done 3 after a frame asks, and again 4 after
    // that, 5 times; a lost one in each; a sound of 50 ms, 1 frame, in every other; the music of
    // 200 ms, 6 frames, once from the 6th on and twice from the 12th; and a lost piece never.
    let conditions = [
        ("has_finished_speech", "0", 5),
        ("has_finished_speech", "1", 20),
        ("has_finished_audio", "2", 10),
        ("music_track_has_completed", "0, 1", 14),
        ("music_track_has_completed", "0, 2", 8),
        ("music_track_has_completed", "1, 0", 0),
    ];
    let call =
        |(kind, params): &(&str, &str)| format!("{{ kind = \"{kind}\", params = [{params}] }}");
    let calls = |of: &[(&str, &str)]| of.iter().map(call).collect::<Vec<_>>().join(", ");
    let mut scripts = format!("counters = 8\nflags = 0\nnames = 2\n{CUES}");
    let expired = |timer| format!("{{ kind = \"timer_expired\", params = [{timer}] }}");
    let started = "{ kind = \"condition_true\" }";
    scripts.push_str(&script(true, started, &calls(&play)));
    scripts.push_str(&script(true, &expired(0), &calls(&mix)));
    for (at, (kind, params, _)) in conditions.iter().enumerate() {
        let counts = format!("1, {}", at + 2);
        let counts = call(&("increment_counter", &counts));
        scripts.push_str(&script(false, &call(&(kind, params)), &counts));
    }
    scripts.push_str(&script(true, &expired(1), &calls(&later)));
    let mut tree = PackageTree::of(TestMode::Skirmish);
    let map = "test/engine/modes/skirmish/map/field/map.toml";
    tree.edit(map, Edit::Set("victory", "\"scripts\""));
    for added in [MAP_PLAYERS, TANK, ROAD] {
        tree.edit(map, Edit::Append(added));
    }
    let mode = "test/engine/modes/skirmish/data/mode.toml";
    tree.edit(mode, Edit::Set("sounds", r#"["rain", "brief", "alarm"]"#));
    tree.edit(mode, Edit::Set("music", r#"["score"]"#));
    tree.edit(mode, Edit::Set("captions", r#"["mode-name"]"#));
    tree.edit(
        "test/engine/modes/skirmish/map/field/data.toml",
        Edit::Create(&scripts),
    );
    let packages = tree.packages();
    let mut fixed = FixedSession::of_map(tree.packages()).start();
    let [alarm, brief, rain] = [0, 1, 2].map(ModeSoundId::at);
    // A map of players is silent from its start.
    let music = |fixed: &FixedMatch| {
        let world = fixed.game();
        let music = world.get::<MatchMusic>(world.match_entity().unwrap());
        let music = music.unwrap();
        (music.music, music.rise.get(), music.fall.get())
    };
    assert_eq!(music(&fixed), (None, 0, 0));
    let caption = |fixed: &FixedMatch| {
        let world = fixed.game();
        let caption = world.get::<MatchCaption>(world.match_entity().unwrap());
        let MatchCaption { caption, lasts, .. } = *caption.unwrap();
        (caption, lasts)
    };
    fixed.step();
    let world = fixed.game();
    let cues = world
        .get::<MatchCues>(world.match_entity().unwrap())
        .unwrap();
    let ground = |x, z| Vec3::new(Num::int(x), Num::ZERO, Num::int(z));
    let sound = |sound, at| Cue::Sound { sound, at };
    let mark = |mark, at| Cue::Mark { mark, at };
    assert_eq!(
        cues.log()
            .since(0)
            .map(|given| given.value)
            .collect::<Vec<_>>(),
        [
            Cue::Speech(brief),
            sound(brief, None),
            sound(alarm, None),
            sound(alarm, Some(ground(0, 15))),
            sound(alarm, Some(ground(0, -10))),
            Cue::StopSound(rain),
            Cue::StopSilenced,
            mark(MinimapMark::Attack, ground(3, 4)),
            mark(MinimapMark::Information, ground(0, -10)),
            mark(MinimapMark::Attack, ground(0, -10)),
            Cue::Shake {
                strength: Num::int(5) / Num::int(2),
                at: None,
            },
            Cue::Tremor(CueTremor {
                at: ground(0, 15),
                radius: Num::int(300),
                degrees: Num::int(2),
                lasts: Ticks::new(90),
            }),
        ]
    );
    // Tank flashes for a second, 250 ms short of one more flash, 750 ms, 23 ticks; a flash of no
    // time is none.
    let flashes = |fixed: &FixedMatch| {
        let units = MatchUnits::of(fixed.game());
        let tank = units.standing_at((0, 0, Num::int(-10)))[0];
        let tags = units.unit(tank).get::<UnitTags>().unwrap().tags;
        ["flash", "flash_white"].map(|tag| tags.contains(units.tag(tag).unwrap()))
    };
    assert_eq!(flashes(&fixed), [true, false]);
    // The speech's subtitle, 8 s; the music rises over 1 s as what played falls over 2.
    let shown = CaptionId::at(0);
    assert_eq!(caption(&fixed), (shown, Ticks::new(240)));
    assert_eq!(music(&fixed), (Some(ModeMusicId::at(0)), 30, 60));
    fixed.step();
    let mix = |fixed: &FixedMatch| {
        let world = fixed.game();
        let mix = world.get::<MatchMix>(world.match_entity().unwrap());
        mix.unwrap().clone()
    };
    let held = mix(&fixed);
    let volume = |sound, volume| SoundVolume {
        sound,
        volume: Num::int(volume),
    };
    assert_eq!(held.sounds(), [volume(alarm, 2), volume(rain, 0)]);
    let parts = [MixPart::Effects, MixPart::Speech, MixPart::Music].map(|part| held.part(part));
    let half = Num::HALF;
    assert_eq!(parts, [half * half, half, Num::ZERO]);
    assert!(!held.announces());
    assert_eq!(caption(&fixed), (shown, Ticks::new(90)));
    for _ in 2..20 {
        fixed.step();
    }
    let state = fixed.game().mode_state();
    let names = packages.data().state.keys();
    let at = names
        .into_iter()
        .position(|field| field.as_str() == "map_counters");
    let StateValue::IntList(counters) = &state[at.unwrap()] else {
        panic!("the counters are whole numbers");
    };
    assert_eq!(flashes(&fixed), [true, false]);
    for ((kind, params, held), &counted) in conditions.iter().zip(&counters[2..]) {
        assert_eq!(counted, *held, "{kind} of {params}");
    }
    // A piece the package made none of is silence, once what played fell over 2 s.
    fixed.step();
    let held = mix(&fixed);
    assert_eq!(held.sounds(), [volume(alarm, 2)]);
    assert!(held.announces());
    assert_eq!(music(&fixed), (None, 0, 60));
    for _ in 21..25 {
        fixed.step();
    }
    assert_eq!(flashes(&fixed), [false, false]);
}

#[test]
fn a_maps_scripts_pause_the_score_and_leave_a_player_out_of_it() {
    // Gunner, Hero's, kills Tank, Enemy's, in the area, as in the test above, then the match ends
    // with Enemy's score left out; a side the map lacks leaves none out. Scored, Hero destroyed a
    // unit and lost none, and Enemy lost it, by each tally of any unit; with the score paused from the start, neither counts;
    // paused and counted again before the shot, both do.
    let of = |kind: &str| format!("{{ kind = \"{kind}\" }}");
    let ended = |scoring: &[&str]| {
        let mut scripts = format!("counters = 0\nflags = 0\nnames = 3\n{ATTACK_TEAMS}");
        let mut start: Vec<String> = scoring.iter().map(|kind| of(kind)).collect();
        start.push("{ kind = \"team_attack_area\", params = [{ team = 0 }, { area = 0 }] }".into());
        for left_out in ["{ lost = true }", "{ player = 1 }"] {
            start.push(format!(
                "{{ kind = \"player_exclude_from_score_screen\", params = [{left_out}] }}"
            ));
        }
        scripts.push_str(&script(true, &of("condition_true"), &start.join(", ")));
        scripts.push_str(&script(
            true,
            "{ kind = \"named_destroyed\", params = [{ name = 1, unit = 1 }] }",
            &of("victory"),
        ));
        let mut tree = PackageTree::of(TestMode::Skirmish);
        let map = "test/engine/modes/skirmish/map/field/map.toml";
        tree.edit(map, Edit::Set("victory", "\"scripts\""));
        for added in [MAP_PLAYERS, AREA, ATTACK_UNITS] {
            tree.edit(map, Edit::Append(added));
        }
        let units = "test/engine/modes/skirmish/data/units.toml";
        tree.edit(units, Edit::Append(GUNNER));
        tree.edit(units, Edit::Set("units.dozer.stats.life", "{ base = 10 }"));
        let mode = "test/engine/modes/skirmish/data/mode.toml";
        tree.edit(mode, Edit::Append(GUN));
        for (tally, counts) in [
            ("units_built", "made"),
            ("units_lost", "lost"),
            ("units_destroyed", "killed"),
            ("buildings_built", "made"),
            ("buildings_lost", "lost"),
            ("buildings_destroyed", "killed"),
        ] {
            let row = format!("\n[[tallies]]\nname = \"{tally}\"\n{counts} = \"all\"\n");
            tree.edit(mode, Edit::Append(&row));
        }
        tree.edit(
            "test/engine/modes/skirmish/map/field/data.toml",
            Edit::Create(&scripts),
        );
        let mut fixed = FixedSession::of_map(tree.packages()).start();
        for _ in 0..300 {
            if fixed.game().match_end().is_some() {
                break;
            }
            fixed.step();
        }
        let world = fixed.game();
        let tallies = world.get::<MatchTallies>(world.match_entity().unwrap());
        let tallies = tallies.expect("the match ended").clone();
        assert_eq!(slots(|slot| tallies.shows(slot)), [true, false]);
        let names = world.resource::<MatchNames>();
        ["units_destroyed", "buildings_destroyed", "units_lost"].map(|name| {
            let tally = names.named::<TallyId>(name).unwrap();
            slots(|slot| tallies.count(slot, tally))
        })
    };
    assert_eq!(ended(&[]), [[1, 0], [1, 0], [0, 1]]);
    assert_eq!(ended(&["disable_scoring"]), [[0, 0]; 3]);
    assert_eq!(
        ended(&["disable_scoring", "enable_scoring"]),
        [[1, 0], [1, 0], [0, 1]]
    );
}

#[test]
fn a_maps_scripts_set_money_ranks_wrecks_and_the_difficultys_bonuses_and_count_units() {
    // On the easy level, Hero's bunker starts at its 10 life and half of it more, and Enemy's
    // trooper at its 5 and as much more. In the first frame the scripts set Hero's money to 500 and
    // take 200, take more than Enemy holds, make Enemy a second trooper, and have wrecks stay half a
    // second and sink one; then each condition is asked, fourteen of them, as it holds, the
    // trooper's life at 100 %. A frame on, they take the bonuses and the wrecks' times back, and one
    // more, give the bonuses again (campaign.md, A difficulty's bonuses are a player's modifier).
    const UNITS: &str = r#"
[[units]]
unit_type = "trooper"
team = "player_2"
owner = 1
name = "A"
position = [2, 0]

[[units]]
unit_type = "bunker"
team = "player_1"
owner = 0
name = "Bunker"
position = [8, 0]
"#;
    let of = |kind: &str, params: &str| format!("{{ kind = \"{kind}\", params = [{params}] }}");
    let [hero, enemy] = ["{ player = 0 }", "{ player = 1 }"];
    let [trooper, bunker] = ["{ name = 0, unit = 0 }", "{ name = 1, unit = 1 }"];
    let first = [
        of("player_set_money", &format!("{hero}, 500")),
        of("player_give_money", &format!("{hero}, -200")),
        of("player_give_money", &format!("{enemy}, -9999")),
        of("player_set_money", "{ lost = \"None\" }, 7"),
        of("player_set_ranklevellimit", "0"),
        of("scripting_override_hulk_lifetime", "500"),
        of(
            "create_unnamed_on_team_at_waypoint",
            "{ unit_type = \"trooper\" }, { team = 0 }, { waypoint = 0 }",
        ),
        of("set_timer", "0, 1"),
    ];
    let count = |player: &str, rest: &str| {
        let params = format!("{player}, {rest}, {{ unit_type = \"trooper\" }}");
        of("player_has_object_comparison", &params)
    };
    let credits =
        |credits: &str, player: &str| of("player_has_credits", &format!("{credits}, {player}"));
    let status = |rest: &str| of("unit_has_object_status", &format!("{trooper}, {rest}"));
    let conditions = [
        (credits("300, \"==\"", hero), true),
        (credits("1, \"<\"", hero), true),
        (credits("300, \"<\"", hero), false),
        (credits("0, \"==\"", enemy), true),
        (credits("0, \"==\"", "{ lost = \"None\" }"), false),
        (count(enemy, "\"==\", 2"), true),
        (count(hero, "\">\", 0"), false),
        (count("{ lost = \"None\" }", "\"==\", 0"), false),
        (status("{ tag = \"infantry\" }"), true),
        (status("{ lost = \"IS_ATTACKING\" }"), false),
        (of("named_has_free_container_slots", bunker), true),
        (of("named_has_free_container_slots", trooper), false),
        (of("unit_health", &format!("{trooper}, \">=\", 100")), true),
        (of("unit_health", &format!("{trooper}, \"<\", 100")), false),
    ];
    let timer = |timer| of("timer_expired", timer);
    let second = [
        of("object_allow_bonuses", "false"),
        of("scripting_override_hulk_lifetime", "-1"),
        of("set_timer", "1, 1"),
    ];
    let mut scripts = "counters = 17\nflags = 0\nnames = 2\nsounds = []\ngroups = []\nteams = [{ \
                       name = \"Squad\", team = \"player_2\", player = 1, units = [0] }]\n"
        .to_owned();
    scripts.push_str(&script(
        true,
        "{ kind = \"condition_true\" }",
        &first.join(", "),
    ));
    for (at, (condition, _)) in (2..).zip(&conditions) {
        let held = of("increment_counter", &format!("1, {at}"));
        scripts.push_str(&script(false, condition, &held));
    }
    scripts.push_str(&script(true, &timer("0"), &second.join(", ")));
    let third = of("object_allow_bonuses", "true");
    scripts.push_str(&script(true, &timer("1"), &third));
    let mut tree = PackageTree::of(TestMode::Skirmish);
    let map = "test/engine/modes/skirmish/map/field/map.toml";
    tree.edit(map, Edit::Set("victory", "\"scripts\""));
    for added in [MAP_PLAYERS, UNITS, ROAD] {
        tree.edit(map, Edit::Append(added));
    }
    let units = "test/engine/modes/skirmish/data/units.toml";
    tree.edit(units, Edit::Append(GARRISONS));
    let mode = "test/engine/modes/skirmish/data/mode.toml";
    tree.edit(mode, Edit::Append(ENTRY));
    tree.edit(
        "test/engine/modes/skirmish/map/field/data.toml",
        Edit::Create(&scripts),
    );
    let packages = tree.packages();
    let session = FixedSession::of_map(tree.packages()).picked(&[0, 0, 0]);
    let mut fixed = session.start();
    let [trooper, bunker] = ["A", "Bunker"].map(|name| fixed.game().map_unit_named(name).unwrap());
    let life = |fixed: &FixedMatch| {
        [bunker, trooper].map(|unit| {
            let world = fixed.game();
            let meters = PoolMeters::of(world, world.entity_of(unit).unwrap());
            let life = PoolId::new(0).unwrap();
            [meters.current(life), meters.max(life)].map(|life| life.unwrap().to_int().unwrap())
        })
    };
    let wrecks = |fixed: &FixedMatch| {
        let world = fixed.game();
        let stage = world.get::<MatchStage>(world.match_entity().unwrap());
        stage.unwrap().wrecks
    };
    let held = |fixed: &FixedMatch| {
        let names = packages.data().state.keys();
        let at = names
            .into_iter()
            .position(|field| field.as_str() == "map_counters");
        let StateValue::IntList(counters) = &fixed.game().mode_state()[at.unwrap()] else {
            panic!("the counters are a list");
        };
        counters[2..16].to_vec()
    };
    let times = |frames: i64| {
        conditions
            .each_ref()
            .map(|&(_, holds)| i64::from(holds) * frames)
    };
    fixed.step();
    assert_eq!(life(&fixed), [[15, 15], [10, 10]]);
    assert_eq!(held(&fixed), times(1));
    let stay = |stay| WreckTimes {
        stay: Ticks::new(stay),
        sink: Ticks::new(30),
    };
    assert_eq!(wrecks(&fixed), Some(stay(15)));
    // The trooper made the frame before counts as the rest do, once.
    fixed.step();
    assert_eq!(held(&fixed), times(2));
    assert_eq!(wrecks(&fixed), None);
    fixed.step();
    let taken = life(&fixed);
    fixed.step();
    assert_eq!(
        [taken, life(&fixed)],
        [[[10, 10], [5, 5]], [[15, 15], [10, 10]]]
    );
}

#[test]
fn a_maps_computer_side_buys_the_skill_set_its_script_selects() {
    // Each player starts at the rank's level 1, of 1 point. Enemy's script selects its second
    // set, of the drill, for 1, and the march, for 2, which it buys in order: the drill, its point
    // spent, and not the march. Hero, a person's, and Other, of no faction, buy none; Other's set
    // would be the first, of the aim (campaign.md, A side buys its skill set).
    const PLAYERS: &str = r#"
[[players]]
name = "Hero"
team = "player_1"
plays = "person"
picks = { faction = "base" }

[[players]]
name = "Enemy"
team = "player_2"
picks = { faction = "base" }

[[players]]
name = "Other"
team = "player_3"
"#;
    const PERKS: &str = "[perks.aim]\ncost = 1\nmodifier = \"aim\"\n\n\
                         [perks.drill]\ncost = 1\nmodifier = \"drill\"\n\n\
                         [perks.march]\ncost = 2\nmodifier = \"march\"\n\n\
                         [modifiers.aim]\n\n[modifiers.drill]\n\n[modifiers.march]\n";
    let select = "{ kind = \"player_select_skillset\", params = [{ player = 1 }, 2] }";
    let mut scripts =
        "counters = 0\nflags = 0\nnames = 0\nsounds = []\ngroups = []\nteams = []\n\n\
                       [ai]\nvalues = { rebuild_delay_s = 1, recruit_radius = \"100\", \
                       team_s = \"10\", wealthy = \"1000\", poor = \"50\", \
                       teams_wealthy_rate = \"2\", teams_poor_rate = \"0.5\", \
                       team_resources_to_start = \"0.5\" }\n"
            .to_owned();
    scripts.push_str(&script(true, "{ kind = \"condition_true\" }", select));
    let mut tree = PackageTree::of(TestMode::Skirmish);
    let map = "test/engine/modes/skirmish/map/field/map.toml";
    tree.edit(map, Edit::Set("victory", "\"scripts\""));
    tree.edit(map, Edit::Append(PLAYERS));
    let mode = "test/engine/modes/skirmish/data/mode.toml";
    tree.edit(
        mode,
        Edit::Replace(
            "skill_sets_base = []",
            "skill_sets_base = [\"skill_set_1_base\", \"skill_set_2_base\"]\n\
             skill_set_1_base = [\"aim\"]\n\
             skill_set_2_base = [\"drill\", \"march\"]",
        ),
    );
    tree.edit(
        mode,
        Edit::Replace("levels = [100]\n", "levels = [100]\npoints = [1, 2]\n"),
    );
    tree.edit(mode, Edit::Append(PERKS));
    tree.edit(
        "test/engine/modes/skirmish/map/field/data.toml",
        Edit::Create(&scripts),
    );
    let mut fixed = FixedSession::of_map(tree.packages()).start();
    let held = |fixed: &FixedMatch| {
        let world = fixed.game();
        let names = world.resource::<PerkBook>().names();
        [0, 1, 2].map(|slot| {
            let player = world.player_entity(PlayerSlot::new(slot)).unwrap();
            let perks = world.get::<PlayerPerks>(player).unwrap();
            let points = world.get::<PlayerPoints>(player).unwrap().get();
            let has = ["aim", "drill", "march"].map(|name| perks.holds(names.named(name).unwrap()));
            (points, has)
        })
    };
    fixed.step();
    let none = (1, [false; 3]);
    assert_eq!(held(&fixed), [none, (0, [false, true, false]), none]);
}

/// What `read` gives of the map's two players, Hero and Enemy.
fn slots<T>(read: impl Fn(PlayerSlot) -> T) -> [T; 2] {
    [0, 1].map(|at| read(PlayerSlot::new(at)))
}

/// The frames a condition holds in: so many, or all but so many.
#[derive(Debug, Clone, Copy)]
enum Frames {
    Of(i64),
    But(i64),
}

/// A script of every level, one shot or not, of one condition, that runs `actions` while it holds.
fn script(one_shot: bool, condition: &str, actions: &str) -> String {
    format!(
        "\n[[scripts]]\nname = \"Script\"\nactive = true\none_shot = {one_shot}\n\
         subroutine = false\nlevels = [true, true, true]\ndelay_frames = 0\n\
         conditions = [[{condition}]]\nactions = [{actions}]\nactions_false = []\n"
    )
}

/// The area of the tests of areas, watched: 4 m along `x` and from -7.5 to -4.5 along `z`.
const AREA: &str = r#"
[[markers]]
name = "a0"
tags = ["area"]
region = [[-2, "-7.5"], [2, "-7.5"], [2, "-4.5"], [-2, "-4.5"]]
watched = true
"#;

/// Enemy's units of `a_maps_scripts_know_who_stands_in_who_comes_into_and_who_leaves_an_area`.
const AREA_UNITS: &str = r#"
[[units]]
unit_type = "truck"
team = "player_2"
owner = 1
name = "Truck"
position = [0, -10]

[[units]]
unit_type = "trooper"
team = "player_2"
owner = 1
name = "Trooper"
position = [1, -10]

[[units]]
unit_type = "dozer"
team = "player_2"
owner = 1
name = "Stay"
position = [15, -15]
"#;

/// Its teams: Raiders, of Trooper and Stay, and Convoy, of Truck; and its list of types.
const AREA_TEAMS: &str = r#"
sounds = []
groups = []
teams = [
    { name = "Raiders", team = "player_2", player = 1, units = [1, 2] },
    { name = "Convoy", team = "player_2", player = 1, units = [0] },
]
lists = [{ start = 0, types = ["trooper", "truck"] }]
"#;

/// What a truck costs.
const TRAIN_TRUCK: &str = r#"
[actions.train_truck]
name = "mode-name"
kind = "train"
targeting = "none"
unit_type = "truck"
windup_ms = 1000
cost = { money = 70 }
"#;

/// The cues of `a_maps_scripts_move_the_camera_and_know_when_it_arrives`, and its start.
const CAMERA: &str = "
sounds = []
music = []
captions = []
regards = [[2, 0], [0, 2]]
groups = []
camera = { at = [1, 2], ms = 0 }
";

/// The cues and the teams of `a_maps_scripts_play_its_sounds_set_its_music_and_show_its_captions`:
/// Raiders, of Tank, and None, of no unit.
const CUES: &str = r#"
sounds = [
    { sound = "brief", ms = 100, caption = "mode-name" },
    { lost = "Gone" },
    { sound = "alarm", ms = 50 },
    { sound = "rain", ms = 10 },
]
music = [{ music = "score", ms = 200 }, { lost = "Silence" }]
captions = [{ caption = "mode-name" }, { lost = "MAP:None" }]
regards = [[2, 0], [0, 2]]
groups = []
teams = [
    { name = "Raiders", team = "player_2", player = 1, units = [0] },
    { name = "None", team = "player_2", player = 1, units = [] },
]
"#;

/// The units of `a_maps_scripts_send_a_team_against_an_area_and_know_whom_it_sees_and_strikes`.
const ATTACK_UNITS: &str = r#"
[[units]]
unit_type = "gunner"
team = "player_1"
owner = 0
name = "Gunner"
position = [0, -13]

[[units]]
unit_type = "dozer"
team = "player_2"
owner = 1
name = "Tank"
position = [0, -6]

[[units]]
unit_type = "dozer"
team = "player_2"
owner = 1
name = "Far"
position = [0, 1]
"#;

/// Its teams: Heroes, of Gunner, Raiders, of Tank, Rear, of Far, and Empty, of no unit.
const ATTACK_TEAMS: &str = r#"
sounds = []
regards = [[2, 0], [0, 2]]
groups = []
teams = [
    { name = "Heroes", team = "player_1", player = 0, units = [0] },
    { name = "Raiders", team = "player_2", player = 1, units = [1] },
    { name = "Rear", team = "player_2", player = 1, units = [2] },
    { name = "Empty", team = "player_2", player = 1, units = [] },
]
"#;

/// A gunner, which sees 8 m and walks 3 m a second.
const GUNNER: &str = r#"
[units.gunner]
pools = ["life"]
stats = { life = { base = 10 }, move_speed = { base = 3 }, attack_damage = { base = 5 }, attack_speed = { base = 1 } }
combat = { on_death = "despawn" }
slots = { weapon = ["gun"] }
acquire = { scan_ms = 100, targets = ["enemies"] }
vision = { sight_range = "8.0" }
"#;

/// Its gun, of 5 damage 1 m off each second.
const GUN: &str = r#"
[[slots]]
name = "weapon"

[stats]
attack_damage = {}
attack_speed = {}

[actions.gun]
kind = "attack"
targeting = "enemies"
range = "1.0"
windup_ms = 100
rate = "attack_speed"
damage = "attack_damage"
damage_kind = "unresistable"
"#;

/// A trooper, which walks 1 m a second, and the trucks and the jeep of 2 riders, which drive
/// 10 m a second.
const TRANSPORTS: &str = r#"
[units.trooper]
tags = ["infantry"]
pools = ["life"]
stats = { life = { base = 5 }, move_speed = { base = 1 } }
combat = { on_death = "despawn" }
rides = { size = 1 }
uses = { kind = "use" }

[units.truck]
tags = ["vehicle"]
pools = ["life"]
stats = { life = { base = 10 }, move_speed = { base = 10 } }
combat = { on_death = "despawn" }
enter = { action = "enter", capacity = 2, riders = ["all:infantry"] }

[units.jeep]
tags = ["vehicle"]
pools = ["life"]
stats = { life = { base = 10 }, move_speed = { base = 10 } }
combat = { on_death = "despawn" }
enter = { action = "enter", capacity = 2, riders = ["all:infantry"] }
"#;

/// The field's scripts of `a_maps_reinforcements_ride_their_transports_and_start_inside_their_
/// own`: Drop, of 3 troopers in trucks from Road_1, which leave, and Full, of 2 troopers and a
/// jeep that starts full, from Road_1.
const DELIVER: &str = r#"
counters = 1
flags = 0
names = 0
sounds = []
groups = []
teams = [
    { name = "Drop", team = "player_2", player = 1, units = [], members = [{ unit_type = "trooper", least = 0, most = 3 }], reinforcement = { origin = 0, transport = "truck", transports_exit = true } },
    { name = "Full", team = "player_2", player = 1, units = [], members = [{ unit_type = "trooper", least = 0, most = 2 }, { unit_type = "jeep", least = 0, most = 1 }], reinforcement = { origin = 0, starts_full = true } },
    { name = "Escort", team = "player_1", player = 0, units = [] },
]

[[scripts]]
name = "Hand over"
active = true
one_shot = true
subroutine = false
levels = [true, true, true]
delay_frames = 0
conditions = [[{ kind = "timer_expired", params = [0] }]]
actions = [{ kind = "team_merge_into_team", params = [{ team = 1 }, { team = 2 }] }]
actions_false = []

[[scripts]]
name = "Call"
active = true
one_shot = true
subroutine = false
levels = [true, true, true]
delay_frames = 0
conditions = [[{ kind = "condition_true" }]]
actions = [
    { kind = "create_reinforcement_team", params = [{ team = 0 }, { waypoint = 1 }] },
    { kind = "create_reinforcement_team", params = [{ team = 1 }, { waypoint = 1 }] },
    { kind = "set_timer", params = [0, 200] },
]
actions_false = []
"#;

/// A slab, which stands: 6 m along `x` and 2 m along `z` while it faces 0°.
const SLAB: &str = r#"
[units.slab]
pools = ["life"]
stats = { life = { base = 10 } }
combat = { on_death = "despawn" }
collision = { box = ["6", "2"] }
"#;

/// The field's scripts of `a_maps_scripts_turn_hold_and_hand_over_their_units`: Raiders, Enemy's,
/// of Tank, and Heroes, Hero's, of none; the names Tank, 0, First, 1, Second, 2, and Third, 3.
const HOLD: &str = r#"
counters = 2
flags = 0
names = 4
sounds = []
groups = []
teams = [
    { name = "Raiders", team = "player_2", player = 1, units = [0] },
    { name = "Heroes", team = "player_1", player = 0, units = [] },
]

[[scripts]]
name = "Make"
active = true
one_shot = true
subroutine = false
levels = [true, true, true]
delay_frames = 0
conditions = [[{ kind = "condition_true" }]]
actions = [
    { kind = "unit_spawn_named_location_orientation", params = [{ name = 1 }, { unit_type = "slab" }, { team = 0 }, { point = ["10", "5"] }, "90"] },
    { kind = "unit_spawn_named_location_orientation", params = [{ name = 2 }, { unit_type = "slab" }, { team = 0 }, { point = ["14", "5"] }, "90"] },
    { kind = "unit_spawn_named_location_orientation", params = [{ name = 3 }, { unit_type = "slab" }, { team = 0 }, { point = ["14", "5"] }, "90"] },
    { kind = "named_set_held", params = [{ name = 0, unit = 0 }, true] },
    { kind = "set_train_held", params = [{ name = 0, unit = 0 }, true] },
    { kind = "named_set_evac_left_or_right", params = [{ name = 0, unit = 0 }, 1] },
    { kind = "move_named_unit_to", params = [{ name = 0, unit = 0 }, { waypoint = 1 }] },
    { kind = "set_timer", params = [0, 3] },
]
actions_false = []

[[scripts]]
name = "Let go"
active = true
one_shot = true
subroutine = false
levels = [true, true, true]
delay_frames = 0
conditions = [[{ kind = "timer_expired", params = [0] }]]
actions = [
    { kind = "named_set_held", params = [{ name = 0, unit = 0 }, false] },
    { kind = "set_train_held", params = [{ name = 0, unit = 0 }, false] },
    { kind = "named_set_evac_left_or_right", params = [{ name = 0, unit = 0 }, 2] },
    { kind = "set_timer", params = [1, 5] },
]
actions_false = []

[[scripts]]
name = "Hand over"
active = true
one_shot = true
subroutine = false
levels = [true, true, true]
delay_frames = 0
conditions = [[{ kind = "timer_expired", params = [1] }]]
actions = [
    { kind = "create_unnamed_on_team_at_waypoint", params = [{ unit_type = "dozer" }, { team = 0 }, { waypoint = 0 }] },
    { kind = "team_merge_into_team", params = [{ team = 0 }, { team = 1 }] },
]
actions_false = []
"#;

/// The field's scripts of `a_maps_scripts_reinforce_their_teams_and_run_for_each_instance`: Wave,
/// of 2 dozers from Road_1, which runs Arrived as it is made, and Guard, a singleton of 1.
const REINFORCE: &str = r#"
counters = 3
flags = 0
names = 0
sounds = []
groups = []
teams = [
    { name = "Wave", team = "player_2", player = 1, units = [], on_create = { script = 3 }, members = [{ unit_type = "dozer", least = 0, most = 2 }], reinforcement = { origin = 0 } },
    { name = "Guard", team = "player_2", player = 1, units = [], singleton = true, members = [{ unit_type = "dozer", least = 0, most = 1 }], reinforcement = {} },
]

[[scripts]]
name = "Call"
active = true
one_shot = true
subroutine = false
levels = [true, true, true]
delay_frames = 0
conditions = [[{ kind = "condition_true" }]]
actions = [
    { kind = "create_reinforcement_team", params = [{ team = 0 }, { waypoint = 1 }] },
    { kind = "create_reinforcement_team", params = [{ team = 0 }, { waypoint = 1 }] },
    { kind = "create_reinforcement_team", params = [{ team = 1 }, { waypoint = 1 }] },
    { kind = "set_timer", params = [2, 1] },
]
actions_false = []

[[scripts]]
name = "Cut"
active = true
one_shot = true
subroutine = false
levels = [true, true, true]
delay_frames = 0
conditions = [[{ kind = "timer_expired", params = [2] }]]
actions = [{ kind = "team_delete", params = [{ team = 0 }] }]
actions_false = []

[[scripts]]
name = "Each"
active = true
one_shot = false
subroutine = false
levels = [true, true, true]
delay_frames = 0
conditions = [[{ kind = "condition_true" }]]
actions = [{ kind = "increment_counter", params = [1, 1] }]
actions_false = []
team = 0

[[scripts]]
name = "Arrived"
active = true
one_shot = false
subroutine = true
levels = [true, true, true]
delay_frames = 0
conditions = [[{ kind = "condition_true" }]]
actions = [
    { kind = "increment_counter", params = [1, 0] },
    { kind = "team_stop", params = [{ team = 0 }] },
]
actions_false = []
"#;

/// Two waypoints of the road, Road_1 to Road_2, 30 m apart.
const ROAD: &str = r#"
[[markers]]
name = "w4"
tags = ["waypoint"]
position = [0, -15]
params = { name = "Road_1", labels = ["road"], links = ["w5"] }

[[markers]]
name = "w5"
tags = ["waypoint"]
position = [0, 15]
params = { name = "Road_2", labels = ["road"] }
"#;

/// The field's scripts of `a_maps_scripts_make_merge_move_and_delete_their_teams_units`: Raiders
/// of Tank and Convoy of none, both Enemy's; the names Tank, 0, and Lead, 1.
const TEAMS: &str = r#"
counters = 4
flags = 0
names = 2
sounds = []
groups = []
teams = [
    { name = "Raiders", team = "player_2", player = 1, units = [0] },
    { name = "Convoy", team = "player_2", player = 1, units = [] },
]

[[scripts]]
name = "Make"
active = true
one_shot = true
subroutine = false
levels = [true, true, true]
delay_frames = 0
conditions = [[{ kind = "condition_true" }]]
actions = [
    { kind = "create_named_on_team_at_waypoint", params = [{ name = 1 }, { unit_type = "dozer" }, { team = 1 }, { waypoint = 0 }] },
    { kind = "create_named_on_team_at_waypoint", params = [{ name = 0, unit = 0 }, { unit_type = "dozer" }, { team = 1 }, { waypoint = 0 }] },
    { kind = "create_unnamed_on_team_at_waypoint", params = [{ lost = "Ghost" }, { team = 0 }, { waypoint = 0 }] },
    { kind = "team_merge_into_team", params = [{ team = 0 }, { team = 1 }] },
    { kind = "set_timer", params = [0, 1] },
]
actions_false = []

[[scripts]]
name = "Go"
active = true
one_shot = true
subroutine = false
levels = [true, true, true]
delay_frames = 0
conditions = [[{ kind = "timer_expired", params = [0] }]]
actions = [
    { kind = "move_team_to", params = [{ team = 1 }, { waypoint = 1 }] },
    { kind = "named_follow_waypoints", params = [{ name = 0, unit = 0 }, { path = "road" }] },
    { kind = "set_timer", params = [1, 2] },
]
actions_false = []

[[scripts]]
name = "Halt"
active = true
one_shot = true
subroutine = false
levels = [true, true, true]
delay_frames = 0
conditions = [[{ kind = "timer_expired", params = [1] }]]
actions = [
    { kind = "team_stop", params = [{ team = 1 }] },
    { kind = "set_timer", params = [3, 2] },
]
actions_false = []

[[scripts]]
name = "Gone"
active = true
one_shot = true
subroutine = false
levels = [true, true, true]
delay_frames = 0
conditions = [[{ kind = "timer_expired", params = [3] }]]
actions = [{ kind = "team_delete", params = [{ team = 1 }] }]
actions_false = []

[[scripts]]
name = "Dead"
active = true
one_shot = true
subroutine = false
levels = [true, true, true]
delay_frames = 0
conditions = [[{ kind = "named_destroyed", params = [{ name = 1 }] }]]
actions = [{ kind = "set_counter", params = [2, 9] }]
actions_false = []
"#;

/// The players a test of a map of players gives the field.
pub(crate) const MAP_PLAYERS: &str = r#"
[[players]]
name = "Hero"
team = "player_1"
plays = "person"
picks = { faction = "base" }

[[players]]
name = "Enemy"
team = "player_2"
"#;

/// Enemy's dozer, Tank, the map's unit 0.
const TANK: &str = r#"
[[units]]
unit_type = "dozer"
team = "player_2"
owner = 1
name = "Tank"
position = [0, -10]
"#;

/// The field's scripts of `a_maps_scripts_keep_flags_call_subroutines_read_named_units_and_relate_
/// players`: of each level, each but Loop and NotMine one shot.
const CALLS: &str = r#"
counters = 4
flags = 1
names = 1
sounds = []
regards = [[2, 1], [1, 2]]
groups = [{ name = "Folder", active = true, subroutine = true, start = 5, end = 7 }]

[[scripts]]
name = "Start"
active = true
one_shot = true
subroutine = false
levels = [true, true, true]
delay_frames = 0
conditions = [[{ kind = "condition_true" }]]
actions = [
    { kind = "set_flag", params = [0, true] },
    { kind = "call_subroutine", params = [{ script = 1 }] },
    { kind = "call_subroutine", params = [{ group = 0 }] },
    { kind = "call_subroutine", params = [{ script = 4 }] },
    { kind = "player_relates_player", params = [{ player = 0 }, { player = 1 }, 2] },
    { kind = "no_op" },
]
actions_false = []

[[scripts]]
name = "Sub"
active = true
one_shot = true
subroutine = true
levels = [true, true, true]
delay_frames = 0
conditions = [[{ kind = "condition_true" }]]
actions = [{ kind = "set_counter", params = [0, 5] }]
actions_false = []

[[scripts]]
name = "Flagged"
active = true
one_shot = true
subroutine = false
levels = [true, true, true]
delay_frames = 0
conditions = [[
    { kind = "flag", params = [0, true] },
    { kind = "named_not_destroyed", params = [{ name = 0, unit = 0 }] },
    { kind = "named_owned_by_player", params = [{ name = 0, unit = 0 }, { player = 1 }] },
]]
actions = [{ kind = "increment_counter", params = [10, 0] }]
actions_false = []

[[scripts]]
name = "NotMine"
active = true
one_shot = false
subroutine = false
levels = [true, true, true]
delay_frames = 0
conditions = [
    [{ kind = "named_owned_by_player", params = [{ name = 0, unit = 0 }, { player = 0 }] }],
    [{ kind = "named_attacked_by_player", params = [{ name = 0, unit = 0 }, { player = 0 }] }],
]
actions = []
actions_false = [{ kind = "set_counter", params = [3, 7] }]

[[scripts]]
name = "Loop"
active = true
one_shot = false
subroutine = true
levels = [true, true, true]
delay_frames = 0
conditions = [[{ kind = "condition_true" }]]
actions = [
    { kind = "increment_counter", params = [1, 2] },
    { kind = "call_subroutine", params = [{ script = 4 }] },
]
actions_false = []

[[scripts]]
name = "InGroup"
group = 0
active = true
one_shot = true
subroutine = false
levels = [true, true, true]
delay_frames = 0
conditions = [[{ kind = "condition_true" }]]
actions = [{ kind = "increment_counter", params = [1, 1] }]
actions_false = []

[[scripts]]
name = "SubInGroup"
group = 0
active = true
one_shot = true
subroutine = true
levels = [true, true, true]
delay_frames = 0
conditions = [[{ kind = "condition_true" }]]
actions = [{ kind = "increment_counter", params = [100, 1] }]
actions_false = []
"#;

/// The field's scripts: a defeat of the normal level once Enemy holds nothing, a victory of the
/// hard once it holds nothing and a name of no player names one destroyed, and a defeat of every
/// level once Hero holds nothing.
const MAP_SCRIPTS: &str = r#"
counters = 0
flags = 0
names = 0
sounds = []
groups = []

[[scripts]]
name = "Lost"
active = true
one_shot = true
subroutine = false
levels = [false, true, false]
delay_frames = 0
conditions = [[{ kind = "player_all_destroyed", params = [{ player = 1 }] }]]
actions = [{ kind = "defeat" }]
actions_false = []

[[scripts]]
name = "Won"
active = true
one_shot = true
subroutine = false
levels = [false, false, true]
delay_frames = 0
conditions = [[
    { kind = "player_all_destroyed", params = [{ player = 1 }] },
    { kind = "player_all_destroyed", params = [{ lost = "Nobody" }] },
]]
actions = [{ kind = "victory" }]
actions_false = []

[[scripts]]
name = "Hero"
active = true
one_shot = true
subroutine = false
levels = [true, true, true]
delay_frames = 0
conditions = [[{ kind = "player_all_destroyed", params = [{ player = 0 }] }]]
actions = [{ kind = "defeat" }]
actions_false = []
"#;

#[test]
fn a_maps_scripts_garrison_their_team_in_the_nearest_buildings_and_let_it_out() {
    // Squad, Enemy's troopers A, B and C at x = 2, takes the neutral buildings that capture, near
    // to far from A: Near of 2 at x = 5 takes A and B, Far at x = 8 takes C. The shed at x = 3
    // does not capture, and Hero's bunker at (2, 3) is an enemy's: neither takes one. Inside, the
    // three stay Squad's. Out lets A out of Near, then All lets B and C out, and Flee sends the
    // three along the flight's path (campaign.md, A rider stays its team's; campaign.md, A
    // garrison takes a building its entry captures).
    let mut tree = PackageTree::of(TestMode::Skirmish);
    let map = "test/engine/modes/skirmish/map/field/map.toml";
    tree.edit(map, Edit::Set("victory", "\"scripts\""));
    tree.edit(map, Edit::Append(MAP_PLAYERS));
    tree.edit(map, Edit::Append(SQUAD));
    tree.edit(map, Edit::Append(FLIGHT));
    tree.edit(
        "test/engine/modes/skirmish/data/units.toml",
        Edit::Append(GARRISONS),
    );
    tree.edit(
        "test/engine/modes/skirmish/data/mode.toml",
        Edit::Append(ENTRY),
    );
    tree.edit(
        "test/engine/modes/skirmish/map/field/data.toml",
        Edit::Create(GARRISON),
    );
    let packages = tree.packages();
    let mut fixed = FixedSession::of_map(tree.packages()).start();
    let field = |world: &World, name: &str| {
        let names = packages.data().state.keys();
        let at = names.into_iter().position(|field| field.as_str() == name);
        world.mode_state()[at.unwrap()].clone()
    };
    let unit = |world: &World, name| world.map_unit_named(name).unwrap();
    let riders = |world: &World, name| {
        let entity = world.entity_of(unit(world, name)).unwrap();
        let riders = world.get::<Riders>(entity).unwrap();
        let names = ["A", "B", "C"].map(|rider| (unit(world, rider), rider));
        let named = |id| names.iter().find(|(of, _)| *of == id).unwrap().1;
        riders
            .iter()
            .map(|rider| named(rider.id))
            .collect::<Vec<_>>()
    };
    // Each step is a tick, and the scripts run from tick 0: the trooper walks 1 m a second, 1/30
    // m a tick, from x = 2 to its building's reach, and enters as it reaches it.
    let mut until = |tick: u64| {
        while fixed.next_tick() <= Tick::new(tick) {
            fixed.step();
        }
        let world = fixed.game();
        let kept = field(world, "map_unit_ids");
        (riders(world, "Near"), riders(world, "Far"), kept)
    };
    let all = || StateValue::IntList(vec![0, 1, 2]);
    assert_eq!(until(60), (vec![], vec![], all()));
    assert_eq!(until(61), (vec!["A"], vec![], all()));
    assert_eq!(until(66), (vec!["A", "B"], vec![], all()));
    assert_eq!(until(154), (vec!["A", "B"], vec!["C"], all()));
    // Out, at tick 240, lets A out, and stops Squad, whose B and C, inside, stay its.
    assert_eq!(until(241), (vec!["B"], vec!["C"], all()));
    // All, 60 ticks on, lets the two out.
    assert_eq!(until(301), (vec![], vec![], all()));
    // Flee, 60 ticks on, sends each along the path from its waypoint nearest it, Flee_1.
    until(361);
    let world = fixed.game();
    let goal = |name| {
        let entity = world.entity_of(unit(world, name)).unwrap();
        world
            .get::<Destination>(entity)
            .unwrap()
            .get()
            .map(|at| [at.x, at.z])
    };
    let flee = Some([Num::int(10), Num::int(5)]);
    assert_eq!(["A", "B", "C"].map(goal), [flee; 3]);
}

/// Enemy's troopers A, B and C, the map's units 0 to 2; the neutral shed, Near and Far, 3 to 5;
/// Hero's bunker, 6.
const SQUAD: &str = r#"
[[units]]
unit_type = "trooper"
team = "player_2"
owner = 1
name = "A"
position = [2, 0]

[[units]]
unit_type = "trooper"
team = "player_2"
owner = 1
name = "B"
position = [2, 1]

[[units]]
unit_type = "trooper"
team = "player_2"
owner = 1
name = "C"
position = [2, -1]

[[units]]
unit_type = "shed"
team = "neutral"
position = [3, 0]

[[units]]
unit_type = "bunker"
team = "neutral"
name = "Near"
position = [5, 0]

[[units]]
unit_type = "bunker"
team = "neutral"
name = "Far"
position = [8, 0]

[[units]]
unit_type = "bunker"
team = "player_1"
owner = 0
position = [2, 3]
"#;

/// The action of an entry, and Enemy's team neutral to the neutral side's, as Zero Hour's mode
/// gives each player's team.
pub(crate) const ENTRY: &str = r#"
[actions.enter]
kind = "enter"
range = "1"
targeting = "all"

[[relations]]
relation = "neutral"
teams = ["player_2", "neutral"]
vision = false
"#;

/// A trooper, which walks 1 m a second, and the buildings of 2 riders: a bunker, which takes its
/// riders' side, and a shed, which does not.
const GARRISONS: &str = r#"
[units.trooper]
tags = ["infantry"]
pools = ["life"]
stats = { life = { base = 5 }, move_speed = { base = 1 } }
combat = { on_death = "despawn" }
rides = { size = 1 }
uses = { kind = "use" }

[units.bunker]
tags = ["structure"]
pools = ["life"]
stats = { life = { base = 10 } }
combat = { on_death = "despawn" }
enter = { action = "enter", capacity = 2, counts = "one", capture = true, riders = ["all:infantry"] }

[units.shed]
tags = ["structure"]
pools = ["life"]
stats = { life = { base = 10 } }
combat = { on_death = "despawn" }
enter = { action = "enter", capacity = 2, counts = "one", riders = ["all:infantry"] }
"#;

/// The field's scripts of `a_maps_scripts_garrison_their_team_in_the_nearest_buildings_and_let_
/// it_out`: Squad, Enemy's, of A, B and C; the name A, 0; Garrison, then Out, All and Flee, each
/// on the timer the one before it sets.
const GARRISON: &str = r#"
counters = 3
flags = 0
names = 1
sounds = []
groups = []
teams = [{ name = "Squad", team = "player_2", player = 1, units = [0, 1, 2] }]

[[scripts]]
name = "Garrison"
active = true
one_shot = true
subroutine = false
levels = [true, true, true]
delay_frames = 0
conditions = [[{ kind = "condition_true" }]]
actions = [
    { kind = "team_garrison_nearest_building", params = [{ team = 0 }] },
    { kind = "set_timer", params = [0, 240] },
]
actions_false = []

[[scripts]]
name = "Out"
active = true
one_shot = true
subroutine = false
levels = [true, true, true]
delay_frames = 0
conditions = [[{ kind = "timer_expired", params = [0] }]]
actions = [
    { kind = "named_exit_building", params = [{ name = 0, unit = 0 }] },
    { kind = "team_stop", params = [{ team = 0 }] },
    { kind = "set_timer", params = [1, 60] },
]
actions_false = []

[[scripts]]
name = "All"
active = true
one_shot = true
subroutine = false
levels = [true, true, true]
delay_frames = 0
conditions = [[{ kind = "timer_expired", params = [1] }]]
actions = [
    { kind = "team_exit_all_buildings", params = [{ team = 0 }] },
    { kind = "set_timer", params = [2, 60] },
]
actions_false = []

[[scripts]]
name = "Flee"
active = true
one_shot = true
subroutine = false
levels = [true, true, true]
delay_frames = 0
conditions = [[{ kind = "timer_expired", params = [2] }]]
actions = [{ kind = "team_panic", params = [{ team = 0 }, { path = "flee" }] }]
actions_false = []
"#;

/// The flight's path, Flee_1 to Flee_2.
const FLIGHT: &str = r#"
[[markers]]
name = "w4"
tags = ["waypoint"]
position = [10, 5]
params = { name = "Flee_1", labels = ["flee"], links = ["w5"] }

[[markers]]
name = "w5"
tags = ["waypoint"]
position = [15, 15]
params = { name = "Flee_2", labels = ["flee"] }
"#;
