//! The teams a map's computer side builds and recruits, as Zero Hour's rules package's mode plays
//! them, played by a test mode (campaign.md, A side builds and recruits its teams).

use campfire_actions::ActionTarget;
use campfire_capabilities::Order;
use campfire_common::{PlayerSlot, Tick};
use campfire_harness::{FixedMatch, FixedSession, MatchUnits};
use campfire_math::Num;
use campfire_mode::internals::ModeWorldInternals;
use campfire_orders::{OrdersDirective, StanceId, UnitStance};
use campfire_package::ModePackages;
use campfire_protocol::ServerInput;
use campfire_script::StateValue;
use campfire_sim::{Position, SimWorld, StableId};
use campfire_test_packages::{Edit, PackageTree, TestMode};
use campfire_units::{Dead, Units};
use campfire_values::{NameId, UnitType};

use crate::runner::map_scripts::MAP_PLAYERS;

/// Enemy's barracks, Barracks, the map's unit 0, which stands at its build list's one entry; its
/// troopers Idle, 1, 10 m north of Home, and Kept, 2, beside it, which no team recruits; and the
/// waypoint Home.
const UNITS: &str = r#"
[[units]]
unit_type = "barracks"
team = "player_2"
owner = 1
name = "Barracks"
position = [6, -4]

[[units]]
unit_type = "trooper"
team = "player_2"
owner = 1
name = "Idle"
position = [0, -8]

[[units]]
unit_type = "trooper"
team = "player_2"
owner = 1
name = "Kept"
position = [-4, -8]
params = { modifiers = ["unrecruitable"] }

[[markers]]
name = "home"
tags = ["waypoint"]
position = [0, -18]
params = { name = "Home" }
"#;

/// A trooper that walks 1 m a second, and a barracks that trains one.
const TYPES: &str = r#"
[units.trooper]
pools = ["life"]
stats = { life = { base = 5 }, move_speed = { base = 1 } }
combat = { on_death = "despawn" }

[units.barracks]
tags = ["structure"]
pools = ["life"]
stats = { life = { base = 10 } }
combat = { on_death = "despawn" }
collision = { box = ["1", "1"] }
production = { queue = 2 }
slots = { command = ["train_trooper"] }
"#;

/// The barracks' slot, its train of a trooper for 30 of the 100 money each player starts with, in
/// a second, and the modifier of a unit no team recruits.
const RULES: &str = r#"
[[slots]]
name = "command"

[actions.train_trooper]
name = "action-train-trooper"
kind = "train"
targeting = "none"
unit_type = "trooper"
windup_ms = 1000
cost = { money = 30 }

[modifiers.unrecruitable]
tags = ["unrecruitable"]
"#;

/// Enemy's troopers Posted, the map's unit 3, on Guards, and Elite, 4, on Elite.
const GUARDS: &str = r#"
[[units]]
unit_type = "trooper"
team = "player_2"
owner = 1
name = "Posted"
position = [4, -8]

[[units]]
unit_type = "trooper"
team = "player_2"
owner = 1
name = "Elite"
position = [8, -8]
"#;

/// Guards, of Posted, at priority 1, whose units no team recruits, which a success raises by 4 and
/// a failure lowers by 2, and Elite, of Elite, at priority 9, whose units a team of a higher
/// priority may recruit.
const GUARD_TEAMS: &str = ", { name = \"Guards\", team = \"player_2\", player = 1, units = [3], \
     ai = { priority = 1, rise = 4, fall = 2, most_instances = 1 } }, { name = \"Elite\", \
     team = \"player_2\", player = 1, units = [4], \
     ai = { priority = 9, recruitable = true, most_instances = 1 } }";

/// Pair, Enemy's team of one trooper, of no home, at priority 3, which Wanted lets its side build;
/// and Empty, of no unit type, at priority 2, which Wanted calls for too.
const PAIR: &str = ", { name = \"Pair\", team = \"player_2\", player = 1, units = [], \
     members = [{ unit_type = \"trooper\", least = 1, most = 1 }], \
     ai = { priority = 3, condition = 1, most_instances = 1 } }, { name = \"Empty\", \
     team = \"player_2\", player = 1, units = [], \
     ai = { priority = 2, condition = 1, most_instances = 1 } }";

