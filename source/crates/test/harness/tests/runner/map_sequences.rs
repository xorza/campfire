//! The scripts of a map that run after a script for a team or a unit, and what its scripts order a
//! team to do for long, as Zero Hour's rules package's mode runs them, played by a test mode
//! (campaign.md, A script runs after a script; campaign.md, A tunnel guard is the mode's standing
//! order).

use std::fmt::Write;

use bevy_ecs::world::World;
use campfire_common::Tick;
use campfire_harness::{FixedMatch, FixedSession};
use campfire_interaction::Riders;
use campfire_math::Num;
use campfire_mode::internals::ModeWorldInternals;
use campfire_package::ModePackages;
use campfire_script::StateValue;
use campfire_sim::{Position, SimWorld};
use campfire_test_packages::{Edit, PackageTree, TestMode};

use crate::runner::map_scripts::{ENTRY, MAP_PLAYERS};

/// Whom a script runs for after a script: a team, by its instance, or a unit, by its id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Holder {
    Team(i64),
    Unit(i64),
}

/// A script that runs after a script, as the mode's state holds it: its place, how many times it
/// runs again, its next action, and the frame it waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Run {
    holder: Holder,
    script: i64,
    loops: i64,
    step: i64,
    wakes: Option<i64>,
}

/// A match of the field, whose map holds `units` and whose scripts are `scripts`.
pub(crate) struct SequenceMatch {
    packages: ModePackages,
    fixed: FixedMatch,
}

impl SequenceMatch {
    pub(crate) fn start(units: &str, scripts: &str) -> Self {
        let mut tree = PackageTree::of(TestMode::Skirmish);
        let map = "test/engine/modes/skirmish/map/field/map.toml";
        tree.edit(map, Edit::Set("victory", "\"scripts\""));
        for added in [MAP_PLAYERS, WAYS, units] {
            tree.edit(map, Edit::Append(added));
        }
        tree.edit(
            "test/engine/modes/skirmish/data/units.toml",
            Edit::Append(TYPES),
        );
        let mode = "test/engine/modes/skirmish/data/mode.toml";
        tree.edit(mode, Edit::Append(ENTRY));
        tree.edit(mode, Edit::Append(RULES));
        tree.edit(
            "test/engine/modes/skirmish/map/field/data.toml",
            Edit::Create(scripts),
        );
        Self {
            packages: tree.packages(),
            fixed: FixedSession::of_map(tree.packages()).start(),
        }
    }

    /// Plays through `tick`.
    pub(crate) fn play(&mut self, tick: u64) {
        while self.fixed.next_tick() <= Tick::new(tick) {
            self.fixed.step();
        }
    }

    pub(crate) fn world(&self) -> &World {
        self.fixed.game()
    }

    pub(crate) fn ints(&self, name: &str) -> Vec<i64> {
        let names = self.packages.data().state.keys();
        let at = (names.into_iter())
            .position(|field| field.as_str() == name)
            .unwrap();
        match &self.world().mode_state()[at] {
            StateValue::IntList(ints) => ints.clone(),
            other => panic!("{name} is a list of integers, not {other:?}"),
        }
    }

    fn runs(&self) -> Vec<Run> {
        let runs = self.ints("map_runs");
        let (runs, rest) = runs.as_chunks::<6>();
        assert!(rest.is_empty());
        let run = |&[team, unit, script, loops, step, wakes]: &[i64; 6]| Run {
            holder: if unit < 0 {
                Holder::Team(team)
            } else {
                Holder::Unit(unit)
            },
            script,
            loops,
            step,
            wakes: (wakes >= 0).then_some(wakes),
        };
        runs.iter().map(run).collect()
    }

    /// Where the map's unit of the name `name` stands, along `x` and `z`.
    fn at(&self, name: &str) -> [Num; 2] {
        let world = self.world();
        let entity = world
            .entity_of(world.map_unit_named(name).unwrap())
            .unwrap();
        let at = world.get::<Position>(entity).unwrap().get();
        [at.x, at.z]
    }

    fn riders(&self, name: &str) -> usize {
        let world = self.world();
        let entity = world
            .entity_of(world.map_unit_named(name).unwrap())
            .unwrap();
        world.get::<Riders>(entity).unwrap().iter().count()
    }
}

