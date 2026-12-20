//! The bases of a map's sides the mode plays, as Zero Hour's rules package's mode builds them by
//! their build lists, played by a test mode (campaign.md, A side builds by its build list).

use campfire_actions::ActionTarget;
use campfire_capabilities::Order;
use campfire_common::{PlayerSlot, Tick};
use campfire_harness::{FixedMatch, FixedSession, MatchUnits};
use campfire_math::Num;
use campfire_mode::internals::ModeWorldInternals;
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_protocol::ServerInput;
use campfire_script::StateValue;
use campfire_sim::Position;
use campfire_test_packages::{Edit, PackageTree, TestMode};
use campfire_units::{Dead, Units};
use campfire_values::UnitType;

use crate::runner::map_scripts::MAP_PLAYERS;

/// Enemy's builder, Builder, the map's unit 0; its shed, Old, 1, which stands at the start of the
/// first entry of its build list; and its yard, Yard, 2.
const UNITS: &str = r#"
[[units]]
unit_type = "builder"
team = "player_2"
owner = 1
name = "Builder"
position = [0, -10]

[[units]]
unit_type = "shed"
team = "player_2"
owner = 1
name = "Old"
position = [3, -10]

[[units]]
unit_type = "yard"
team = "player_2"
owner = 1
name = "Yard"
position = [10, 10]
"#;

/// A builder, a dozer, that walks 1 m a second, sees 20 m, as a build's place must be seen, and
/// builds a shed, a box of 1 m, within 1 m in 0.1 s; and a yard that trains a builder.
const TYPES: &str = r#"
[units.builder]
tags = ["dozer"]
pools = ["life"]
stats = { life = { base = 5 }, move_speed = { base = 1 } }
combat = { on_death = "despawn" }
slots = { command = ["build_shed"] }
vision = { sight_range = "20" }

[units.shed]
tags = ["structure"]
pools = ["life"]
stats = { life = { base = 10 } }
combat = { on_death = "despawn" }
collision = { box = ["1", "1"] }

[units.yard]
tags = ["structure"]
pools = ["life"]
stats = { life = { base = 10 } }
combat = { on_death = "despawn" }
collision = { box = ["1", "1"] }
production = { queue = 1 }
slots = { command = ["train_builder"] }
"#;

/// The builder's slot, its build, and the yard's train of a builder in a second.
const RULES: &str = r#"
[[slots]]
name = "command"

[actions.build_shed]
name = "action-build-shed"
kind = "build"
range = "1"
windup_ms = 100
targeting = "point"
unit_type = "shed"
construct = "builder"
start = "order"
start_life = "0.5"

[actions.train_builder]
name = "action-train-builder"
kind = "train"
targeting = "none"
unit_type = "builder"
windup_ms = 1000
"#;

/// Old's entry of Enemy's build list, rebuilt once.
const OLD: &str =
    "{ player = 1, unit_type = \"shed\", point = [3, -10], angle = 0, builds = 1, unit = 1 }";
/// An entry of a shed 3 m the other way, built once.
const WEST: &str = "{ player = 1, unit_type = \"shed\", point = [-3, -10], angle = 0, builds = 1 }";

/// The field's scripts, which run `actions` in their first frame, and Enemy's build list of
/// `entries`, of a rebuild delay of a second and no wait between its builds.
fn data(actions: &str, entries: &[&str]) -> String {
    let entries = entries.join(",\n");
    format!(
        "counters = 0\nflags = 0\nnames = 1\nsounds = []\ngroups = []\n\n[ai]\n\
         values = {{ rebuild_delay_s = 1, recruit_radius = \"0\", team_s = \"10\", \
         structure_s = \"0\", wealthy = \"1000\", poor = \"50\", \
         structures_wealthy_rate = \"2\", structures_poor_rate = \"0.5\" }}\n\
         bases = [\n{entries}\n]\n\n\
         [[scripts]]\nname = \"Start\"\nactive = true\none_shot = true\nsubroutine = false\n\
         levels = [true, true, true]\ndelay_frames = 0\n\
         conditions = [[{{ kind = \"condition_true\" }}]]\nactions = [{actions}]\n\
         actions_false = []\n"
    )
}

/// A match of the field, whose scripts run `actions` first.
struct BaseMatch {
    packages: ModePackages,
    fixed: FixedMatch,
}

/// An entry of the build list as the mode's state holds it: its building, its builds left, the
/// frame its building fell at, the frame it was ordered at and its builder, -1 for none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Entry {
    unit: i64,
    builds: i64,
    lost: i64,
    ordered: i64,
    builder: i64,
}