/// Enemy's own team, of the mood alert.
const OWN: &str = ", { name = \"teamEnemy\", team = \"player_2\", player = 1, units = [], \
     kept = true, stance = \"alert\" }";

/// The field's scripts and Enemy's teams of a match.
#[derive(Debug, Clone, Copy)]
struct Field<'a> {
    /// What its script runs in the first frame.
    actions: &'a str,
    /// The troopers Squad's build requires, of 2 at least at most.
    least: u32,
    /// The frames Squad's build may take, none for no end.
    idle_frames: Option<u32>,
    /// Whether Guards and Elite stand on the map.
    guards: bool,
    /// Whether Squad's home is Home, else none.
    home: bool,
    /// The keys of Squad's AI past its priority, home and build's time.
    squad: &'a str,
    /// The places of the map's units on Squad.
    squad_units: &'a str,
    /// Whether Pair stands among Enemy's teams, after Guards and Elite.
    pair: bool,
    /// Whether Enemy's own team, of the mood alert, stands among its teams, last.
    own: bool,
    /// What Wanted, the script of no run of its own whose conditions hold, runs.
    wanted: &'a str,
}

impl Default for Field<'_> {
    fn default() -> Self {
        Self {
            actions: "",
            least: 1,
            idle_frames: None,
            guards: false,
            home: true,
            squad: "",
            squad_units: "[]",
            pair: false,
            own: false,
            wanted: "",
        }
    }
}

impl Field<'_> {
    /// Its scripts, Start, which runs `actions` in its first frame, and Wanted, inactive, whose
    /// conditions hold, which runs `wanted`, and of its counter; Squad, Enemy's team of troopers,
    /// `least` required, at priority 5, whose build takes at most `idle_frames` frames, of home
    /// Home where it holds one, and of the keys `squad`; Guards and Elite where it holds them;
    /// Pair where it holds it; and Enemy's build list of Barracks and a barracks yet to build at
    /// (-6, -18), whose middle is (0, -11), and its AI's values: its recruits come from within
    /// 100 m, and its team timer runs 10 s, halved above 1000 money and doubled below 50, and it
    /// builds a team once it holds half its cost.
    fn data(self) -> String {
        let Self {
            actions,
            least,
            idle_frames,
            guards,
            home,
            squad,
            squad_units,
            pair,
            own,
            wanted,
        } = self;
        let frames =
            idle_frames.map_or(String::new(), |frames| format!(", idle_frames = {frames}"));
        let most = least.max(2);
        let guards = if guards { GUARD_TEAMS } else { "" };
        let pair = if pair { PAIR } else { "" };
        let own = if own { OWN } else { "" };
        let home = if home { ", home = 0" } else { "" };
        format!(
            "counters = 1\nflags = 0\nnames = 0\nsounds = []\ngroups = []\n\
         teams = [{{ name = \"Squad\", team = \"player_2\", player = 1, units = {squad_units}, \
         members = [{{ unit_type = \"trooper\", least = {least}, most = {most} }}], \
         ai = {{ priority = 5{home}{frames}{squad} }} }}{guards}{pair}{own}]\n\n\
         [ai]\nvalues = {{ rebuild_delay_s = 1, recruit_radius = \"100\", team_s = \"10\", \
         wealthy = \"1000\", poor = \"50\", teams_wealthy_rate = \"2\", \
         teams_poor_rate = \"0.5\", team_resources_to_start = \"0.5\" }}\nbases = [\
         {{ player = 1, unit_type = \"barracks\", point = [6, -4], angle = 0, unit = 0 }}, \
         {{ player = 1, unit_type = \"barracks\", point = [-6, -18], angle = 0 }}]\n\n\
         [[scripts]]\nname = \"Start\"\nactive = true\none_shot = true\nsubroutine = false\n\
         levels = [true, true, true]\ndelay_frames = 0\n\
         conditions = [[{{ kind = \"condition_true\" }}]]\nactions = [{actions}]\n\
         actions_false = []\n\n\
         [[scripts]]\nname = \"Wanted\"\nactive = false\none_shot = false\nsubroutine = false\n\
         levels = [true, true, true]\ndelay_frames = 0\n\
         conditions = [[{{ kind = \"condition_true\" }}]]\nactions = [{wanted}]\n\
         actions_false = []\n"
        )
    }
}