#[test]
fn a_script_runs_after_a_script_for_its_team_and_its_unit() {
    // Squad's Walker walks 1 m to Near at 1/30 m a tick from tick 1, so idles in tick 30's frame;
    // the second script's count goes on then and its run of the third starts: its guard from frame
    // 30 holds the script through 10 frames after it, to frame 41, and its stop lets the rest run
    // at once. The second script's second run starts there too, behind the third, and ends a tick
    // on, as Walker stands at Near. Lone's, which runs by its own, walks 1 m as well.
    let mut play = SequenceMatch::start(WALKERS, &scripts(WALKS));
    let mut counted = |tick| {
        play.play(tick);
        (play.ints("map_counters")[..3].to_vec(), play.runs())
    };
    let run = |holder, script, loops, step, wakes| Run {
        holder,
        script,
        loops,
        step,
        wakes,
    };
    let [squad, lone] = [Holder::Team(0), Holder::Unit(1)];
    let walking = (
        vec![1, 0, 0],
        vec![
            run(squad, 1, 1, 2, None),
            run(squad, 2, 0, 0, None),
            run(lone, 3, 0, 1, None),
        ],
    );
    assert_eq!(counted(0), walking);
    assert_eq!(counted(29), walking);
    let guarding = (
        vec![11, 5, 1],
        vec![run(squad, 2, 0, 2, Some(41)), run(squad, 1, 0, 0, None)],
    );
    assert_eq!(counted(30), guarding);
    assert_eq!(counted(40), guarding);
    let again = (vec![12, 6, 1], vec![run(squad, 1, 0, 2, None)]);
    assert_eq!(counted(41), again);
    assert_eq!(counted(42), (vec![22, 6, 1], vec![]));
    assert_eq!(play.at("Walker"), [Num::int(3), Num::ZERO]);
    assert_eq!(play.at("Lone"), [Num::int(8), Num::int(5)]);
}

#[test]
fn a_script_after_a_script_ends_by_a_stop_and_with_its_unit_and_waits_on_its_riders() {
    // Squad's script counts, guards for 9 frames, so 10 of its pass's, and loops for ever: it
    // counts at frames 0, 10 and 20, and Stop, at frame 25, ends it before its fourth, with Lone's,
    // whose count after its walk never comes, as Mortal's, killed in that frame, never does: its
    // run ends in the next frame, which finds it dead.
    let mut play = SequenceMatch::start(ENDERS, &scripts(ENDS));
    let mut counted = |tick| {
        play.play(tick);
        let holders: Vec<Holder> = play.runs().iter().map(|run| run.holder).collect();
        (play.ints("map_counters")[2..].to_vec(), holders)
    };
    let [squad, guests] = [0, 1].map(Holder::Team);
    let [lone, mortal] = [1, 2].map(Holder::Unit);
    assert_eq!(
        counted(0),
        (vec![1, 0, 0], vec![squad, lone, mortal, guests])
    );
    assert_eq!(
        counted(9),
        (vec![1, 0, 0], vec![squad, lone, mortal, guests])
    );
    assert_eq!(
        counted(10),
        (vec![2, 0, 0], vec![lone, mortal, guests, squad])
    );
    assert_eq!(
        counted(20),
        (vec![3, 0, 0], vec![lone, mortal, guests, squad])
    );
    assert_eq!(counted(25), (vec![3, 0, 0], vec![mortal, guests]));
    assert_eq!(counted(26), (vec![3, 0, 0], vec![guests]));
    // Guest, 2 m from the van, enters 1 m from it, and its script waits while it rides: the van
    // lets it out by the order of frame 100, and the script goes on in the next.
    play.play(100);
    assert_eq!(play.riders("Van"), 1);
    assert_eq!(play.ints("map_counters")[4], 0);
    play.play(101);
    assert_eq!(play.riders("Van"), 0);
    assert_eq!(play.ints("map_counters")[4], 1);
    assert_eq!(play.runs(), []);
}

