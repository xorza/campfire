use std::sync::Arc;

use bevy::asset::AssetPath;
use bevy::math::Vec3;
use campfire_client_files::{EffectsFile, WreckLaunch};
use campfire_codec::Toml;
use campfire_combat::DeathWayId;
use campfire_common::DeclaredName;
use campfire_names::{Filter, TagNames};
use campfire_units::TypeOrigin;
use campfire_values::{Bits256, DeathKind, FilterData, Names, TagSet};

use super::*;
use crate::view::effects::chassis_run::{
    AirPlay, BouncePlay, RidePlay, SprungPlay, SuspensionPlay, SwayPlay, ThrustPlay, WheelPlay,
    WobblePlay,
};
use crate::view::effects::effect_plays::death_play::DiePlay;
use crate::view::effects::wreck_run::{WreckEnd, WreckPlay};

#[test]
fn a_type_plays_the_death_end_trail_and_stream_its_look_names_of_those_the_book_holds() {
    // The book holds the blast and the smoke; the bunker's way names the blast at its start and
    // its end, and a list the book lacks at its end too, which it plays none of, and its crush of
    // no site plays the blast, but a die of a kind of no name plays not; the tank names a death
    // of no list, so it plays none.
    let effects: EffectsFile = Toml::parse(
        r#"
        step_s = 0.033333335
        cap = 10
        [systems.smoke]
        draw = { kind = "painted", texture = "client/textures/smoke.ktx2", blend = { mode = "alpha" }, shape = { kind = "square", facing = "camera", layers = 1 } }
        up_towards_emitter = false
        above_ground_only = false
        angle = [0.0, 0.0]
        angular_rate = [0.0, 0.0]
        angular_damping = [1.0, 1.0]
        velocity_damping = [1.0, 1.0]
        gravity = 0.0
        drift = [0.0, 0.0, 0.0]
        lifetime = [10.0, 10.0]
        system_lifetime = 1
        size = [1.0, 1.0]
        start_size_rate = [0.0, 0.0]
        size_rate = [0.0, 0.0]
        size_rate_damping = [1.0, 1.0]
        alpha = [{ alpha = [1.0, 1.0], at = 0 }]
        color = [{ color = [1.0, 1.0, 1.0], at = 0 }]
        color_scale = [0.0, 0.0]
        burst_delay = [0.0, 0.0]
        burst_count = [1.0, 1.0]
        initial_delay = [0.0, 0.0]
        velocity = { kind = "still" }
        volume = { kind = "point" }
        hollow = false
        [[lists.blast.systems]]
        system = "smoke"
        count = 1
        offset = [0.0, 0.0, 0.0]
        radius = [0.0, 0.0]
        height = [0.0, 0.0]
        rotation = [0.0, 0.0, 0.0, 1.0]
        orient_to_object = false
        attach_to_object = false
        at_ground = false
        callers_radius = false
        ricochet = false
        "#,
    )
    .unwrap();
    let looks: ClientUnits = Toml::parse(
        r#"
        [units.bunker]
        draws = []
        death = { ways = [{ start = ["blast"], end = ["fizzle", "blast"], wrecks = { end = [[{ models = ["client/models/hulk.glb"], count = 1, offset = ["0", "0", "0"], launch = "still", spin = "0", sink = { delay = "1", rate = "1", gone = "2" } }]] } }], dies = [{ deaths = ["crushed"], when = "all:!site", effects = ["fizzle", "blast"] }, { deaths = ["drowned"], effects = ["blast"] }] }
        [units.tank]
        draws = [{ states = [
            { sets = [[]], models = [] },
            { sets = [["damaged"]], models = [], fire_bones = [{ slot = 1, model = 0, barrels = [{ bone = "MuzzleFX01" }] }] },
        ] }]
        death = { ways = [{ start = ["fizzle"] }] }
        tread = { systems = ["smoke", "dirt"], track = { texture = "client/tracks/tank.ktx2", width = "14.5" } }
        chassis = { sprung = { pitch_stiffness = "0.0625", roll_stiffness = "0.03125", pitch_damping = "0.75", roll_damping = "0.25", axial_damping = "1", forward_pitch = "0.5", lateral_roll = "0.25", accelerating = "0.0625", braking = "0.125", ride = "treads" } }
        [units.jeep]
        draws = []
        tread = { track = { texture = "client/tracks/tire.ktx2", width = "6" } }
        chassis = { sprung = { pitch_stiffness = "0.5", roll_stiffness = "0.5", pitch_damping = "0.5", roll_damping = "0.5", axial_damping = "1", forward_pitch = "0", lateral_roll = "0", accelerating = "0", braking = "0", ride = { wheels = { bounce = { kick = "0.125", speed = "20" }, suspension = { lowest = "-1.5", steer = "0.375" }, length = "4", width = "2.5" } } } }
        tires = { nodes = [{ node = "tire", axle = "front", side = "left" }], spin = "0.25", slide = "0.5" }
        ridden = { flat = "0.5" }
        [units.truck]
        draws = []
        tread = { track = { texture = "client/tracks/tire.ktx2", width = "8" } }
        chassis = { sprung = { pitch_stiffness = "0.5", roll_stiffness = "0.5", pitch_damping = "0.5", roll_damping = "0.5", axial_damping = "1", forward_pitch = "0", lateral_roll = "0", accelerating = "0", braking = "0", ride = { air = { speed_pitch = "-0.25", speed_roll = "0.75", climb_pitch = "1", rudder = { angle = "0.5", rate = "0.03125" } } } } }
        orbit = { strips = { texture = "client/textures/orbit.ktx2", layers = [{ width = "2", color = ["1", "1", "1"] }], tiles = { by_width = "0.25" }, scroll = "0.5" }, height = "50" }
        ridden = "over"
        [units.shell]
        draws = []
        end = "blast"
        trail = "smoke"
        stream = { texture = "client/textures/spray.ktx2", width = "1.5", tiles = "2", scroll = "6", shots = 14 }
        chassis = { thrust = { wobble = { rate = "0.25", least = "-0.5", most = "0.5" }, roll = "0.125" } }
        [actions.zap]
        beam = { strips = { texture = "client/textures/laser.ktx2", layers = [{ width = "0.5", color = ["1", "0.25", "0"] }, { width = "4", color = ["0.5", "0", "0.75"] }], tiles = { along = "3" }, scroll = "-2.5" }, ms = 95 }
        [actions.lance]
        fire = "blast"
        beam = { strips = { texture = "client/textures/laser.ktx2", layers = [], tiles = { along = "0" }, scroll = "0" }, ms = 205 }
        [conditions]
        damaged = { test = "map" }
        "#,
    )
    .unwrap();
    let book = EffectBook::new(&effects);
    let origins: TypeOriginBook = ["bunker", "tank", "shell", "jeep", "truck"]
        .map(|name| TypeOrigin {
            package: PackageIndex::MODE,
            name: name.into(),
        })
        .into_iter()
        .collect();
    let mut actions = Names::<ActionId>::default();
    let [zap, lance] = ["zap", "lance"].map(|name| actions.add((PackageIndex::MODE, name)));
    let mut kinds = Names::<DeathKind>::default();
    let [_, crushed] = ["normal", "crushed"].map(|name| kinds.add(name));
    let mut names = MatchNames::default();
    names.set_table(Arc::new(actions));
    names.set_table(Arc::new(kinds));
    let mut tags = TagNames::default();
    let site = tags.names_mut().add("site");
    names.set_tags(tags);
    let plays = EffectPlays::of(PlaySources {
        book: &book,
        looks: &looks,
        origins: &origins,
        names: &names,
    });
    let [bunker, tank, shell, jeep, truck] =
        [0, 1, 2, 3, 4].map(|at| origins.iter().nth(at).unwrap().0);
    let blast = book.list_id(&DeclaredName::new("blast").unwrap()).unwrap();
    let smoke = book.id(&DeclaredName::new("smoke").unwrap()).unwrap();
    // Its end throws its hulk, of the mode's model's scene.
    let hulk = WreckPlay {
        scenes: vec![AssetPath::from("package://0/client/models/hulk.glb#Scene0")],
        count: 1,
        offset: Vec3::ZERO,
        launch: WreckLaunch::Still,
        spin: 0.0,
        end: WreckEnd {
            life: None,
            delay: 1.0,
            rate: 1.0,
            gone: 2.0,
        },
    };
    let way = WayPlay {
        start: vec![blast],
        middle: Vec::new(),
        end: vec![blast],
        wrecks: [Vec::new(), Vec::new(), vec![vec![hulk]]],
        fall: None,
        dying: None,
    };
    let when = Filter::resolve(&FilterData::parse("all:!site").unwrap(), names.tags()).unwrap();
    let crush = DiePlay {
        deaths: Bits256::NONE.with(crushed.index()),
        when: Some(when),
        effects: vec![blast],
        wrecks: Vec::new(),
    };
    let bunker_death = DeathPlay {
        ways: Box::new([way.clone()]),
        dies: Box::new([crush]),
    };
    // Its way by its place; a crush of a unit of no site plays its die, of a site or a death of
    // another kind none.
    assert_eq!(bunker_death.way(DeathWayId::new(0)), Some(&way));
    assert_eq!(bunker_death.way(DeathWayId::new(1)), None);
    let dies = |kind: DeathKind, tags: TagSet| bunker_death.dies(kind, tags).count();
    let sited = TagSet::NONE.with(site);
    assert_eq!(
        [
            dies(crushed, TagSet::NONE),
            dies(crushed, sited),
            dies(DeathKind::at(0), TagSet::NONE)
        ],
        [1, 0, 0]
    );
    let of_bunker = TypePlays {
        death: Some(bunker_death),
        ..TypePlays::default()
    };
    assert_eq!(plays.of_type(bunker), Some(&of_bunker));
    // Its stream's numbers and its thrust's in floats, each exact in binary, its stream of the
    // first stream texture's group.
    let of_shell = TypePlays {
        end: Some(blast),
        trail: Some(smoke),
        stream: Some(StreamPlay {
            group: 0,
            width: 1.5,
            tiles: 2.0,
            scroll: 6.0,
            shots: NonZeroU8::new(14),
        }),
        chassis: Some(ChassisPlay::Thrust(ThrustPlay {
            wobble: Some(WobblePlay {
                rate: 0.25,
                least: -0.5,
                most: 0.5,
            }),
            roll: 0.125,
        })),
        ..TypePlays::default()
    };
    assert_eq!(plays.of_type(shell), Some(&of_shell));
    // The truck's beam from orbit, of the types' looks read before the actions', is the first
    // strips, of its own texture, tiled by its widths. The lance, first of the looks' actions by
    // name, draws the second, of no layer, and the zap the third, its numbers in floats, each
    // exact in binary, of one texture with the lance's, so of one group.
    let lance_plays = plays.of_action(lance).unwrap();
    let shot = |strips, ms| ShotBeamPlay {
        strips,
        time: Duration::from_millis(ms),
    };
    assert_eq!(lance_plays.beam, Some(shot(1, 205)));
    assert_eq!(lance_plays.fire, Some(blast));
    let zap_plays = plays.of_action(zap).unwrap();
    assert_eq!(zap_plays.beam, Some(shot(2, 95)));
    assert_eq!(zap_plays.fire, None);
    let layer = |width, color| BeamLayerPlay { width, color };
    let beams = [
        BeamPlay {
            group: 0,
            layers: [layer(2.0, [1.0; 3])].into(),
            tiles: TilesPlay::ByWidth(0.25),
            scroll: 0.5,
        },
        BeamPlay {
            group: 1,
            layers: [].into(),
            tiles: TilesPlay::Along(0.0),
            scroll: 0.0,
        },
        BeamPlay {
            group: 1,
            layers: [layer(0.5, [1.0, 0.25, 0.0]), layer(4.0, [0.5, 0.0, 0.75])].into(),
            tiles: TilesPlay::Along(3.0),
            scroll: -2.5,
        },
    ];
    assert_eq!(plays.beams(), beams);
    // One past every table plays nothing.
    assert_eq!(plays.of_action(ActionId::at(9000)), None);
    assert_eq!(plays.of_type(UnitType::at(9000)), None);
    // The tank's treads run the smoke, not the dirt the book lacks, and lay its track; the jeep
    // and the truck lay theirs of one texture, so of one group.
    let track = |group, width| TrackPlay { group, width };
    let laid = |group, width| TreadPlay {
        systems: Vec::new(),
        track: Some(track(group, width)),
    };
    let treads = |tread| TypePlays {
        tread: Some(tread),
        ..TypePlays::default()
    };
    // The jeep's chassis rides wheels that bounce on a suspension, whose wheels its tires take,
    // the truck's the air, its rudder alone swaying, each in floats exact in binary; a tread rides
    // the jeep flat at 0.5 m and over the truck.
    let springs = |ride| SprungPlay {
        pitch_stiffness: 0.5,
        roll_stiffness: 0.5,
        pitch_damping: 0.5,
        roll_damping: 0.5,
        axial_damping: 1.0,
        forward_pitch: 0.0,
        lateral_roll: 0.0,
        accelerating: 0.0,
        braking: 0.0,
        ride,
        rock: None,
    };
    let wheels = RidePlay::Wheels(WheelPlay {
        bounce: Some(BouncePlay {
            kick: 0.125,
            speed: 20.0,
        }),
        suspension: Some(SuspensionPlay {
            lowest: -1.5,
            steer: 0.375,
        }),
        length: 4.0,
        width: 2.5,
    });
    let of_jeep = TypePlays {
        chassis: Some(ChassisPlay::Sprung(springs(wheels))),
        tires: true,
        ridden: Some(RiddenPlay::Flat(0.5)),
        ..treads(laid(1, 6.0))
    };
    assert_eq!(plays.of_type(jeep), Some(&of_jeep));
    let air = RidePlay::Air(AirPlay {
        speed_pitch: -0.25,
        speed_roll: 0.75,
        climb_pitch: 1.0,
        rudder: Some(SwayPlay {
            angle: 0.5,
            rate: 0.03125,
        }),
        elevator: None,
    });
    let of_truck = TypePlays {
        orbit: Some(OrbitPlay {
            strips: 0,
            height: 50.0,
        }),
        chassis: Some(ChassisPlay::Sprung(springs(air))),
        ridden: Some(RiddenPlay::Over),
        ..treads(laid(1, 8.0))
    };
    assert_eq!(plays.of_type(truck), Some(&of_truck));
    // The tank's chassis alone, its springs in floats, each exact in binary.
    let of_tank = TypePlays {
        chassis: Some(ChassisPlay::Sprung(SprungPlay {
            pitch_stiffness: 0.0625,
            roll_stiffness: 0.03125,
            pitch_damping: 0.75,
            roll_damping: 0.25,
            axial_damping: 1.0,
            forward_pitch: 0.5,
            lateral_roll: 0.25,
            accelerating: 0.0625,
            braking: 0.125,
            ride: RidePlay::Treads,
            rock: None,
        })),
        ..treads(TreadPlay {
            systems: vec![smoke],
            track: Some(track(0, 14.5)),
        })
    };
    assert_eq!(plays.of_type(tank), Some(&of_tank));
    let texture = |path| PackagePath::parse(path).unwrap();
    assert_eq!(
        plays.track_textures(),
        [
            texture("client/tracks/tank.ktx2"),
            texture("client/tracks/tire.ktx2")
        ]
    );
    assert_eq!(
        plays.stream_textures(),
        [texture("client/textures/spray.ktx2")]
    );
    assert_eq!(
        plays.beam_textures(),
        [
            texture("client/textures/orbit.ktx2"),
            texture("client/textures/laser.ktx2")
        ]
    );
}