/// `BUILD_TEAM` of Squad.
const BUILD: &str = "{ kind = \"build_team\", params = [{ team = 0 }] }";
/// Squad's keys of a team Wanted lets its side build, one at a time.
const WANTED: &str = ", condition = 1, most_instances = 1";
/// `PLAYER_ENABLE_UNIT_CONSTRUCTION` of Enemy.
const ALLOW: &str = "{ kind = \"player_enable_unit_construction\", params = [{ player = 1 }] }";

/// A match of the field, whose scripts run `actions` first.
struct TeamMatch {
    packages: ModePackages,
    fixed: FixedMatch,
}

impl TeamMatch {
    fn start(field: Field<'_>) -> Self {
        let mut tree = PackageTree::of(TestMode::Skirmish);
        let map = "test/engine/modes/skirmish/map/field/map.toml";
        tree.edit(map, Edit::Set("victory", "\"scripts\""));
        let guards = if field.guards { GUARDS } else { "" };
        for added in [MAP_PLAYERS, UNITS, guards] {
            tree.edit(map, Edit::Append(added));
        }
        tree.edit(
            "test/engine/modes/skirmish/data/units.toml",
            Edit::Append(TYPES),
        );
        tree.edit(
            "test/engine/modes/skirmish/data/mode.toml",
            Edit::Append(RULES),
        );
        tree.edit(
            "test/engine/modes/skirmish/locale/en.ftl",
            Edit::Append("action-train-trooper = Train a trooper\n"),
        );
        tree.edit(
            "test/engine/modes/skirmish/map/field/data.toml",
            Edit::Create(&field.data()),
        );
        Self {
            packages: tree.packages(),
            fixed: FixedSession::of_map(tree.packages()).start(),
        }
    }

    /// Plays through `tick`.
    fn play(&mut self, tick: u64) {
        while self.fixed.next_tick() <= Tick::new(tick) {
            self.fixed.step();
        }
    }

    /// The mode's state field `name`, a list of integers.
    fn ints(&self, name: &str) -> Vec<i64> {
        let names = self.packages.data().state.keys();
        let at = (names.into_iter())
            .position(|field| field.as_str() == name)
            .unwrap();
        let StateValue::IntList(ints) = &self.fixed.game().mode_state()[at] else {
            panic!("{name} is a list of integers");
        };
        ints.clone()
    }

    /// The stable id of the map's unit of the name `name`.
    fn id(&self, name: &str) -> i64 {
        let id = self.fixed.game().map_unit_named(name).unwrap();
        i64::try_from(u64::from(id)).unwrap()
    }

    /// The ids of Enemy's living troopers, rising.
    fn troopers(&self) -> Vec<i64> {
        let trooper = Units::type_named(self.fixed.game(), "trooper").unwrap();
        let mut ids: Vec<i64> = (MatchUnits::of(self.fixed.game()).all())
            .filter(|(_, unit)| {
                unit.get::<UnitType>() == Some(&trooper) && !unit.contains::<Dead>()
            })
            .map(|(id, _)| i64::try_from(u64::from(id)).unwrap())
            .collect();
        ids.sort_unstable();
        ids
    }

    /// Where the unit of the id `id` stands.
    fn point(&self, id: i64) -> [Num; 2] {
        let units = MatchUnits::of(self.fixed.game());
        let (_, unit) = (units.all())
            .find(|(each, _)| i64::try_from(u64::from(*each)).unwrap() == id)
            .unwrap();
        let at = unit.get::<Position>().unwrap().get();
        [at.x, at.z]
    }
}