#[test]
fn a_maps_scripts_load_their_team_in_its_transports_and_have_one_wander() {
    // The truck's room of 2 goes first, though the van, of 1, comes first in the team: A and B ride
    // the truck, C the van, and D finds no room and stands. Walker walks to its place plus (1, 2).
    let mut play = SequenceMatch::start(LOADERS, &scripts(LOADS));
    play.play(200);
    assert_eq!(play.riders("Truck"), 2);
    assert_eq!(play.riders("Van"), 1);
    assert_eq!(play.at("D"), [8, 10].map(Num::int));
    assert_eq!(play.at("Walker"), [3, 2].map(Num::int));
}

#[test]
fn a_tunnel_guard_waits_inside_and_comes_out_by_the_tunnel_nearest_a_foe_of_its_tunnels() {
    // Each 15 frames the guard looks: at 15 it enters East, 2 m off, and waits inside. Foe walks
    // from tick 91 to strike West; the look of frame 195 finds the strike and lets the guard out at
    // West, 10 m from East, to chase Foe for 600 frames; with Foe dead it enters West again.
    let mut play = SequenceMatch::start(TUNNELERS, &scripts(TUNNELS));
    let mut riding = |tick| {
        play.play(tick);
        (
            play.ints("map_tunnel_guards"),
            [play.riders("West"), play.riders("East")],
        )
    };
    let waits = vec![2, -1, 0, 600];
    assert_eq!(riding(15), (waits.clone(), [0, 0]));
    assert_eq!(riding(60), (waits.clone(), [0, 1]));
    assert_eq!(riding(194), (waits.clone(), [0, 1]));
    assert_eq!(riding(195), (vec![2, 3, 195 + 600, 600], [0, 1]));
    assert_eq!(riding(196), (vec![2, 3, 195 + 600, 600], [0, 0]));
    assert_eq!(riding(240), (waits, [1, 0]));
    let world = play.world();
    let foe = world.map_unit_named("Foe").unwrap();
    assert_eq!(world.entity_of(foe), None);
}

/// The waypoints Near and Far, 1 m and 6 m along `x` from the walkers.
const WAYS: &str = r#"
[[markers]]
name = "w4"
tags = ["waypoint"]
position = [3, 0]
params = { name = "Near" }

[[markers]]
name = "w5"
tags = ["waypoint"]
position = [8, 5]
params = { name = "Far" }
"#;

/// A trooper, which walks 1 m a second, 1/30 m a tick; a truck of 2 riders and a van of 1; a tunnel
/// of 2 of its player's network; and a gunner.
const TYPES: &str = r#"
[units.trooper]
tags = ["infantry"]
pools = ["life"]
stats = { life = { base = 5 }, move_speed = { base = 1 } }
combat = { on_death = "despawn" }
rides = { size = 1 }
uses = { kind = "use" }

[units.truck]
tags = ["transport"]
pools = ["life"]
stats = { life = { base = 10 } }
combat = { on_death = "despawn" }
enter = { action = "enter", capacity = 2, riders = ["all:infantry"] }

[units.van]
tags = ["transport"]
pools = ["life"]
stats = { life = { base = 10 } }
combat = { on_death = "despawn" }
enter = { action = "enter", capacity = 1, riders = ["all:infantry"] }

[units.tunnel]
tags = ["tunnel"]
pools = ["life"]
stats = { life = { base = 100 } }
combat = { on_death = "despawn" }
enter = { action = "enter", capacity = 2, riders = ["all:infantry"], network = true }

[units.raider]
tags = ["infantry"]
pools = ["life"]
stats = { life = { base = 5 }, move_speed = { base = 1 }, attack_damage = { base = 5 }, attack_speed = { base = 1 } }
combat = { on_death = "despawn" }
slots = { weapon = ["gun"] }
rides = { size = 1 }
uses = { kind = "use" }
"#;

/// A gun, of 5 damage 1 m off each second, a guard that looks round its place alone, and a wander
/// to 1 m along `x` and 2 m along `z` of its place.
const RULES: &str = r#"
[guard]
inner = "0"
outer = "0"
chase_ms = 0
scan_ms = 500
return_scan_ms = 1000

[wander]
x = [1, 1]
z = [2, 2]

[[slots]]
name = "weapon"

[[slots]]
name = "use"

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

/// Enemy's troopers Walker, of Squad, and Lone, of no team: the map's units 0 and 1.
const WALKERS: &str = r#"
[[units]]
unit_type = "trooper"
team = "player_2"
owner = 1
name = "Walker"
position = [2, 0]

