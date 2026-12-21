use std::num::NonZeroU8;

use campfire_codec::Toml;
use campfire_math::Num;
use campfire_values::{FilterTag, TagFilterData, TextId};

use super::*;
use crate::client_model::{ModelScale, ModelTop};
use crate::client_unit::{BarrelFlash, FireBarrel, FireBone, MarkedClips, UnitVoices};
use crate::condition_test::{LifeShare, OwnCondition, SiteStage};
use crate::damage_look::{StagePlace, StagePlay, StageWhen, TagWhen};
use crate::death_fall::{DeathFall, FallStage, GroundDeath, SelfSpin, SpinChange, Spiral};
use crate::keys_file::Key;
use crate::panel_place::{PanelButton, PanelCommand, PanelPlace};
use crate::state_animation::{AnimationMode, SpeedRange, StartFrame};
use crate::state_set::StateSet;
use crate::state_system::{StateBone, StateSystem, SystemBones};
use crate::tread_look::{TrackLook, TreadLook};
use crate::unit_sound::{SoundWhen, UnitSound};
use crate::way_look::WayLook;
use crate::wreck::{Wreck, WreckLaunch, WreckSink};

#[test]
fn units_write_and_read_back_their_states_conditions_and_models() {
    let text = r#"
        [units.humvee]
        draws = [{ states = [
            { sets = [[]], models = [
                { model = "client/models/avhummer.glb", hide = ["turretup01", "muzzlefx01"], top = 2.5 },
                { model = "client/models/avhumflag.glb", top = 3.25 },
                { model = "client/models/avhumfx.glb" },
            ] },
            { sets = [["damaged"], ["damaged", "night"], { names = ["damaged"], untested = 2 }], models = [{ model = "client/models/avhummer_d.glb" }], fire_bones = [{ slot = 0, model = 0, barrels = [{ bone = "MuzzleFX01", flash = { node = "avhummer_d.muzzlefx01", ms = 100 } }, {}] }], systems = [{ system = "smoldering_smoke", bone = { model = 0, node = "Smoke01" } }, { system = "sparks" }] },
        ], system_bones = "followed" }]
        death = { ways = [{ start = ["fx_humvee_death"], end = ["fx_humvee_blast"] }, { start = ["fx_humvee_burn"] }], dies = [{ deaths = ["crushed"], when = "all:!site", effects = ["fx_humvee_crush"], wrecks = [[{ models = ["client/models/avhummer_d.glb"], count = 1, offset = ["0", "0", "0"], launch = "still", spin = "0", sink = { delay = "1", rate = "1", gone = "2" } }]] }] }

        [units.crusader]
        draws = []
        tread = { systems = ["tread_dust"], track = { texture = "client/tracks/extnktrack.ktx2", width = "17.5" } }

        [[units.crusader.death.ways]]
        [units.crusader.death.ways.wrecks]
        middle = [[{ models = ["client/models/avleopard_d1.glb"], count = 1, offset = ["0", "0", "0"], launch = { fling = { across = "1.2", up = ["0.297", "0.9"] } }, spin = "0.3", sink = { life = "1.5", delay = "1.5", rate = "2", gone = "8" } }]]
        end = [[{ models = ["client/models/avleopard_d2.glb", "client/models/avleopard_d3.glb"], count = 2, offset = ["0.5", "0", "7.7"], launch = { force = { speed = ["60", "90"], pitch = ["1.48", "1.57"] } }, spin = "5.2", sink = { delay = "1", rate = "1", gone = "2" } }]]

        [units.comanche]
        draws = []
        death = { ways = [{ start = ["fx_heli_hit"], fall = { gravity = "0.4", roll = "0", spiral = { push = "210", turn = "2", fade = "0.99", braking = "190", acceleration = "50", spin = { least = "1.5", most = "5", change = { by = "0.25", every = "0.1" } } }, hit = { effects = ["fx_heli_crash"] }, blow_up_after = "0.5", blow_up = { effects = ["fx_heli_blast"] } } }] }

        [units.raptor]
        draws = []
        death = { ways = [{ fall = { gravity = "0.6", roll = "1.5", start = { effects = ["fx_jet_start"] }, blow_up_after = "1", ground = { height = "0.64", stage = { effects = ["fx_jet_ground"] } } } }] }

        [units.humvee_shell]
        draws = []
        end = "fx_shell_hit"
        trail = "smoke_trail"

        [units.lamp]
        draws = [{ states = [{ sets = [[], ["night"]], models = [] }], ignore = ["night"] }]

        [units.tree]
        draws = [{ states = [{ sets = [[]], models = [{ model = "client/models/ptxbirch04.glb", scale = 1.25 }] }] }]

        [units.barracks]
        draws = []
        placement_angle = "-135"
        panel = [{ place = 14, command = "sell" }, { place = 1, action = "humvee_gun" }]
        voices = { select = "barracks_select", move = "barracks_move" }
        sounds = [
            { sound = "barracks_hum", when = "lives", life = { above = "0.5", at_most = "1" } },
            { sound = "barracks_fire", when = "lives", life = { above = "0", at_most = "0.5" } },
            { sound = "barracks_ruin", when = "dead" },
            { sound = "barracks_engine", when = { moves = { still_ms = 250, tags = ["afterburner"] } } },
            { sound = "barracks_turret", when = "turns" },
            { sound = "barracks_burner", when = { tags = { tags = ["afterburner"] } } },
        ]

        [conditions]
        night = { test = "map" }
        snow = { test = "map", own = { held = "own_snow", lacked = "own_clear" } }
        damaged = { test = "life", above = "0.25", at_most = "0.5" }
        moving = { test = "moving", still_ms = 250 }
        upgraded = { test = "tag", tag = "weapon_upgrade" }
        fallen = { test = "dead" }
        engaged = { test = "attacking" }
        awaiting = { test = "site", stage = "waiting" }
        partly = { test = "site", stage = "started" }

        [objects.tree]
        models = [{ model = "client/models/ptxbirch04.glb", scale = 1.25 }]

        [actions.humvee_gun]
        fire = "fx_gun_fire"
        icon = { texture = "client/textures/sauserinterface512_005.ktx2", rect = [63, 301, 123, 349] }
        key = "KeyG"
        description = "tip-action-humvee-gun"
    "#;
    let units: ClientUnits = Toml::parse(text).unwrap();
    let states = units.units["humvee"].draws[0].states();
    let humvee = &states[0].models[0];
    assert_eq!(humvee.model.as_str(), "client/models/avhummer.glb");
    assert_eq!(humvee.hide, ["turretup01", "muzzlefx01"]);
    // The damaged state's fire bone and flash, of the first slot; the look's death; the gun's fire,
    // of no hit; the shell's end and trail; none of what a look does not name, which it does not
    // write.
    let name = |text: &str| DeclaredName::new(text).unwrap();
    assert_eq!(
        states[1].fire_bones,
        [FireBone {
            slot: 0,
            model: 0,
            barrels: vec![
                FireBarrel {
                    bone: Some("MuzzleFX01".to_owned()),
                    flash: Some(BarrelFlash {
                        node: "avhummer_d.muzzlefx01".to_owned(),
                        ms: 100
                    })
                },
                FireBarrel::default()
            ]
        }]
    );
    assert_eq!(states[0].fire_bones, []);
    // Its smoke at the damaged model's node, its sparks at its unit, following their nodes.
    assert_eq!(
        states[1].systems,
        [
            StateSystem {
                system: name("smoldering_smoke"),
                bone: Some(StateBone {
                    model: 0,
                    node: "Smoke01".to_owned(),
                }),
            },
            StateSystem {
                system: name("sparks"),
                bone: None,
            },
        ]
    );
    assert_eq!(states[0].systems, []);
    let draws = &units.units["humvee"].draws;
    assert_eq!(draws[0].system_bones(), SystemBones::Followed);
    assert_eq!(
        units.units["lamp"].draws[0].system_bones(),
        SystemBones::Placed
    );
    // Its two ways, and a crush's die, of units no site, which throws its hulk.
    let humvee_death = &units.units["humvee"].death;
    let ways = [
        WayLook {
            start: vec![name("fx_humvee_death")],
            end: vec![name("fx_humvee_blast")],
            ..WayLook::NONE
        },
        WayLook {
            start: vec![name("fx_humvee_burn")],
            ..WayLook::NONE
        },
    ];
    assert_eq!(humvee_death.ways, ways);
    let [die] = &*humvee_death.dies else {
        panic!("one die");
    };
    assert_eq!(die.deaths, [name("crushed")]);
    let not_site = FilterTag {
        name: name("site"),
        negated: true,
    };
    assert_eq!(die.when, Some(TagFilterData::new([not_site])));
    assert_eq!(die.effects, [name("fx_humvee_crush")]);
    let hulk = die.wrecks[0].0[0].models.clone();
    assert_eq!(
        hulk,
        [PackagePath::parse("client/models/avhummer_d.glb").unwrap()]
    );
    // A tank's tread, its hulk at the death's middle and its turret's two pieces at its end.
    let num = |text: &str| text.parse::<Num>().unwrap();
    let path = |text: &str| PackagePath::parse(text).unwrap();
    let crusader = &units.units["crusader"];
    assert_eq!(
        crusader.tread,
        TreadLook {
            systems: vec![name("tread_dust")],
            track: Some(TrackLook {
                texture: path("client/tracks/extnktrack.ktx2"),
                width: num("17.5"),
            }),
        }
    );
    let wrecks = &crusader.death.ways[0].wrecks;
    assert_eq!(
        (wrecks.start.len(), wrecks.middle.len(), wrecks.end.len()),
        (0, 1, 1)
    );
    assert_eq!(
        wrecks.middle[0].0,
        [Wreck {
            models: vec![path("client/models/avleopard_d1.glb")],
            count: 1,
            offset: [Num::ZERO; 3],
            launch: WreckLaunch::Fling {
                across: num("1.2"),
                up: [num("0.297"), num("0.9")],
            },
            spin: num("0.3"),
            sink: WreckSink {
                life: Some(num("1.5")),
                delay: num("1.5"),
                rate: num("2"),
                gone: num("8"),
            },
        }]
    );
    assert_eq!(
        wrecks.end[0].0[0].launch,
        WreckLaunch::Force {
            speed: [num("60"), num("90")],
            pitch: [num("1.48"), num("1.57")],
        }
    );
    assert_eq!(wrecks.end[0].0[0].sink.life, None);
    // A helicopter's fall, which spirals and blows up after it hits.
    assert_eq!(
        units.units["comanche"].death.ways[0].fall,
        Some(DeathFall {
            gravity: num("0.4"),
            roll: Num::ZERO,
            spiral: Some(Spiral {
                push: num("210"),
                turn: num("2"),
                fade: num("0.99"),
                braking: num("190"),
                acceleration: num("50"),
                spin: SelfSpin {
                    least: num("1.5"),
                    most: num("5"),
                    change: Some(SpinChange::new(num("0.25"), num("0.1")).unwrap()),
                },
            }),
            start: FallStage::default(),
            hit: FallStage {
                effects: vec![name("fx_heli_crash")],
                wrecks: Vec::new(),
            },
            blow_up_after: num("0.5"),
            blow_up: FallStage {
                effects: vec![name("fx_heli_blast")],
                wrecks: Vec::new(),
            },
            ground: None,
        })
    );
    // A jet's fall, which rolls, and its death on the ground, played as it stands low.
    let stage = |effect| FallStage {
        effects: vec![name(effect)],
        wrecks: Vec::new(),
    };
    assert_eq!(
        units.units["raptor"].death.ways[0].fall,
        Some(DeathFall {
            gravity: num("0.6"),
            roll: num("1.5"),
            spiral: None,
            start: stage("fx_jet_start"),
            hit: FallStage::default(),
            blow_up_after: num("1"),
            blow_up: FallStage::default(),
            ground: Some(GroundDeath {
                height: num("0.64"),
                stage: stage("fx_jet_ground"),
            }),
        })
    );
    assert!(units.units["lamp"].death.is_empty());
    let gun = &units.actions()[&name("humvee_gun")];
    assert_eq!((&gun.fire, &gun.hit), (&Some(name("fx_gun_fire")), &None));
    // The gun's button: its icon, 60 by 48 pixels of its atlas, its key and its tooltip's text;
    // the barracks' panel, its places in order whatever the file's.
    let icon = gun.icon.as_ref().unwrap();
    assert_eq!(
        (icon.texture.as_str(), icon.rect.edges(), gun.key),
        (
            "client/textures/sauserinterface512_005.ktx2",
            [63, 301, 123, 349],
            Some(Key::KeyG)
        )
    );
    assert_eq!(
        gun.description.as_ref().map(TextId::as_str),
        Some("tip-action-humvee-gun")
    );
    let place = |place: u8, button| PanelPlace {
        place: NonZeroU8::new(place).unwrap(),
        button,
    };
    assert_eq!(
        units.units["barracks"]
            .panel
            .iter()
            .cloned()
            .collect::<Vec<_>>(),
        [
            place(1, PanelButton::Action(name("humvee_gun"))),
            place(14, PanelButton::Command(PanelCommand::Sell)),
        ]
    );
    assert!(units.units["humvee"].panel.is_empty());
    // The barracks' voices of a selection and of a move, and none of an attack or a train; the
    // humvee's none.
    assert_eq!(
        units.units["barracks"].voices,
        UnitVoices {
            select: Some(name("barracks_select")),
            walk: Some(name("barracks_move")),
            attack: None,
            created: None,
        }
    );
    assert!(units.units["humvee"].voices.is_empty());
    // The barracks' hum above half its life, its fire at half and below, its ruin while dead, its
    // engine while it moves or burns, its turret and its burner; the humvee's none.
    let half = Num::from_bits(Num::ONE.to_bits() / 2);
    let share = |above: Num, at_most: Num| LifeShare::new(above, at_most);
    let sound = |sound: &str, when: SoundWhen, life: Option<LifeShare>| UnitSound {
        sound: name(sound),
        when,
        life,
    };
    let burns = || vec![name("afterburner")];
    assert_eq!(
        units.units["barracks"].sounds,
        [
            sound("barracks_hum", SoundWhen::Lives, share(half, Num::ONE)),
            sound("barracks_fire", SoundWhen::Lives, share(Num::ZERO, half)),
            sound("barracks_ruin", SoundWhen::Dead, None),
            sound(
                "barracks_engine",
                SoundWhen::Moves {
                    still_ms: 250,
                    tags: burns()
                },
                None
            ),
            sound("barracks_turret", SoundWhen::Turns, None),
            sound("barracks_burner", SoundWhen::Tags { tags: burns() }, None),
        ]
    );
    assert_eq!(units.units["humvee"].sounds, []);
    // Two buttons at one place, a place of both an action and a command or of neither, and a place
    // 0, each fail to read.
    let refused = |panel: &str| {
        let text = format!("[units.barracks]\ndraws = []\npanel = {panel}");
        Toml::parse::<ClientUnits>(&text).is_err()
    };
    assert!(refused(
        r#"[{ place = 2, command = "stop" }, { place = 2, action = "a" }]"#
    ));
    assert!(refused(
        r#"[{ place = 2, command = "stop", action = "a" }]"#
    ));
    assert!(refused("[{ place = 2 }]"));
    assert!(refused(r#"[{ place = 0, command = "stop" }]"#));
    assert!(!refused(r#"[{ place = 2, command = "attack_move" }]"#));
    // An upgrade's panel of no place fails to read, and one of a place reads.
    let upgraded = |panel: &str| {
        let text = format!(
            "[units.barracks]\ndraws = []\npanel_upgrades = [{{ tag = \"a\", panel = {panel} }}]"
        );
        let units = Toml::parse::<ClientUnits>(&text).ok();
        units.map(|units| units.units["barracks"].panel_upgrades.len())
    };
    assert_eq!(upgraded("[]"), None);
    assert_eq!(upgraded(r#"[{ place = 2, command = "exit" }]"#), Some(1));
    let shell = &units.units["humvee_shell"];
    assert_eq!(
        (&shell.end, &shell.trail),
        (&Some(name("fx_shell_hit")), &Some(name("smoke_trail")))
    );
    // A draw writes how its systems stand only when they follow their nodes; a state, its
    // systems and the node of each; a way its start where it has one, the humvee's two and the
    // helicopter's.
    let written = Toml::write(&units);
    assert_eq!(
        [
            "slot =",
            "node =",
            "start =",
            "middle =",
            "hit =",
            "end =",
            "trail =",
            "system =",
            "system_bones =",
        ]
        .map(|field| written.matches(field).count()),
        [1, 2, 3, 1, 0, 3, 1, 2, 1]
    );
    // A state's sets, its own and its aliases', the last of two untested conditions.
    let damaged = DeclaredName::new("damaged").unwrap();
    let night = DeclaredName::new("night").unwrap();
    assert_eq!(
        states[1].sets,
        [
            StateSet::from([damaged.clone()]),
            StateSet::from([damaged.clone(), night]),
            StateSet::new([damaged], 2)
        ]
    );
    // A draw's ignored conditions.
    let ignore = units.units["lamp"].draws[0].ignore();
    assert_eq!(ignore, [DeclaredName::new("night").unwrap()]);
    // The state a unit draws by the conditions it holds: damaged, the damaged state; damaged at
    // night, its set of both; none, the default. The lamp ignores the night, so at night it
    // draws its default, of no condition, before its night set.
    let drawn = &units.units["humvee"].draws[0];
    let holding =
        |names: &'static [&'static str]| move |name: &DeclaredName| names.contains(&name.as_str());
    assert_eq!(drawn.best_state(holding(&["damaged"])), 1);
    assert_eq!(drawn.best_state(holding(&["damaged", "night"])), 1);
    assert_eq!(drawn.best_state(holding(&[])), 0);
    let lamp = &units.units["lamp"].draws[0];
    assert_eq!(lamp.best_state(holding(&["night"])), 0);
    // A state's top, its flag's 3.25 m over the hull's 2.5 m, of a model whose top it does not
    // know, which it does not write; none of a state of no known top.
    assert_eq!(states[0].top().map(ModelTop::get), Some(3.25));
    assert_eq!(states[1].top(), None);
    assert_eq!(Toml::write(&units).matches("top = ").count(), 2);
    // A model's scale, 1 when it gives none, which it does not write; a client object's look.
    let tree = &units.units["tree"].draws[0].states()[0].models;
    assert_eq!(
        (humvee.scale, tree[0].scale),
        (ModelScale::ONE, ModelScale::new(1.25).unwrap())
    );
    assert!(!Toml::write(&units).contains("scale = 1.0"));
    assert_eq!(&units.objects["tree"].models, tree);
    // A build's angle; none for a look that gives none, which it does not write.
    assert_eq!(
        units.units["barracks"].placement_angle,
        Some(Num::int(-135))
    );
    assert_eq!(units.units["tree"].placement_angle, None);
    assert_eq!(Toml::write(&units).matches("placement_angle").count(), 1);
    // Each condition's test.
    let test = |name: &str| units.conditions[name].clone();
    assert_eq!(test("night"), ConditionTest::Map { own: None });
    let own = OwnCondition {
        held: DeclaredName::new("own_snow").unwrap(),
        lacked: DeclaredName::new("own_clear").unwrap(),
    };
    assert_eq!(test("snow"), ConditionTest::Map { own: Some(own) });
    let quarter = Num::from_bits(Num::ONE.to_bits() / 4);
    let half = Num::from_bits(Num::ONE.to_bits() / 2);
    assert_eq!(
        test("damaged"),
        ConditionTest::Life(LifeShare::new(quarter, half).unwrap())
    );
    assert_eq!(test("moving"), ConditionTest::Moving { still_ms: 250 });
    let tag = DeclaredName::new("weapon_upgrade").unwrap();
    assert_eq!(test("upgraded"), ConditionTest::Tag { tag });
    assert_eq!(test("fallen"), ConditionTest::Dead);
    assert_eq!(test("engaged"), ConditionTest::Attacking);
    let site = |stage| ConditionTest::Site { stage };
    assert_eq!(
        [test("awaiting"), test("partly")],
        [site(SiteStage::Waiting), site(SiteStage::Started)]
    );
    assert_eq!(
        Toml::parse::<ClientUnits>(&Toml::write(&units)).unwrap(),
        units
    );

    // A scale of 0, below 0 or not finite; a path that leaves the package, a name that is no
    // declared name, an unknown field.
    let refusal = |text: &str| {
        let refused = Toml::parse::<ClientUnits>(text).unwrap_err();
        refused.message().to_owned()
    };
    let one = |model: &str| {
        format!("[units.a]\ndraws = [{{ states = [{{ sets = [[]], models = [{model}] }}] }}]")
    };
    for scale in ["0.0", "-0.0", "-1.0", "nan", "inf"] {
        let text = one(&format!("{{ model = \"a.glb\", scale = {scale} }}"));
        assert_eq!(
            refusal(&text),
            "a model's scale is positive and finite",
            "{scale}"
        );
    }
    // A top not finite; a top below the origin reads.
    let top = |top: &str| one(&format!("{{ model = \"a.glb\", top = {top} }}"));
    for wrong in ["nan", "-inf"] {
        assert_eq!(refusal(&top(wrong)), "a model's top is finite", "{wrong}");
    }
    Toml::parse::<ClientUnits>(&top("-0.5")).unwrap();
    assert_eq!(
        refusal(&one("{ model = \"../x.glb\" }")),
        "\"../x.glb\": no path in the package"
    );
    let name = refusal("[units.A]\ndraws = []");
    assert!(name.starts_with("\"A\" is not a name"), "{name}");
    let field = refusal("[units.a]\ndraws = []\nmodels = []");
    assert!(field.starts_with("unknown field `models`"), "{field}");
    // A client object's look of a field of a unit's alone fails to read.
    for field in ["turret", "placement_angle", "variations", "draws"] {
        let text = format!("[units]\n[objects.a]\nmodels = []\n{field} = []");
        let refused = refusal(&text);
        assert!(
            refused.starts_with(&format!("unknown field `{field}`")),
            "{refused}"
        );
    }
    // A draw of no state; a state of no set, or that rises by less than 0; a state of a condition
    // of no test, in a variation too; a life share whose bounds do not rise, or pass 1.
    let draws = |draws: &str| format!("[units.a]\ndraws = {draws}");
    let empty =
        "a draw has no state, a state of no set or that sinks, or a pair's transition twice";
    assert!(refusal(&draws("[{ states = [] }]")).starts_with(empty));
    assert!(refusal(&draws("[{ states = [{ sets = [], models = [] }] }]")).starts_with(empty));
    let sinks = "[{ states = [{ sets = [[]], models = [], rise = \"-1\" }] }]";
    assert!(refusal(&draws(sinks)).starts_with(empty));
    let untested = "a look's state names the condition `night`, of no test";
    let at_night = "[{ states = [{ sets = [[\"night\"]], models = [] }] }]";
    assert_eq!(refusal(&draws(at_night)), untested);
    let counted =
        "[{ states = [{ sets = [{ names = [\"night\"], untested = 1 }], models = [] }] }]";
    assert_eq!(refusal(&draws(counted)), untested);
    let varied = format!("[units.a]\ndraws = []\nvariations = [{{ draws = {at_night} }}]");
    assert_eq!(refusal(&varied), untested);
    let ignored = "[{ states = [{ sets = [[]], models = [] }], ignore = [\"night\"] }]";
    assert_eq!(refusal(&draws(ignored)), untested);
    let share = |above: &str, at_most: &str| {
        format!(
            "[units]\n[conditions]\nhurt = {{ test = \"life\", above = \"{above}\", at_most = \"{at_most}\" }}"
        )
    };
    let bounds = "a life share's bounds do not rise within 0 and 1";
    for (above, at_most) in [
        ("0.5", "0.5"),
        ("0.5", "0.25"),
        ("0", "1.5"),
        ("-0.5", "0.5"),
    ] {
        assert!(
            refusal(&share(above, at_most)).starts_with(bounds),
            "{above} {at_most}"
        );
    }
}

#[test]
fn a_life_share_holds_a_life_above_its_lower_bound_and_at_most_its_upper() {
    // Above 0.25 and at most 0.5 of 8: above 2, at most 4.
    let quarter = Num::from_bits(Num::ONE.to_bits() / 4);
    let half = Num::from_bits(Num::ONE.to_bits() / 2);
    let share = LifeShare::new(quarter, half).unwrap();
    let holds = |current: i64| share.holds(Num::int(current), Num::int(8));
    assert_eq!(
        [1, 2, 3, 4, 5].map(holds),
        [false, false, true, true, false]
    );
    // The least step past 2 is above it, as the products are exact.
    assert!(share.holds(Num::int(2) + Num::from_bits(1), Num::int(8)));
    // A most of none holds no share; a share from 0 holds no life of none.
    assert!(!share.holds(Num::ZERO, Num::ZERO));
    let low = LifeShare::new(Num::ZERO, quarter).unwrap();
    assert_eq!(
        [0, 1, 2, 3].map(|current| low.holds(Num::int(current), Num::int(8))),
        [false, true, true, false]
    );
}

#[test]
fn an_object_draws_its_variant_that_best_matches_the_maps_conditions() {
    let text = r#"
        [units]
        [objects.barracks]
        models = [{ model = "day.glb" }]
        variants = [
            { conditions = ["night"], models = [{ model = "night.glb" }] },
            { conditions = ["snow"], models = [{ model = "snow.glb" }] },
            { conditions = ["night", "snow"], models = [{ model = "both.glb" }] },
            { conditions = ["night", "damaged"], models = [{ model = "hurt.glb" }] },
        ]
    "#;
    let units: ClientUnits = Toml::parse(text).unwrap();
    assert_eq!(
        Toml::parse::<ClientUnits>(&Toml::write(&units)).unwrap(),
        units
    );
    let drawn = |conditions: &[&str]| {
        let conditions: Vec<DeclaredName> = conditions
            .iter()
            .map(|condition| DeclaredName::new(condition).unwrap())
            .collect();
        let look = &units.objects["barracks"];
        look.models_in(&conditions)[0].model.as_str().to_owned()
    };
    // A day map has no condition in common with a variant: the look's own. A night map: the
    // night variant, 1 in common and none lacked, before both, of 1 and 1 lacked, and the
    // damaged night, of 1 and 1. Night and snow: both, of 2. Rain, of none: the look's own.
    assert_eq!(drawn(&[]), "day.glb");
    assert_eq!(drawn(&["night"]), "night.glb");
    assert_eq!(drawn(&["snow"]), "snow.glb");
    assert_eq!(drawn(&["night", "snow"]), "both.glb");
    assert_eq!(drawn(&["rain"]), "day.glb");
    // Night and damage: the damaged night, of 2 in common, past the night's 1.
    assert_eq!(drawn(&["night", "damaged"]), "hurt.glb");
}

#[test]
fn a_states_animation_and_a_draws_transitions_write_and_read_back_and_refuse_what_never_ends() {
    let text = r#"
        [units.ranger]
        draws = [{ states = [
            { sets = [[]], models = [], key = "stand", rise = "2.5", animation = { clips = [
                { animation = "client/animations/a.stand.glb" },
                { animation = "client/animations/a.stand.glb" },
                { animation = "client/animations/a.fidget.glb" },
            ], idle = true, mode = "once", start = "random", speed = ["0.75", "1.25"] } },
            { sets = [["moving"]], models = [], key = "walk", waits_for = "stand", animation = { clips = [
                { animation = "client/animations/a.walk.glb", stride = "2.5" },
            ], mode = "loop", maintain = 3, restart = true } },
        ], transitions = [
            { from = "stand", to = "walk", models = [], rise = "2.5", animation = { clips = [
                { animation = "client/animations/a.step.glb" },
            ], mode = "once_backwards" } },
        ], marked = "played" }]

        [conditions]
        moving = { test = "moving", still_ms = 250 }
    "#;
    let units: ClientUnits = Toml::parse(text).unwrap();
    assert_eq!(
        Toml::parse::<ClientUnits>(&Toml::write(&units)).unwrap(),
        units
    );
    let draw = &units.units["ranger"].draws[0];
    let [stand, walk] = [0, 1].map(|at| &draw.states()[at]);
    // Standing: three idle clips, the first named twice, once from a random frame, at a speed of
    // 0.75 to 1.25; a rise of 2.5 m as its site is built; its key, and no state it waits for.
    let two_and_a_half = Num::int(5) / Num::int(2);
    assert_eq!((stand.rise, walk.rise), (Some(two_and_a_half), None));
    let idle = stand.animation.as_ref().unwrap();
    let paths: Vec<&str> = idle
        .clips()
        .iter()
        .map(|clip| clip.animation.as_str())
        .collect();
    assert_eq!(
        paths,
        [
            "client/animations/a.stand.glb",
            "client/animations/a.stand.glb",
            "client/animations/a.fidget.glb"
        ]
    );
    assert!(idle.idle() && !idle.restart());
    assert_eq!(
        (idle.mode(), idle.start()),
        (AnimationMode::Once, StartFrame::Random)
    );
    let three_quarters = Num::from_bits(Num::ONE.to_bits() * 3 / 4);
    let five_quarters = Num::from_bits(Num::ONE.to_bits() * 5 / 4);
    assert_eq!(
        idle.speed(),
        SpeedRange::new(three_quarters, five_quarters).unwrap()
    );
    assert_eq!(
        (
            stand.key.as_ref().unwrap().as_str(),
            stand.waits_for.as_ref()
        ),
        ("stand", None)
    );
    // Walking: one clip of a stride of 2.5 m, looped from its mode's start, its frame kept across
    // the first two groups, started again as it completes, at its own rate; it lets a standing
    // state finish first.
    let walking = walk.animation.as_ref().unwrap();
    assert_eq!(walking.clips()[0].stride, Some(Num::int(5) / Num::int(2)));
    assert_eq!(
        (walking.mode(), walking.start()),
        (AnimationMode::Loop, StartFrame::Natural)
    );
    assert_eq!(
        (walking.maintain(), walking.restart(), walking.speed()),
        (3, true, SpeedRange::ONE)
    );
    assert_eq!(walk.waits_for.as_ref().unwrap().as_str(), "stand");
    // The step from standing to walking, once backwards, of the same rise.
    let step = &draw.transitions()[0];
    assert_eq!(
        (step.from().as_str(), step.to().as_str()),
        ("stand", "walk")
    );
    let shown = step.shown();
    assert_eq!(
        (shown.animation.as_ref().unwrap().mode(), shown.rise),
        (AnimationMode::OnceBackwards, Some(two_and_a_half))
    );
    // Its clips play on under a mark that stills others'.
    assert_eq!(draw.marked(), MarkedClips::Played);
    // The defaults are not written: a draw stilled by a mark is one of no `marked`.
    let written = Toml::write(&units);
    assert!(!written.contains("natural") && !written.contains("idle = false"));
    let stilled = "[units.a]\ndraws = [{ states = [{ sets = [[]], models = [] }] }]";
    let stilled: ClientUnits = Toml::parse(stilled).unwrap();
    assert!(!Toml::write(&stilled).contains("marked"));

    // No clip; groups past four; a stride of none; a speed of none, or out of order; a
    // transition from a key to itself, of a loop, or that rises by less than 0, or a pair's twice.
    let refusal = |text: &str| {
        Toml::parse::<ClientUnits>(text)
            .unwrap_err()
            .message()
            .to_owned()
    };
    let animated = |animation: &str| {
        format!(
            "[units.a]\ndraws = [{{ states = [{{ sets = [[]], models = [], animation = {animation} }}] }}]"
        )
    };
    let clip = r#"{ animation = "a.glb" }"#;
    let no_clip = "an animation has no clip, or groups past four";
    assert_eq!(
        refusal(&animated(r#"{ clips = [], mode = "loop" }"#)),
        no_clip
    );
    assert_eq!(
        refusal(&animated(&format!(
            "{{ clips = [{clip}], mode = \"loop\", maintain = 16 }}"
        ))),
        no_clip
    );
    let stride = r#"{ clips = [{ animation = "a.glb", stride = "0" }], mode = "loop" }"#;
    assert_eq!(refusal(&animated(stride)), "a clip's stride is not above 0");
    for speed in [r#"["0", "1"]"#, r#"["1.5", "1"]"#] {
        let text = animated(&format!(
            "{{ clips = [{clip}], mode = \"loop\", speed = {speed} }}"
        ));
        assert!(
            refusal(&text).starts_with("a speed range is not above 0 and in order"),
            "{speed}"
        );
    }
    let transitions = |transitions: &str| {
        format!(
            "[units.a]\ndraws = [{{ states = [{{ sets = [[]], models = [] }}], transitions = {transitions} }}]"
        )
    };
    let never = "a transition is from its key to itself, plays other than once, or sinks";
    let to_itself = r#"[{ from = "a", to = "a", models = [] }]"#;
    assert!(refusal(&transitions(to_itself)).starts_with(never));
    let sinks = r#"[{ from = "a", to = "b", models = [], rise = "-1" }]"#;
    assert!(refusal(&transitions(sinks)).starts_with(never));
    let looped = format!(
        "[{{ from = \"a\", to = \"b\", models = [], animation = {{ clips = [{clip}], mode = \"loop\" }} }}]"
    );
    assert!(refusal(&transitions(&looped)).starts_with(never));
    let twice = r#"[{ from = "a", to = "b", models = [] }, { from = "a", to = "b", models = [] }]"#;
    let pair = "a draw has no state, a state of no set or that sinks, or a pair's transition twice";
    assert!(refusal(&transitions(twice)).starts_with(pair));
}

#[test]
fn the_looks_name_each_model_animation_and_wreck_model_and_no_texture() {
    // A tank of one model and one state's animation, whose transition draws another model by
    // another animation, whose variation draws a third model, and whose death throws a wreck of
    // two and a die's wreck of one; a rock, an object of one model and a snowy one; a track's texture and an icon's are
    // files of another kind.
    let text = r#"
        [units.tank]
        draws = [{ states = [
            { sets = [[]], key = "rest", models = [{ model = "client/models/tank.glb" }], animation = { clips = [{ animation = "client/animations/idle.glb" }], mode = "loop" } },
            { sets = [["damaged"]], key = "hurt", models = [{ model = "client/models/tank.glb" }] },
        ], transitions = [
            { from = "rest", to = "hurt", models = [{ model = "client/models/turn.glb" }], animation = { clips = [{ animation = "client/animations/turn.glb" }], mode = "once" } },
        ] }]
        variations = [{ draws = [{ states = [{ sets = [[]], models = [{ model = "client/models/tank_b.glb" }] }] }] }]
        tread = { track = { texture = "client/tracks/tank.ktx2", width = "4" } }
        icon = { texture = "client/icons/tank.ktx2", rect = [0, 0, 8, 8] }

        [[units.tank.death.ways]]
        [units.tank.death.ways.wrecks]
        end = [[{ models = ["client/models/hull.glb", "client/models/gun.glb"], count = 2, offset = ["0", "0", "0"], launch = "still", spin = "0", sink = { delay = "1", rate = "1", gone = "2" } }]]

        [[units.tank.death.dies]]
        wrecks = [[{ models = ["client/models/hatch.glb"], count = 1, offset = ["0", "0", "0"], launch = "still", spin = "0", sink = { delay = "1", rate = "1", gone = "2" } }]]

        [objects.rock]
        models = [{ model = "client/models/rock.glb" }]
        variants = [{ conditions = ["snow"], models = [{ model = "client/models/rock_s.glb" }] }]

        [conditions]
        damaged = { test = "life", above = "0", at_most = "0.5" }
    "#;
    let looks: ClientUnits = Toml::parse(text).unwrap();
    let files: Vec<&str> = looks.model_files().map(PackagePath::as_str).collect();
    assert_eq!(
        files,
        [
            "client/models/tank.glb",
            "client/animations/idle.glb",
            "client/models/tank.glb",
            "client/models/turn.glb",
            "client/animations/turn.glb",
            "client/models/tank_b.glb",
            "client/models/hull.glb",
            "client/models/gun.glb",
            "client/models/hatch.glb",
            "client/models/rock.glb",
            "client/models/rock_s.glb",
        ]
    );
    assert_eq!(ClientUnits::default().model_files().count(), 0);
}

#[test]
fn a_looks_damage_writes_and_reads_back_and_refuses_stages_out_of_order() {
    let damage = |damage: &str| format!("[units.a]\ndraws = []\ndamage = {damage}");
    let text = damage(
        r#"{ stages = [
            { above = "0.5", effects = [
                { play = { system = "smoke" }, at = { node = "smoke01" }, when = { kind = "every", delay_ms = [100, 300] } },
            ] },
            { above = "0", effects = [
                { play = { list = "blast" }, at = { unit = ["-7", "0", "0"] }, when = { kind = "falls" } },
                { play = { system = "fire" }, at = { any_of = ["fire01", "fire02"] }, when = { kind = "after", delay_ms = [0, 0] } },
            ] },
            {},
        ], spreads = [
            { system = "embers", nodes = ["fire01", "fires01"], most = 2, tag = { holds = "aflame" } },
        ] }"#,
    );
    let units: ClientUnits = Toml::parse(&text).unwrap();
    assert_eq!(
        Toml::parse::<ClientUnits>(&Toml::write(&units)).unwrap(),
        units
    );
    let look = units.units["a"].damage.as_ref().unwrap();
    let half = Num::from_bits(Num::ONE.to_bits() / 2);
    let aboves: Vec<_> = look.stages().iter().map(|stage| stage.above).collect();
    assert_eq!(aboves, [Some(half), Some(Num::ZERO), None]);
    let falls = &look.stages()[1].effects[0];
    assert_eq!(
        falls.play,
        StagePlay::List(DeclaredName::new("blast").unwrap())
    );
    assert_eq!(
        falls.at,
        StagePlace::Unit([Num::int(-7), Num::ZERO, Num::ZERO])
    );
    assert_eq!(falls.when, StageWhen::Falls);
    assert_eq!(
        look.stages()[0].effects[0].when,
        StageWhen::Every {
            delay_ms: [100, 300]
        }
    );
    let spread = &look.spreads()[0];
    assert_eq!(spread.most, NonZeroU8::new(2).unwrap());
    assert_eq!(
        spread.tag,
        Some(TagWhen::Holds(DeclaredName::new("aflame").unwrap()))
    );
    // Each name once, the stages' first, then the spreads' new ones.
    assert_eq!(look.nodes(), ["smoke01", "fire01", "fire02", "fires01"]);

    let refused = |damage_text: &str| Toml::parse::<ClientUnits>(&damage(damage_text)).is_err();
    let each = r#"play = { list = "l" }, at = { node = "n" }"#;
    // The last stage of a share, a share at 1, shares that rise, a stage of no share before the
    // last, and no stage at all.
    for stages in [
        r#"[{ above = "0.5" }]"#,
        r#"[{ above = "1" }, {}]"#,
        r#"[{ above = "0.1" }, { above = "0.5" }, {}]"#,
        r#"[{ above = "-0.5" }, {}]"#,
        "[{}, {}]",
        "[]",
    ] {
        assert!(refused(&format!("{{ stages = {stages} }}")), "{stages}");
    }
    // A fall into the first stage, a delay out of order, an empty node, an empty list and one
    // past 32.
    let past: Vec<String> = (0..33).map(|at| format!("\"n{at}\"")).collect();
    for effect in [
        format!(r#"{{ {each}, when = {{ kind = "falls" }} }}"#),
        format!(r#"{{ {each}, when = {{ kind = "after", delay_ms = [2, 1] }} }}"#),
        r#"{ play = { list = "l" }, at = { node = "" }, when = { kind = "after", delay_ms = [0, 0] } }"#.to_owned(),
        r#"{ play = { list = "l" }, at = { any_of = [] }, when = { kind = "after", delay_ms = [0, 0] } }"#.to_owned(),
        format!(
            r#"{{ play = {{ list = "l" }}, at = {{ any_of = [{}] }}, when = {{ kind = "after", delay_ms = [0, 0] }} }}"#,
            past.join(", ")
        ),
    ] {
        assert!(
            refused(&format!(r#"{{ stages = [{{ above = "0", effects = [{effect}] }}, {{}}] }}"#)),
            "{effect}"
        );
    }
    // 32 names hold; a fall into a later stage does.
    let most = (0..32).map(|at| format!("\"n{at}\"")).collect::<Vec<_>>();
    let held = format!(
        r#"{{ stages = [{{ above = "0" }}, {{ effects = [{{ play = {{ list = "l" }}, at = {{ any_of = [{}] }}, when = {{ kind = "falls" }} }}] }}] }}"#,
        most.join(", ")
    );
    assert!(!refused(&held));
    // A spread of no node, and one of none of most.
    assert!(refused(
        r#"{ stages = [{}], spreads = [{ system = "s", nodes = [], most = 1 }] }"#
    ));
    assert!(refused(
        r#"{ stages = [{}], spreads = [{ system = "s", nodes = ["n"], most = 0 }] }"#
    ));
}