#[test]
fn a_recruit_takes_its_players_units_of_no_team_but_the_unrecruitable_and_starts_at_its_home() {
    // Frame 0's `RECRUIT_TEAM` of Squad, radius 0 the whole map, takes Idle, Kept unrecruitable,
    // into a new inactive instance, ready at once, and sends it home, 10 m at 1 m a second. The
    // team starts once Idle idles there, past frame 300, and the queue empties.
    let recruit = "{ kind = \"recruit_team\", params = [{ team = 0 }, 0] }";
    let mut play = TeamMatch::start(Field {
        actions: recruit,
        ..Field::default()
    });
    let idle = play.id("Idle");
    play.play(0);
    assert_eq!(play.ints("map_unit_ids"), [idle]);
    assert_eq!(play.ints("map_team_starts"), [0, 1]);
    assert_eq!(play.ints("map_team_slots"), [0, 1]);
    assert_eq!(play.ints("map_team_states"), [0]);
    assert_eq!(play.ints("map_ai_queue"), [0, 0, 1, 0, 0, -1, 0]);
    play.play(280);
    assert_eq!(play.ints("map_team_states"), [0]);
    play.play(330);
    assert_eq!(play.ints("map_team_states"), [1]);
    assert_eq!(play.ints("map_ai_queue"), Vec::<i64>::new());
    assert_eq!(play.point(idle), [Num::ZERO, Num::int(-18)]);
    // Of no home, Squad gathers Idle at the middle of Enemy's build list, 3 m off.
    let mut play = TeamMatch::start(Field {
        actions: recruit,
        home: false,
        ..Field::default()
    });
    play.play(150);
    assert_eq!(play.ints("map_team_states"), [1]);
    assert_eq!(play.point(idle), [Num::ZERO, Num::int(-11)]);
}

#[test]
fn a_recruit_passes_teams_of_its_priority_or_above_and_those_closed_until_a_script_opens_them() {
    // The first `RECRUIT_TEAM` of Squad takes Idle alone: Guards lets none of its units go, Elite
    // stands above Squad's priority, and Kept is unrecruitable. Once a script opens Guards, the
    // second takes Posted into a second instance of Squad, the newest, ahead of the first, as Idle
    // stands on the first, inactive; Guards' instance, left empty, goes as the frame ends.
    let recruit = "{ kind = \"recruit_team\", params = [{ team = 0 }, 0] }";
    let open = "{ kind = \"team_available_for_recruitment\", params = [{ team = 1 }, true] }";
    let actions = format!("{recruit}, {open}, {recruit}");
    let mut play = TeamMatch::start(Field {
        actions: recruit,
        guards: true,
        ..Field::default()
    });
    let [idle, posted, elite] = ["Idle", "Posted", "Elite"].map(|name| play.id(name));
    play.play(0);
    assert_eq!(play.ints("map_unit_ids"), [idle, posted, elite]);
    assert_eq!(play.ints("map_team_starts"), [0, 1, 2, 3]);
    assert_eq!(play.ints("map_team_slots"), [0, 1, 2, 3]);
    let mut play = TeamMatch::start(Field {
        actions: &actions,
        guards: true,
        ..Field::default()
    });
    play.play(0);
    assert_eq!(play.ints("map_unit_ids"), [posted, idle, elite]);
    assert_eq!(play.ints("map_team_starts"), [0, 1, 2, 3]);
    assert_eq!(play.ints("map_team_slots"), [0, 2, 2, 3]);
    assert_eq!(play.ints("map_team_states"), [0, 0, 1]);
    assert_eq!(
        play.ints("map_ai_queue"),
        [0, 0, 1, 0, 0, -1, 0, 1, 0, 1, 0, 0, -1, 0]
    );
}

