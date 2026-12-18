//! A map's own scripts, as Zero Hour's rules package's mode runs them, played by a test mode
//! (09-zero-hour.md, A map's scripts run as its mode's).

use bevy_ecs::world::World;
use campfire_common::StableNumber;
use campfire_harness::FixedSession;
use campfire_math::Num;
use campfire_mode::internals::ModeWorldInternals;
use campfire_mode::{MatchEnd, MatchResult, ModeWorld};
use campfire_script::StateValue;
use campfire_sim::{SimWorld, StableId};
use campfire_test_packages::{Edit, PackageTree, TestMode};
use campfire_units::{Destination, UnitsWorld};
use campfire_values::{Relation, Relations, Team};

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
    // waypoint nearest it, Road_1, 5 m off: Tank walks to Road_1, and Lead, at Road_1, keeps its
    // offset from the pair's middle at (0, −12.5), so walks to 2.5 m short of Road_2
    // (04-capabilities/navigation.md, Formation only away from the group). Two frames on, Halt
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
    // Raiders' Tank joined Convoy after Lead: Convoy holds the two, Raiders none.
    let [lead, tank] = ids[..] else {
        panic!("Tank and Lead are kept: {ids:?}");
    };
    let (lead, tank) = (id(lead), id(tank));
    assert_eq!(
        field(world, "map_team_starts"),
        StateValue::IntList(vec![0, 0, 2])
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
    assert_eq!(
        goal(world, lead),
        Some([Num::ZERO, Num::int(12) + Num::HALF])
    );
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
        field(world, "map_counters"),
        StateValue::IntList(vec![-1, -1, 9, -1])
    );
}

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
const MAP_PLAYERS: &str = r#"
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