[[units]]
unit_type = "trooper"
team = "player_2"
owner = 1
name = "Lone"
position = [8, 4]
"#;

/// Enemy's troopers Walker, Lone, Mortal and Guest, and its van, the map's units 0 to 4.
const ENDERS: &str = r#"
[[units]]
unit_type = "trooper"
team = "player_2"
owner = 1
name = "Walker"
position = [2, 0]

[[units]]
unit_type = "trooper"
team = "player_2"
owner = 1
name = "Lone"
position = [8, 4]

[[units]]
unit_type = "trooper"
team = "player_2"
owner = 1
name = "Mortal"
position = [2, 6]

[[units]]
unit_type = "trooper"
team = "player_2"
owner = 1
name = "Guest"
position = [-3, 0]

[[units]]
unit_type = "van"
team = "player_2"
owner = 1
name = "Van"
position = [-5, 0]
"#;

/// Enemy's van of 1 and truck of 2, then 4 troopers and Walker, the map's units 0 to 6.
const LOADERS: &str = r#"
[[units]]
unit_type = "van"
team = "player_2"
owner = 1
name = "Van"
position = [10, 8]

[[units]]
unit_type = "truck"
team = "player_2"
owner = 1
name = "Truck"
position = [10, 12]

[[units]]
unit_type = "trooper"
team = "player_2"
owner = 1
name = "A"
position = [10, 10]

[[units]]
unit_type = "trooper"
team = "player_2"
owner = 1
name = "B"
position = [11, 10]

[[units]]
unit_type = "trooper"
team = "player_2"
owner = 1
name = "C"
position = [9, 10]

[[units]]
unit_type = "trooper"
team = "player_2"
owner = 1
name = "D"
position = [8, 10]

[[units]]
unit_type = "trooper"
team = "player_2"
owner = 1
name = "Walker"
position = [2, 0]
"#;

/// Enemy's tunnels West and East and its raider, the map's units 0 to 2, and Hero's raider Foe, 3.
const TUNNELERS: &str = r#"
[[units]]
unit_type = "tunnel"
team = "player_2"
owner = 1
name = "West"
position = [-10, 0]

[[units]]
unit_type = "tunnel"
team = "player_2"
owner = 1
name = "East"
position = [4, 0]

[[units]]
unit_type = "raider"
team = "player_2"
owner = 1
name = "Guard"
position = [2, 0]

[[units]]
unit_type = "raider"
team = "player_1"
owner = 0
name = "Foe"
position = [-10, -4]
"#;

/// A list of scripts of every level, with no conditions but a timer's, each one shot and active, or,
/// `called`, a subroutine, which runs only after a script or by a call.
pub(crate) struct Scripts<'a> {
    pub(crate) teams: &'a str,
    pub(crate) lists: &'a [(Runs, &'a [&'a str])],
}

/// When a script runs.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Runs {
    AtStart,
    /// Once the timer of the counter's place runs out.
    After(usize),
    Called,
}

pub(crate) fn scripts(of: Scripts<'_>) -> String {
    let mut text = format!(
        "counters = 5\nflags = 0\nnames = 6\nsounds = []\ngroups = []\n\
         regards = [[2, 0], [0, 2]]\nteams = [{}]\n",
        of.teams
    );
    for (runs, actions) in of.lists {
        let (called, condition) = match runs {
            Runs::AtStart => (false, "{ kind = \"condition_true\" }".to_owned()),
            Runs::After(timer) => (
                false,
                format!("{{ kind = \"timer_expired\", params = [{timer}] }}"),
            ),
            Runs::Called => (true, "{ kind = \"condition_true\" }".to_owned()),
        };
        let actions: Vec<String> = (actions.iter())
            .map(|action| {
                let (kind, params) = action.split_once(' ').unwrap();
                format!("{{ kind = \"{kind}\", params = [{params}] }}")
            })
            .collect();
        write!(
            text,
            "\n[[scripts]]\nname = \"Script\"\nactive = true\none_shot = {}\nsubroutine = {called}\n\
             levels = [true, true, true]\ndelay_frames = 0\nconditions = [[{condition}]]\n\
             actions = [{}]\nactions_false = []\n",
            !called,
            actions.join(", ")
        )
        .unwrap();
    }
    text
}