#[test]
fn a_build_waits_for_its_sides_units_then_recruits_what_it_can_and_trains_the_rest() {
    // Frame 0's first `BUILD_TEAM` finds Enemy's units barred and queues nothing; once allowed,
    // the second queues Squad's orders, its trooper required, then the one more it may hold, and
    // its side's pass of the same frame recruits Idle into the first, sends it home, and orders
    // Barracks to train the second, which pays for it. The trooper it trains a second on joins
    // Squad, whose orders are then all built, so it is ready, and starts once both idle at home.
    // Of 25 money, short of a trooper's 30 but past half Squad's cost of 1.5 troopers, 22, Barracks
    // is Squad's factory still, as `AIPlayer::findFactory` counts no cost: as the side's timer
    // ends at frame 1, Wanted's conditions build Squad, which recruits Idle, and its second order
    // waits for the money, ordering no train it would refuse (04-capabilities/production.md, A
    // computer side's team waits for its money).
    let actions = format!("{BUILD}, {ALLOW}, {BUILD}");
    let mut play = TeamMatch::start(Field {
        actions: &actions,
        ..Field::default()
    });
    let idle = play.id("Idle");
    play.play(0);
    assert_eq!(play.ints("map_team_slots"), [0, 1]);
    assert_eq!(play.ints("map_unit_ids"), [idle]);
    let barracks = play.id("Barracks");
    // Squad's instance 0, queued at 0, not ready, a script's, no reinforcement; its required order
    // of member 0 needs 1 and has it; its other needs 1 and trains at Barracks, ordered at 0.
    assert_eq!(
        play.ints("map_ai_queue"),
        [
            0, 0, 0, 1, 0, -1, 2, 0, 1, 1, 1, -1, -1, 0, 0, 1, 0, barracks, 0
        ]
    );
    play.play(60);
    let troopers = play.troopers();
    let [_, _, trained] = troopers[..] else {
        panic!("a third trooper: {troopers:?}");
    };
    assert_eq!(play.ints("map_unit_ids"), [idle, trained]);
    assert_eq!(play.ints("map_team_states"), [0]);
    assert_eq!(play.ints("map_ai_queue")[..3], [0, 0, 1]);
    play.play(900);
    assert_eq!(play.ints("map_team_states"), [1]);
    assert_eq!(play.ints("map_ai_queue"), Vec::<i64>::new());
    let poor = "{ kind = \"player_set_money\", params = [{ player = 1 }, 25] }";
    let actions = format!("{poor}, {ALLOW}");
    let mut play = TeamMatch::start(Field {
        actions: &actions,
        squad: WANTED,
        ..Field::default()
    });
    play.play(60);
    assert_eq!(
        play.ints("map_ai_queue"),
        [0, 1, 0, 0, 0, -1, 2, 0, 1, 1, 1, -1, -1, 0, 0, 1, 0, -1, -1]
    );
    assert_eq!(play.troopers().len(), 2);
    assert_eq!(play.ints("map_unit_ids"), [idle]);
}

#[test]
fn a_build_past_its_time_short_of_its_least_gives_its_units_back_and_drops_its_instance() {
    // Squad now needs 3 troopers, and its build may take 10 frames. Of Enemy's 30 money Barracks
    // trains one, and Idle is recruited: 2 of the 3, the one training counted. Past the 10 frames
    // the build disbands: Idle goes back to its player's own team, the instance goes, and the
    // trooper trained after joins none.
    let money = "{ kind = \"player_set_money\", params = [{ player = 1 }, 30] }";
    let actions = format!("{money}, {ALLOW}, {BUILD}");
    let mut play = TeamMatch::start(Field {
        actions: &actions,
        least: 3,
        idle_frames: Some(10),
        ..Field::default()
    });
    let idle = play.id("Idle");
    let barracks = play.id("Barracks");
    play.play(0);
    assert_eq!(play.ints("map_unit_ids"), [idle]);
    assert_eq!(
        play.ints("map_ai_queue"),
        [0, 0, 0, 1, 0, -1, 1, 0, 1, 3, 1, barracks, 0]
    );
    play.play(10);
    assert_eq!(play.ints("map_team_slots"), [0, 1]);
    play.play(11);
    assert_eq!(play.ints("map_ai_queue"), Vec::<i64>::new());
    assert_eq!(play.ints("map_team_slots"), [0, 0]);
    assert_eq!(play.ints("map_team_starts"), [0]);
    assert_eq!(play.ints("map_unit_ids"), Vec::<i64>::new());
    play.play(60);
    assert_eq!(play.troopers().len(), 3);
    assert_eq!(play.ints("map_unit_ids"), Vec::<i64>::new());
}