impl BaseMatch {
    fn start(actions: &str, entries: &[&str]) -> Self {
        let mut tree = PackageTree::of(TestMode::Skirmish);
        let map = "test/engine/modes/skirmish/map/field/map.toml";
        tree.edit(map, Edit::Set("victory", "\"scripts\""));
        for added in [MAP_PLAYERS, UNITS] {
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
            Edit::Append(
                "action-build-shed = Build a shed\naction-train-builder = Train a builder\n",
            ),
        );
        tree.edit(
            "test/engine/modes/skirmish/map/field/data.toml",
            Edit::Create(&data(actions, entries)),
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

    /// Enemy's base pass's frame and the frame it is ready from, as the mode's state holds them.
    fn base_due(&self) -> [i64; 2] {
        ["map_base_next", "map_base_ready"].map(|name| self.ints(name)[1])
    }

    fn entries(&self) -> Vec<Entry> {
        let ints = self.ints("map_bases");
        let (entries, rest) = ints.as_chunks::<5>();
        assert!(rest.is_empty());
        let entry = |&[unit, builds, lost, ordered, builder]: &[i64; 5]| Entry {
            unit,
            builds,
            lost,
            ordered,
            builder,
        };
        entries.iter().map(entry).collect()
    }

    /// The stable id of the map's unit of the name `name`.
    fn id(&self, name: &str) -> i64 {
        let id = self.fixed.game().map_unit_named(name).unwrap();
        i64::try_from(u64::from(id)).unwrap()
    }

    /// How many sheds Enemy owns, sites among them.
    fn sheds(&self) -> usize {
        self.shed_points().len()
    }

    /// Where Enemy's sheds stand, sites among them, rising.
    fn shed_points(&self) -> Vec<[Num; 2]> {
        let shed = Units::type_named(self.fixed.game(), "shed").unwrap();
        let mut points: Vec<[Num; 2]> = (MatchUnits::of(self.fixed.game()).all())
            .filter(|(_, unit)| unit.get::<UnitType>() == Some(&shed) && !unit.contains::<Dead>())
            .map(|(_, unit)| {
                let at = unit.get::<Position>().unwrap().get();
                [at.x, at.z]
            })
            .collect();
        points.sort_unstable();
        points
    }
}

#[test]
fn a_side_builds_its_list_and_rebuilds_what_fell_after_its_delay() {
    // In frame 0 the script kills Old, which dies in the next tick's deaths. The side's first
    // pass, at frame 1, as its `AIPlayer` is first ready then, finds Old gone, its fall at 1, and
    // sends Builder to the second entry, whose builds it spends; having built, it is ready and due
    // at the next frame, whose pass finds the second's site, which Builder raises, and builds
    // nothing, so it is due 2 s on, at frame 62. The site completes in tick 50, which cuts the
    // wait: that frame's pass, past the second of delay and Builder idle, sends it to rebuild
    // Old's entry.
    let kill = "{ kind = \"named_kill\", params = [{ name = 0, unit = 1 }] }";
    let mut play = BaseMatch::start(kill, &[OLD, WEST]);
    let [builder, old] = ["Builder", "Old"].map(|name| play.id(name));
    play.play(0);
    let none = Entry {
        unit: -1,
        builds: 0,
        lost: -1,
        ordered: -1,
        builder: -1,
    };
    let lost = Entry {
        builds: 1,
        lost: 1,
        ..none
    };
    assert_eq!(
        play.entries()[0],
        Entry {
            unit: old,
            builds: 1,
            ..none
        }
    );
    assert_eq!(play.base_due(), [1, 1]);
    play.play(1);
    let second = Entry {
        ordered: 1,
        builder,
        ..none
    };
    assert_eq!(play.entries(), [lost, second]);
    assert_eq!(play.base_due(), [2, 2]);
    play.play(2);
    let [first, built] = play.entries()[..] else {
        panic!("two entries");
    };
    assert_eq!(first, lost);
    assert!(built.unit >= 0);
    assert_ne!(built.unit, old);
    assert_eq!(
        built,
        Entry {
            unit: built.unit,
            ordered: -1,
            ..second
        }
    );
    assert_eq!(play.base_due(), [62, 2]);
    play.play(49);
    assert_eq!(play.entries()[0], lost);
    play.play(50);
    assert_eq!(
        play.entries()[0],
        Entry {
            ordered: 50,
            builder,
            ..none
        }
    );
    assert_eq!(play.base_due(), [51, 51]);
    play.play(240);
    let rebuilt = play.entries()[0].unit;
    assert!(rebuilt >= 0);
    assert_ne!(rebuilt, old);
    assert_ne!(rebuilt, built.unit);
    assert_eq!(
        play.entries(),
        [
            Entry {
                unit: rebuilt,
                builder,
                ..none
            },
            Entry {
                unit: built.unit,
                ordered: -1,
                ..second
            }
        ]
    );
    assert_eq!(play.sheds(), 2);
}

#[test]
fn a_dozer_its_side_trains_readies_and_runs_its_base_pass_at_once() {
    // Old stands, so the side's pass at frame 1 builds nothing and is due 2 s on, at frame 61.
    // Enemy's order trains a builder at Yard in a second: it comes out after its tick's frame, so
    // the side, ready since frame 1, is due at the next, as `onUnitProduced` of a dozer cuts its
    // wait, and that frame's pass, building nothing, is due 2 s on.
    let mut play = BaseMatch::start("", &[OLD]);
    let yard = play.fixed.game().map_unit_named("Yard").unwrap();
    let train = OrdersDirective::Slot {
        slot: 0,
        target: ActionTarget::None,
    };
    let payload = Order::payload(&[Order::one(yard, train)]);
    let order = ServerInput::Bot {
        player_slot: PlayerSlot::new(1),
        payload: &payload,
    };
    play.fixed.serve(order).unwrap();
    play.play(1);
    assert_eq!(play.base_due(), [61, 1]);
    let builder = Units::type_named(play.fixed.game(), "builder").unwrap();
    let builders = |play: &BaseMatch| MatchUnits::of(play.fixed.game()).owned(builder, 1).count();
    while builders(&play) == 1 {
        let tick = play.fixed.next_tick();
        play.play(tick.get());
    }
    let out = i64::try_from(play.fixed.next_tick().get()).unwrap() - 1;
    assert!(out < 60, "the builder comes out at {out}");
    assert_eq!(play.base_due(), [out + 1, 1]);
    play.play(u64::try_from(out + 1).unwrap());
    assert_eq!(play.base_due(), [out + 61, 1]);
}

#[test]
fn a_side_barred_from_its_base_builds_none_until_its_construction_is_allowed_again() {
    // `PLAYER_DISABLE_BASE_CONSTRUCTION` of Enemy in frame 0, before its first pass, so the second
    // entry waits, its builds kept, and its pass, a frame off, waits with it; Old stays its
    // first's. The same frame's `PLAYER_ENABLE_BASE_CONSTRUCTION` after it lets the pass send
    // Builder at frame 1, as it would.
    let bar = "{ kind = \"player_disable_base_construction\", params = [{ player = 1 }] }";
    let allow = "{ kind = \"player_enable_base_construction\", params = [{ player = 1 }] }";
    let mut play = BaseMatch::start(bar, &[OLD, WEST]);
    let old = play.id("Old");
    play.play(60);
    let none = Entry {
        unit: -1,
        builds: 1,
        lost: -1,
        ordered: -1,
        builder: -1,
    };
    assert_eq!(play.entries(), [Entry { unit: old, ..none }, none]);
    assert_eq!(play.sheds(), 1);
    assert_eq!(play.base_due(), [1, 1]);
    let mut play = BaseMatch::start(&format!("{bar}, {allow}"), &[OLD, WEST]);
    play.play(0);
    assert_eq!(play.base_due(), [1, 1]);
    play.play(1);
    let builder = play.id("Builder");
    let ordered = Entry {
        builds: 0,
        ordered: 1,
        builder,
        ..none
    };
    assert_eq!(play.entries(), [Entry { unit: old, ..none }, ordered]);
}

#[test]
fn a_build_whose_place_is_taken_goes_to_the_nearest_place_round_it_its_placement_passes() {
    // Two entries share West's point. Frame 1's pass sends Builder to the first; frame 2's gives
    // its site to the first of the two, the nearer by its place in the list, and finds Builder at
    // work; the frame its site completes sends it to the second, whose point the first's shed
    // holds, so the build's search takes the next point of its grid of 10 m, the first by angle
    // from +x: 10 m east.
    let mut play = BaseMatch::start("", &[OLD, WEST, WEST]);
    play.play(240);
    let [old, west, second] = play.entries()[..] else {
        panic!("three entries");
    };
    assert_eq!(old.unit, play.id("Old"));
    assert!(west.unit >= 0);
    assert!(second.unit >= 0);
    assert_ne!(west.unit, second.unit);
    let at = |x: i64, z: i64| [Num::int(x), Num::int(z)];
    assert_eq!(play.shed_points(), [at(-3, -10), at(3, -10), at(7, -10)]);
}