/// Squad, of Walker, runs the second script twice, the third after the first run, and Lone the fourth.
const WALKS: Scripts<'_> = Scripts {
    teams: r#"{ name = "Squad", team = "player_2", player = 1, units = [0] }"#,
    lists: &[
        (
            Runs::AtStart,
            &[
                "team_execute_sequential_script_looping { team = 0 }, { script = 1 }, 2",
                "team_execute_sequential_script { team = 0 }, { script = 2 }",
                "unit_execute_sequential_script { name = 0, unit = 1 }, { script = 3 }",
            ],
        ),
        (
            Runs::Called,
            &[
                "increment_counter 1, 0",
                r#"move_team_to { this = "team" }, { waypoint = 0 }"#,
                "increment_counter 10, 0",
            ],
        ),
        (
            Runs::Called,
            &[
                "set_counter 1, 5",
                r#"team_guard_for_framecount { this = "team" }, 10"#,
                r#"team_stop { this = "team" }"#,
                "set_counter 1, 6",
            ],
        ),
        (
            Runs::Called,
            &[
                r#"move_named_unit_to { this = "unit" }, { waypoint = 1 }"#,
                "set_counter 2, 1",
            ],
        ),
    ],
};

/// Scripts that are stopped, end with their unit, and wait on riders.
const ENDS: Scripts<'_> = Scripts {
    teams: r#"{ name = "Squad", team = "player_2", player = 1, units = [0] }, { name = "Guests", team = "player_2", player = 1, units = [3] }"#,
    lists: &[
        (
            Runs::AtStart,
            &[
                "team_execute_sequential_script_looping { team = 0 }, { script = 3 }, 0",
                "unit_execute_sequential_script { name = 0, unit = 1 }, { script = 4 }",
                "unit_execute_sequential_script { name = 1, unit = 2 }, { script = 5 }",
                "team_execute_sequential_script { team = 1 }, { script = 6 }",
                "set_timer 0, 25",
                "set_timer 1, 100",
            ],
        ),
        (
            Runs::After(0),
            &[
                "team_stop_sequential_script { team = 0 }",
                "unit_stop_sequential_script { name = 0, unit = 1 }",
                "named_kill { name = 1, unit = 2 }",
            ],
        ),
        (Runs::After(1), &["named_exit_all { name = 2, unit = 4 }"]),
        (
            Runs::Called,
            &[
                "increment_counter 1, 2",
                r#"team_guard_for_framecount { this = "team" }, 9"#,
                r#"team_stop { this = "team" }"#,
            ],
        ),
        (
            Runs::Called,
            &[
                r#"move_named_unit_to { this = "unit" }, { waypoint = 0 }"#,
                "increment_counter 1, 3",
            ],
        ),
        (
            Runs::Called,
            &[
                r#"move_named_unit_to { this = "unit" }, { waypoint = 0 }"#,
                "increment_counter 10, 3",
            ],
        ),
        (
            Runs::Called,
            &[
                r#"team_enter_named { this = "team" }, { name = 2, unit = 4 }"#,
                r#"team_wait_for_not_contained_all { this = "team" }"#,
                "set_counter 4, 1",
            ],
        ),
    ],
};

/// Squad loads its transports, and Walkers, of Walker, wanders.
const LOADS: Scripts<'_> = Scripts {
    teams: r#"{ name = "Squad", team = "player_2", player = 1, units = [0, 1, 2, 3, 4, 5] }, { name = "Walkers", team = "player_2", player = 1, units = [6] }"#,
    lists: &[(
        Runs::AtStart,
        &[
            "team_load_transports { team = 0 }",
            "team_wander_in_place { team = 1 }",
        ],
    )],
};

/// Squad, of Guard, guards by its tunnels, and Foe strikes the western.
const TUNNELS: Scripts<'_> = Scripts {
    teams: r#"{ name = "Squad", team = "player_2", player = 1, units = [2] }"#,
    lists: &[
        (
            Runs::AtStart,
            &[
                "team_guard_in_tunnel_network { team = 0 }, 600",
                "set_timer 0, 90",
            ],
        ),
        (
            Runs::After(0),
            &["named_attack_named { name = 0, unit = 3 }, { name = 1, unit = 0 }"],
        ),
    ],
};