#[test]
fn a_side_builds_the_team_of_the_highest_priority_its_conditions_call_for_as_its_timer_ends() {
    // Enemy's units allowed at frame 0, its team timer of 2 frames ends at frame 1, when Wanted's
    // conditions hold for Squad, at priority 5, and Pair, at 3: Squad is built, behind the queue,
    // and recruits Idle and trains its other, and the timer runs again, 10 s at 100 money. At its
    // end Squad holds its most instances, so Pair is built; Empty never is, as no idle factory
    // trains a unit of its, as `AIPlayer::isPossibleToBuildTeam` finds none.
    let field = Field {
        actions: ALLOW,
        squad: WANTED,
        pair: true,
        ..Field::default()
    };
    let mut play = TeamMatch::start(field);
    let barracks = play.id("Barracks");
    play.play(0);
    assert_eq!(play.ints("map_ai_queue"), Vec::<i64>::new());
    assert_eq!(play.ints("map_ai_timer")[1], 1);
    play.play(1);
    // Squad's instance 0, queued at 1, its side's, as the build of a script's.
    assert_eq!(
        play.ints("map_ai_queue"),
        [
            0, 1, 0, 0, 0, -1, 2, 0, 1, 1, 1, -1, -1, 0, 0, 1, 0, barracks, 1
        ]
    );
    assert_eq!(play.ints("map_ai_timer")[1], 1 + 300);
    play.play(300);
    assert_eq!(play.ints("map_team_slots"), [0, 1, 1, 1]);
    play.play(301);
    assert_eq!(play.ints("map_team_slots"), [0, 1, 2, 2]);
    play.play(1200);
    assert_eq!(play.ints("map_team_slots"), [0, 1, 2, 2]);
    // Above 1000 money the timer halves, 150 frames; below 50 it doubles, 600.
    for (money, frames) in [(2000, 150), (30, 600)] {
        let money =
            format!("{{ kind = \"player_set_money\", params = [{{ player = 1 }}, {money}] }}");
        let actions = format!("{money}, {ALLOW}");
        let mut play = TeamMatch::start(Field {
            actions: &actions,
            ..field
        });
        play.play(1);
        assert_eq!(play.ints("map_team_slots"), [0, 1, 1, 1]);
        assert_eq!(play.ints("map_ai_timer")[1], 1 + frames);
    }
}

#[test]
fn a_teams_priority_rises_by_its_success_and_falls_by_its_failure() {
    // Guards, at 1, rises 4 twice and falls 2: 7; Squad and Elite keep 5 and 9.
    let rise = "{ kind = \"team_increase_priority\", params = [{ team = 1 }] }";
    let fall = "{ kind = \"team_decrease_priority\", params = [{ team = 1 }] }";
    let actions = format!("{rise}, {rise}, {fall}");
    let mut play = TeamMatch::start(Field {
        actions: &actions,
        guards: true,
        ..Field::default()
    });
    play.play(0);
    assert_eq!(play.ints("map_ai_priority"), [5, 1 + 4 + 4 - 2, 9]);
}

#[test]
fn a_team_whose_conditions_act_runs_their_actions_as_it_is_built_and_starts_once_one_idles() {
    // A script's build of Squad runs Wanted's actions for it once, as it is queued, which count 1.
    // Neither member idles while it builds, as each walks home, so they run no more; and Squad
    // starts once Idle idles home, past frame 300, where Squad of no actions waits for its trained
    // trooper too, 15 m from Barracks.
    let actions = format!("{ALLOW}, {BUILD}");
    let count = "{ kind = \"increment_counter\", params = [1, 0] }";
    let field = Field {
        actions: &actions,
        squad: ", condition = 1, acts = true, most_instances = 1",
        wanted: count,
        ..Field::default()
    };
    let mut play = TeamMatch::start(field);
    play.play(0);
    assert_eq!(play.ints("map_counters"), [1]);
    play.play(280);
    assert_eq!(play.ints("map_counters"), [1]);
    assert_eq!(play.ints("map_team_states"), [0]);
    play.play(330);
    assert_eq!(play.ints("map_team_states"), [1]);
    assert_eq!(play.ints("map_counters"), [1]);
    let mut play = TeamMatch::start(Field {
        squad: WANTED,
        ..field
    });
    play.play(330);
    assert_eq!(play.ints("map_team_states"), [0]);
}

#[test]
fn a_team_that_reinforces_itself_takes_a_unit_short_of_its_most_ahead_of_any_build() {
    // Squad holds Idle and may hold 2 troopers, so as Enemy's timer ends at frame 1 it is no team
    // to build, but one to reinforce: of no unit to recruit, Barracks trains one, ahead of the
    // queue, and the timer stays ended. The trooper trained joins Squad and walks to Idle.
    let mut play = TeamMatch::start(Field {
        actions: ALLOW,
        home: false,
        squad: ", condition = 1, most_instances = 1, reinforces = true",
        squad_units: "[1]",
        ..Field::default()
    });
    let idle = play.id("Idle");
    let barracks = play.id("Barracks");
    play.play(1);
    // Squad's instance 0, queued at 1, a reinforcement of no unit yet, its one trooper required.
    assert_eq!(
        play.ints("map_ai_queue"),
        [0, 1, 0, 0, 1, -1, 1, 0, 1, 1, 0, barracks, 1]
    );
    assert_eq!(play.ints("map_ai_timer")[1], 1);
    play.play(60);
    let troopers = play.troopers();
    let [_, _, trained] = troopers[..] else {
        panic!("a third trooper: {troopers:?}");
    };
    assert_eq!(play.ints("map_ai_queue"), Vec::<i64>::new());
    assert_eq!(play.ints("map_unit_ids"), [idle, trained]);
    assert_eq!(play.ints("map_team_slots"), [0, 1]);
    assert_eq!(play.ints("map_ai_timer")[1], 1);
}

#[test]
fn a_unit_its_side_trains_holds_its_own_teams_mood_as_it_comes_out() {
    // Enemy's own team is of the mood alert. Enemy's order trains a trooper at Barracks in a
    // second, of no team queued: it comes out on the own team, which no script names, and holds
    // its mood, the rules package's stance alert, the second of their names in order
    // (campaign.md, A unit's mood is a stance).
    let mut play = TeamMatch::start(Field {
        own: true,
        ..Field::default()
    });
    let barracks = play.fixed.game().map_unit_named("Barracks").unwrap();
    let train = OrdersDirective::Slot {
        slot: 0,
        target: ActionTarget::None,
    };
    let payload = Order::payload(&[Order::one(barracks, train)]);
    let order = ServerInput::Bot {
        player_slot: PlayerSlot::new(1),
        payload: &payload,
    };
    play.fixed.serve(order).unwrap();
    play.play(60);
    let troopers = play.troopers();
    let [idle, _, trained] = troopers[..] else {
        panic!("a third trooper: {troopers:?}");
    };
    let stance = |id: i64| {
        let game = play.fixed.game();
        let unit = game.entity_of(StableId::from_int(id).unwrap()).unwrap();
        game.get::<UnitStance>(unit).map(|stance| stance.id)
    };
    assert_eq!(stance(trained), Some(StanceId::at(1)));
    assert_eq!(stance(idle), None);
}
