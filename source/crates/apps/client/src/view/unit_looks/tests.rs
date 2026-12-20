use std::sync::Arc;

use campfire_client_files::{
    ActionDoor, Axle, BarrelFlash, ClientUnit, ClientUnits, ClientUnitsFields, ClipRounds,
    DoorDrive, FireBarrel, FireBone, LookVariation, ModelScale, NodeUpgrade, StateBone, Tire,
    TireLook, WheelSide,
};
use campfire_codec::Toml;
use campfire_declarations::ByIdBuilder;
use campfire_names::TagNames;
use campfire_units::{BodyForm, BodyShape, Layer, TypeOrigin};
use campfire_values::{Names, PackagePath};

use super::*;
use crate::view::unit_looks::look_model::NodeStock;
use crate::view::unit_looks::state_barrels::{BarrelAt, FlashAt};
use crate::view::unit_looks::system_at::ModelNode;

#[test]
fn a_type_takes_the_models_of_its_key_in_its_packages_units() {
    let model = |path: &str, hide: &[&str]| ClientModel {
        rounds: Vec::new(),
        stock: Vec::new(),
        model: PackagePath::parse(path).unwrap(),
        scale: ModelScale::ONE,
        hide: hide.iter().map(|&name| name.to_owned()).collect(),
        top: None,
        upgrades: Vec::new(),
        bone: None,
    };
    let tall = |path: &str, top: f32| ClientModel {
        top: ModelTop::new(top),
        ..model(path, &[])
    };
    let units = |entries: Vec<(&str, Vec<ClientModel>)>| -> BTreeMap<_, _> {
        let units = entries
            .into_iter()
            .map(|(name, models)| (DeclaredName::new(name).unwrap(), ClientUnit::still(models)));
        units.collect()
    };
    let looks = |units| {
        ClientUnits::new(ClientUnitsFields {
            units,
            ..ClientUnitsFields::default()
        })
        .unwrap()
    };
    let mut mode = units(vec![
        (
            "tank",
            vec![
                model("client/models/tank.glb", &["tank.flash"]),
                tall("client/models/tread.glb", 1.5),
            ],
        ),
        ("sound", Vec::new()),
    ]);
    // The mode's tank is placed turned −135°, and its door follows its action `launch`; the
    // sound's, an action of no name.
    let tank = mode.get_mut("tank").unwrap();
    tank.placement_angle = Some(Num::int(-135));
    let door = |action: &str| ActionDoor {
        action: DeclaredName::new(action).unwrap(),
        drives: DoorDrive::Deploy,
        lead_ms: 1000,
        opening_ms: 8000,
        open_ms: 2000,
        closing_ms: 7000,
    };
    tank.door = Some(door("launch"));
    mode.get_mut("sound").unwrap().door = Some(door("lost"));
    let other = units(vec![("tank", vec![model("client/models/other.glb", &[])])]);
    let data = ClientLoad::of_looks([looks(mode), looks(other)]);
    // The mode's tank, package 1's tank, a type no package's units name, and the mode's
    // sound, of a look of no models.
    let origin = |package, name: &str| TypeOrigin {
        package,
        name: name.into(),
    };
    let origins: TypeOriginBook = [
        origin(PackageIndex::MODE, "tank"),
        origin(PackageIndex::new(1), "tank"),
        origin(PackageIndex::MODE, "tower"),
        origin(PackageIndex::MODE, "sound"),
    ]
    .into_iter()
    .collect();
    let mut actions = Names::<ActionId>::default();
    let launch = actions.add((PackageIndex::MODE, "launch"));
    let mut names = MatchNames::default();
    names.set_table(Arc::new(actions));
    let types = LookTypes {
        origins: &origins,
        variations: None,
        names: &names,
    };
    let mut scenes = LookScenes::default();
    let looks = UnitLooks::of(types, &data, &mut scenes);
    // Each model's file and the names of the nodes it hides at rest.
    let paths = |unit_type: UnitType| -> Option<Vec<(String, Vec<&str>)>> {
        let models = looks.look(unit_type, None)?;
        let path = |model: &LookModel| scenes.path(model.scene).to_string();
        let hidden = |model: &LookModel| model.rest_nodes().hidden(&scenes);
        Some(
            models
                .iter()
                .map(|model| (path(model), hidden(model)))
                .collect(),
        )
    };
    let types: [UnitType; 4] = origins
        .iter()
        .map(|(unit_type, _)| unit_type)
        .collect::<Vec<_>>()
        .try_into()
        .unwrap();
    let look_nodes = |hidden: &[&'static str]| hidden.to_vec();
    assert_eq!(
        paths(types[0]).unwrap(),
        [
            (
                "package://0/client/models/tank.glb#Scene0".to_owned(),
                look_nodes(&["tank.flash"])
            ),
            (
                "package://0/client/models/tread.glb#Scene0".to_owned(),
                look_nodes(&[])
            ),
        ]
    );
    assert_eq!(
        paths(types[1]).unwrap(),
        [(
            "package://1/client/models/other.glb#Scene0".to_owned(),
            look_nodes(&[])
        )]
    );
    assert_eq!(paths(types[2]), None);
    assert_eq!(paths(types[3]), Some(Vec::new()));
    // The tank's angle; 0 for package 1's tank, which gives none, and for the type of no look.
    let angles = types.map(|unit_type| looks.placement_angle(unit_type));
    assert_eq!(angles, [-135, 0, 0, 0].map(Num::int));
    // The mode's tank's top, its tread's 1.5 m, of a hull whose file gives none; none for
    // package 1's tank, whose file gives none, the type of no look, and the look of no models.
    let tops = types.map(|unit_type| looks.draws(unit_type, None).and_then(LookDraws::top));
    assert_eq!(tops, [Some(1.5), None, None, None]);
    // The mode's tank's door, by its action's id; none for the others, the sound's of no action.
    let tank_door = LookDoor {
        action: launch,
        drives: DoorDrive::Deploy,
        lead_ms: 1000,
        opening_ms: 8000,
        open_ms: 2000,
        closing_ms: 7000,
    };
    let doors = types.map(|unit_type| looks.door(unit_type));
    assert_eq!(doors, [Some(tank_door), None, None, None]);
}

#[test]
fn a_unit_of_a_type_of_variations_draws_its_variations_look_when_the_look_has_as_many() {
    let model = |name: &str, top: f32| ClientModel {
        rounds: Vec::new(),
        stock: Vec::new(),
        model: PackagePath::parse(&format!("client/models/{name}.glb")).unwrap(),
        scale: ModelScale::ONE,
        hide: Vec::new(),
        top: ModelTop::new(top),
        upgrades: Vec::new(),
        bone: None,
    };
    // A variation of a turret turns two tires too.
    let tire = |node: &str, axle, side| Tire {
        node: node.to_owned(),
        axle,
        side,
    };
    let tires = TireLook {
        nodes: vec![
            tire("wheel", Axle::Front, WheelSide::Right),
            tire("hub", Axle::Rear, WheelSide::Left),
        ],
        spin: Num::QUARTER,
        slide: Num::HALF,
    };
    let variation = |name: &str, top: f32, turret: Option<&str>| LookVariation {
        draws: vec![LookDraw::still(vec![model(name, top)])],
        turret: turret.map(str::to_owned),
        turret_pitch: turret.map(|turret| format!("{turret}.elevation")),
        tires: turret.map(|_| tires.clone()),
    };
    let varied = |own: &str, variations: Vec<LookVariation>| ClientUnit {
        variations,
        ..ClientUnit::still(vec![model(own, 0.5)])
    };
    // The technical's look of two variations, of its type's two; the jeep's of three, of its
    // type's two; the truck's of two, of a type of none; the tank's of none, of a type of two.
    let two = || {
        vec![
            variation("one", 1.0, Some("gun")),
            variation("two", 2.0, None),
        ]
    };
    let mut three = two();
    three.push(variation("three", 3.0, None));
    let looks = [
        ("technical", varied("technical", two())),
        ("jeep", varied("jeep", three)),
        ("truck", varied("truck", two())),
        ("tank", varied("tank", Vec::new())),
    ];
    let names = looks.each_ref().map(|&(name, _)| name);
    let units = looks
        .into_iter()
        .map(|(name, look)| (DeclaredName::new(name).unwrap(), look));
    let looks = ClientUnits::new(ClientUnitsFields {
        units: units.collect(),
        ..ClientUnitsFields::default()
    });
    let data = ClientLoad::of_looks([looks.unwrap()]);
    let origins: TypeOriginBook = names
        .map(|name| TypeOrigin {
            package: PackageIndex::MODE,
            name: name.into(),
        })
        .into_iter()
        .collect();
    let [technical, jeep, truck, tank] = [0, 1, 2, 3].map(|at| origins.iter().nth(at).unwrap().0);
    let form = BodyForm::new(BodyShape::circle(Num::ONE).unwrap(), Layer::FIRST);
    let mut variations = ByIdBuilder::default();
    for unit_type in [technical, jeep, tank] {
        variations.set(unit_type, Variations::new([form, form]).unwrap());
    }
    let variations = variations.build();
    let names = MatchNames::default();
    let types = LookTypes {
        origins: &origins,
        variations: Some(&variations),
        names: &names,
    };
    let mut scenes = LookScenes::default();
    let looks = UnitLooks::of(types, &data, &mut scenes);
    let drawn = |unit_type, variation: Option<u8>| {
        let variation = variation.map(Variation::new);
        let models = looks.look(unit_type, variation).unwrap();
        let path = scenes.path(models[0].scene).to_string();
        let name = path.trim_start_matches("package://0/client/models/");
        let name = name.trim_end_matches(".glb#Scene0");
        let top = looks.draws(unit_type, variation).and_then(LookDraws::top);
        (name.to_owned(), top)
    };
    let drawn_as = |name: &str, top: f32| (name.to_owned(), Some(top));
    // The technical's units draw their variations' models and tops, a unit of none, as a build
    // preview, its own, and a place past its look's its own.
    assert_eq!(drawn(technical, Some(0)), drawn_as("one", 1.0));
    assert_eq!(drawn(technical, Some(1)), drawn_as("two", 2.0));
    assert_eq!(drawn(technical, None), drawn_as("technical", 0.5));
    assert_eq!(drawn(technical, Some(2)), drawn_as("technical", 0.5));
    // The first variation turns and pitches its own nodes, and the second none.
    let turret = |place| {
        let models = looks.look(technical, Some(Variation::new(place))).unwrap();
        let turned = models[0].rest_nodes().turned(&scenes);
        turned.map(|node| node.map(str::to_owned))
    };
    let gun = ["gun", "gun.elevation"].map(|node| Some(node.to_owned()));
    assert_eq!([turret(0), turret(1)], [gun, [None, None]]);
    // And its tires, each of its wheel, front left, front right, rear left and rear right, with
    // their spin and slide; the second none.
    let tired = |place| {
        let models = looks.look(technical, Some(Variation::new(place))).unwrap();
        let nodes = models[0].rest_nodes();
        let tires = nodes.tires?;
        Some((nodes.wheel_names(&scenes)?, tires.spin, tires.slide))
    };
    let wheels = [vec![], vec!["wheel"], vec!["hub"], vec![]];
    assert_eq!(tired(0), Some((wheels, Num::QUARTER, Num::HALF)));
    assert_eq!(tired(1), None);
    // The jeep's three looks of two variations, and the truck's two of none, are logged, and
    // each of their units draws its own; the tank's look, which does not vary, is its every
    // variation's.
    assert_eq!(drawn(jeep, Some(1)), drawn_as("jeep", 0.5));
    assert_eq!(drawn(truck, Some(0)), drawn_as("truck", 0.5));
    assert_eq!(drawn(tank, Some(1)), drawn_as("tank", 0.5));
}

#[test]
fn a_draw_draws_the_state_whose_set_best_matches_its_units_conditions() {
    let text = r#"
        [units.barracks]
        draws = [{ states = [
            { sets = [[]], models = [{ model = "day.glb" }] },
            { sets = [["night"]], models = [{ model = "night.glb" }] },
            { sets = [["snow"]], models = [{ model = "snow.glb" }] },
            { sets = [["damaged"], ["damaged", "night"]], models = [{ model = "hurt.glb" }] },
            { sets = [{ names = ["moving"], untested = 1 }], models = [{ model = "walk.glb" }] },
            { sets = [["upgraded"]], models = [{ model = "upgraded.glb" }] },
            { sets = [["waiting"]], models = [{ model = "site.glb" }] },
            { sets = [["wip"]], models = [{ model = "frame.glb" }] },
            { sets = [["engaged"]], models = [{ model = "aim.glb" }] },
        ], ignore = ["snow"] }]

        [conditions]
        antenna = { test = "deploy", stage = "open" }
        damaged = { test = "life", above = "0.25", at_most = "0.5" }
        engaged = { test = "attacking" }
        hatch = { test = "door", door = 1, stage = "open" }
        moving = { test = "moving", still_ms = 250 }
        night = { test = "map" }
        owned = { test = "owned" }
        snow = { test = "map" }
        upgraded = { test = "tag", tag = "weapon_upgrade" }
        waiting = { test = "site", stage = "waiting" }
        wip = { test = "site", stage = "started" }
        zap = { test = "attack", group = 1, phase = "reloading" }
        zing = { test = "attack", group = 1 }
        zombie = { test = "dead" }
        zoom = { test = "steer", stage = "center_to_left" }
    "#;
    let mut tags = TagNames::default();
    let upgrade = tags.names_mut().add("weapon_upgrade");
    let mut names = MatchNames::default();
    names.set_tags(tags);
    let origins: TypeOriginBook = [TypeOrigin {
        package: PackageIndex::MODE,
        name: "barracks".into(),
    }]
    .into_iter()
    .collect();
    let barracks = origins.iter().next().unwrap().0;
    let looks_on = |map: &[&str]| {
        let mut data = ClientLoad::of_looks([Toml::parse::<ClientUnits>(text).unwrap()]);
        data.map_conditions = map
            .iter()
            .map(|name| DeclaredName::new(name).unwrap())
            .collect();
        let types = LookTypes {
            origins: &origins,
            variations: None,
            names: &names,
        };
        let mut scenes = LookScenes::default();
        let looks = UnitLooks::of(types, &data, &mut scenes);
        (looks, scenes)
    };
    // The tested conditions' bits, by name: antenna 0, damaged 1, engaged 2, hatch 3, moving 4,
    // owned 5, upgraded 6, waiting 7, wip 8, zap 9, zing 10, zombie 11, zoom 12; the map's are
    // none.
    let [
        antenna,
        damaged,
        engaged,
        hatch,
        moving,
        owned,
        upgraded,
        waiting,
        wip,
        zap,
        zing,
        zombie,
        zoom,
    ] = std::array::from_fn(ConditionBits::bit);
    let drawn = |(looks, scenes): &(UnitLooks, LookScenes), held: ConditionBits| {
        let draw = &looks.draws(barracks, None).unwrap().draws()[0];
        let model = &draw.states()[draw.best(held)].shown.models[0];
        let path = scenes.path(model.scene).to_string();
        path.trim_start_matches("package://0/")
            .trim_end_matches(".glb#Scene0")
            .to_owned()
    };
    // On a night map of snow, whose snow the draw ignores: at rest the night state, of 1 in
    // common, past the default's none and the snow's, which lacks its ignored snow. Damaged:
    // the damaged night, of 2. Moving: the night still, of 1 and none lacked, past the walk's 1
    // and its untested condition lacked, as its set of `moving` and `rubble`, a condition of no
    // test, drew. Upgraded: the night, first of a tie of 1 and none.
    let night = looks_on(&["night", "snow"]);
    let rest = &night.0.draws(barracks, None).unwrap().draws()[0];
    assert_eq!(rest.rest, 1);
    assert_eq!(drawn(&night, ConditionBits::NONE), "night");
    assert_eq!(drawn(&night, damaged), "hurt");
    assert_eq!(drawn(&night, moving), "night");
    assert_eq!(drawn(&night, upgraded), "night");
    // On a day map: the default at rest, the damaged state of 1, and the upgraded of 1.
    let day = looks_on(&[]);
    assert_eq!(day.0.draws(barracks, None).unwrap().draws()[0].rest, 0);
    assert_eq!(drawn(&day, ConditionBits::NONE), "day");
    assert_eq!(drawn(&day, damaged | moving), "hurt");
    assert_eq!(drawn(&day, upgraded), "upgraded");
    assert_eq!([drawn(&day, waiting), drawn(&day, wip)], ["site", "frame"]);
    // Engaged, while its unit has an attack target: the aim; once the target is gone, the day.
    assert_eq!(
        [drawn(&day, engaged), drawn(&day, ConditionBits::NONE)],
        ["aim", "day"]
    );

    // What a unit holds: its tag; its walk while it moved within 250 ms; its life above a
    // quarter and at most half of its most, 3 of 8; its site's stage.
    let tests = day.0.tests(barracks).unwrap();
    let still = UnitFacts {
        tags: TagSet::default(),
        walks: false,
        still_for: Duration::ZERO,
        life: Some([Num::int(8), Num::int(8)]),
        site: None,
        dead: false,
        owned: false,
        attacking: false,
        attacks: 0,
        doors: 0,
        deploy: None,
        steer: None,
    };
    assert_eq!(tests.held(still), ConditionBits::NONE);
    // Dead: zombie.
    let dead = UnitFacts {
        dead: true,
        ..still
    };
    assert_eq!(tests.held(dead), zombie);
    // Of an owner: owned.
    let held = UnitFacts {
        owned: true,
        ..still
    };
    assert_eq!(tests.held(held), owned);
    // An attack target: engaged, which no time ends, as its unit's progress changes with it.
    let engaging = UnitFacts {
        attacking: true,
        ..still
    };
    assert_eq!(tests.held(engaging), engaged);
    // A weapon of the second group reloads: zap, and zing, of any phase; one of the second
    // between shots, zing alone; one of the first, none.
    let attacking = |group, phase| UnitFacts {
        attacks: UnitFacts::attack_bit(group, phase).unwrap(),
        ..still
    };
    assert_eq!(
        [
            tests.held(attacking(1, AttackPhase::Reloading)),
            tests.held(attacking(0, AttackPhase::Reloading)),
            tests.held(attacking(1, AttackPhase::Between)),
        ],
        [zap | zing, ConditionBits::NONE, zing]
    );
    // Four bits a group: the second's reload is bit 7, the sixteenth's last bit 63, and the
    // second's at any phase bits 4 to 7; a seventeenth has none.
    assert_eq!(UnitFacts::attack_bits(1), Some(0b1111_0000));
    assert_eq!(UnitFacts::attack_bits(16), None);
    assert_eq!(
        UnitFacts::attack_bit(1, AttackPhase::Reloading),
        Some(1 << 7)
    );
    assert_eq!(
        UnitFacts::attack_bit(15, AttackPhase::Reloading),
        Some(1 << 63)
    );
    assert_eq!(UnitFacts::attack_bit(16, AttackPhase::PreAttack), None);
    // Its second door open: hatch; opening or its first open, none. Three bits a door: the
    // second's open is bit 4, the tenth's closing bit 29; an eleventh has none.
    let door = |door, stage| UnitFacts {
        doors: UnitFacts::door_bit(door, stage).unwrap(),
        ..still
    };
    assert_eq!(
        [
            tests.held(door(1, DoorStage::Open)),
            tests.held(door(1, DoorStage::Opening)),
            tests.held(door(0, DoorStage::Open)),
        ],
        [hatch, ConditionBits::NONE, ConditionBits::NONE]
    );
    // Deployed: antenna; unpacking, none.
    let deployed = |stage| UnitFacts {
        deploy: Some(stage),
        ..still
    };
    assert_eq!(
        [
            tests.held(deployed(DoorStage::Open)),
            tests.held(deployed(DoorStage::Opening)),
        ],
        [antenna, ConditionBits::NONE]
    );
    // Steering into its left: zoom; back from it, none.
    let steering = |stage| UnitFacts {
        steer: Some(stage),
        ..still
    };
    assert_eq!(
        [
            tests.held(steering(SteerStage::CenterToLeft)),
            tests.held(steering(SteerStage::LeftToCenter)),
        ],
        [zoom, ConditionBits::NONE]
    );
    assert_eq!(UnitFacts::door_bit(1, DoorStage::Open), Some(1 << 4));
    assert_eq!(UnitFacts::door_bit(9, DoorStage::Closing), Some(1 << 29));
    assert_eq!(UnitFacts::door_bit(10, DoorStage::Opening), None);
    let built = |stage| UnitFacts {
        site: Some(stage),
        ..still
    };
    assert_eq!(
        [SiteStage::Waiting, SiteStage::Started].map(|stage| tests.held(built(stage))),
        [waiting, wip]
    );
    let tagged = UnitFacts {
        tags: [upgrade].into_iter().collect(),
        ..still
    };
    assert_eq!(tests.held(tagged), upgraded);
    let walking = |ms| UnitFacts {
        walks: true,
        still_for: Duration::from_millis(ms),
        ..still
    };
    assert_eq!(
        [0, 250, 251].map(|ms| tests.held(walking(ms))),
        [moving, moving, ConditionBits::NONE]
    );
    let alive = |current| UnitFacts {
        life: Some([Num::int(current), Num::int(8)]),
        ..still
    };
    assert_eq!(
        [2, 3, 4, 5].map(|current| tests.held(alive(current))),
        [ConditionBits::NONE, damaged, damaged, ConditionBits::NONE]
    );
    assert_eq!(
        tests.held(UnitFacts {
            life: None,
            ..still
        }),
        ConditionBits::NONE
    );
    assert_eq!(tests.timed(), moving | zap | zing);
}

#[test]
fn a_unit_holds_or_lacks_a_maps_condition_by_its_own_tags() {
    let text = r#"
        [units.hut]
        draws = [{ states = [
            { sets = [[]], models = [{ model = "clear.glb" }] },
            { sets = [["snow"]], models = [{ model = "snow.glb" }] },
        ] }]

        [conditions]
        snow = { test = "map", own = { held = "own_snow", lacked = "own_clear" } }
    "#;
    let mut tags = TagNames::default();
    let own_snow = tags.names_mut().add("own_snow");
    let own_clear = tags.names_mut().add("own_clear");
    let mut names = MatchNames::default();
    names.set_tags(tags);
    let origins: TypeOriginBook = [TypeOrigin {
        package: PackageIndex::MODE,
        name: "hut".into(),
    }]
    .into_iter()
    .collect();
    let hut = origins.iter().next().unwrap().0;
    let held_on = |map: &[&str]| {
        let mut data = ClientLoad::of_looks([Toml::parse::<ClientUnits>(text).unwrap()]);
        data.map_conditions = map
            .iter()
            .map(|name| DeclaredName::new(name).unwrap())
            .collect();
        let types = LookTypes {
            origins: &origins,
            variations: None,
            names: &names,
        };
        let looks = UnitLooks::of(types, &data, &mut LookScenes::default());
        let tests = looks.tests(hut).unwrap();
        let of = |held: &[Tag]| {
            let facts = UnitFacts {
                tags: held.iter().copied().collect(),
                walks: false,
                still_for: Duration::ZERO,
                life: None,
                site: None,
                dead: false,
                owned: false,
                attacking: false,
                attacks: 0,
                doors: 0,
                deploy: None,
                steer: None,
            };
            tests.held(facts)
        };
        [
            of(&[]),
            of(&[own_snow]),
            of(&[own_clear]),
            of(&[own_snow, own_clear]),
        ]
    };
    // The snow is a tested condition, bit 0. On a snowy map a unit holds it but of its own clear
    // weather; on a clear map, only of its own snow, which wins over its own clear weather.
    let [none, snow] = [ConditionBits::NONE, ConditionBits::bit(0)];
    assert_eq!(held_on(&["snow"]), [snow, snow, none, snow]);
    assert_eq!(held_on(&[]), [none, snow, none, snow]);
}

#[test]
fn a_package_tests_as_many_conditions_as_its_bits_hold_and_lacks_one_past_them() {
    // 257 conditions of a death, `c000` to `c256` in their names' order: the first 256 tested,
    // each by its place, past Zero Hour's 75 and the 64 of one word, and the last lacked, so a
    // dead unit holds every bit.
    let conditions: BTreeMap<DeclaredName, ConditionTest> = (0..=ConditionBits::MOST)
        .map(|at| {
            (
                DeclaredName::new(&format!("c{at:03}")).unwrap(),
                ConditionTest::Dead,
            )
        })
        .collect();
    let PackageTests { tests, known } = UnitTests::of(&conditions, &[], &MatchNames::default());
    let of = |at: usize| known[&DeclaredName::new(&format!("c{at:03}")).unwrap()];
    assert_eq!(
        [of(0), of(64), of(255), of(256)],
        [
            Known::Tested(0),
            Known::Tested(64),
            Known::Tested(255),
            Known::Lacked
        ]
    );
    let dead = UnitFacts {
        tags: TagSet::default(),
        walks: false,
        still_for: Duration::ZERO,
        life: None,
        site: None,
        dead: true,
        owned: false,
        attacking: false,
        attacks: 0,
        doors: 0,
        deploy: None,
        steer: None,
    };
    assert_eq!(tests.held(dead), !ConditionBits::NONE);
    assert_eq!(
        tests.held(UnitFacts {
            dead: false,
            ..dead
        }),
        ConditionBits::NONE
    );
}

#[test]
fn a_gattling_draws_its_state_of_each_stage_and_of_its_fall_while_it_attacks() {
    // Its states as Zero Hour's Gattling tank names them, each stage and the fall the tag its
    // modifier gives.
    let text = r#"
        [units.gattling]
        draws = [{ states = [
            { sets = [[]], models = [{ model = "rest.glb" }] },
            { sets = [["attacking"]], models = [{ model = "spin.glb" }] },
            { sets = [["attacking", "continuous_fire_mean"]], models = [{ model = "mean.glb" }] },
            { sets = [["attacking", "continuous_fire_fast"]], models = [{ model = "fast.glb" }] },
            { sets = [["attacking", "continuous_fire_slow"]], models = [{ model = "slow.glb" }] },
        ] }]

        [conditions]
        attacking = { test = "attacking" }
        continuous_fire_fast = { test = "tag", tag = "continuous_fire_fast" }
        continuous_fire_mean = { test = "tag", tag = "continuous_fire_mean" }
        continuous_fire_slow = { test = "tag", tag = "continuous_fire_slow" }
    "#;
    let mut tags = TagNames::default();
    let [mean, fast, slow] = [
        "continuous_fire_mean",
        "continuous_fire_fast",
        "continuous_fire_slow",
    ]
    .map(|name| tags.names_mut().add(name));
    let mut names = MatchNames::default();
    names.set_tags(tags);
    let origins: TypeOriginBook = [TypeOrigin {
        package: PackageIndex::MODE,
        name: "gattling".into(),
    }]
    .into_iter()
    .collect();
    let gattling = origins.iter().next().unwrap().0;
    let data = ClientLoad::of_looks([Toml::parse::<ClientUnits>(text).unwrap()]);
    let types = LookTypes {
        origins: &origins,
        variations: None,
        names: &names,
    };
    let mut scenes = LookScenes::default();
    let looks = UnitLooks::of(types, &data, &mut scenes);
    let tests = looks.tests(gattling).unwrap();
    let draw = &looks.draws(gattling, None).unwrap().draws()[0];
    let drawn = |attacking: bool, tag: Option<Tag>| {
        let facts = UnitFacts {
            tags: tag.into_iter().collect(),
            walks: false,
            still_for: Duration::ZERO,
            life: None,
            site: None,
            dead: false,
            owned: false,
            attacking,
            attacks: 0,
            doors: 0,
            deploy: None,
            steer: None,
        };
        let model = &draw.states()[draw.best(tests.held(facts))].shown.models[0];
        let path = scenes.path(model.scene).to_string();
        path.trim_start_matches("package://0/")
            .trim_end_matches(".glb#Scene0")
            .to_owned()
    };
    // At rest, then attacking below every stage, at each stage, and fallen from one.
    assert_eq!(
        [
            drawn(false, None),
            drawn(true, None),
            drawn(true, Some(mean)),
            drawn(true, Some(fast)),
            drawn(true, Some(slow)),
        ],
        ["rest", "spin", "mean", "fast", "slow"]
    );
}

#[test]
fn a_models_upgrade_shows_and_hides_its_nodes_over_its_states_while_its_unit_holds_it() {
    // A tank of its flag hidden; its armor, tested by bit 2, shows the flag and hides the hatch;
    // its paint, a map's condition every unit holds, hides the hull; a map's condition the map
    // lacks, which none holds, shows the hatch. Its second weapon group's clip shows two rounds, a
    // rocket and then a rocket and the flag. Its node's stock shows three boxes, the last of the
    // hatch too.
    let upgrade = |condition: &str, show: &[&str], hide: &[&str]| NodeUpgrade {
        condition: DeclaredName::new(condition).unwrap(),
        show: show.iter().map(|&node| node.to_owned()).collect(),
        hide: hide.iter().map(|&node| node.to_owned()).collect(),
    };
    let round = |nodes: &[&str]| nodes.iter().map(|&node| node.to_owned()).collect();
    let tank = ClientModel {
        rounds: vec![ClipRounds {
            slot: 1,
            rounds: vec![round(&["rocket01"]), round(&["rocket02", "flag"])],
        }],
        stock: vec![
            round(&["box01"]),
            round(&["box02"]),
            round(&["box03", "hatch"]),
        ],
        model: PackagePath::parse("tank.glb").unwrap(),
        scale: ModelScale::ONE,
        hide: vec!["flag".to_owned()],
        top: None,
        upgrades: vec![
            upgrade("armor", &["flag"], &["hatch"]),
            upgrade("paint", &[], &["hull"]),
            upgrade("rubble", &["hatch"], &[]),
        ],
        bone: None,
    };
    let name = |name: &str| DeclaredName::new(name).unwrap();
    let known = BTreeMap::from([
        (name("armor"), Known::Tested(2)),
        (name("paint"), Known::Held),
        (name("rubble"), Known::Lacked),
    ]);
    let source = ModelSource {
        package: PackageIndex::MODE,
        turret: TurretNames::of(None, None),
        tires: None,
        known: Some(&known),
        damage: &[],
    };
    let mut scenes = LookScenes::default();
    let models = LookModel::all(source, &[tank], &mut scenes);
    let [model] = <[LookModel; 1]>::try_from(models).unwrap();
    let hidden = |held, lacks: &[u16]| model.held_nodes(held, lacks, None).hidden(&scenes);
    let stocked = |left, most| {
        let stock = NodeStock::of(left, most);
        model
            .held_nodes(ConditionBits::NONE, &[], stock)
            .hidden(&scenes)
    };
    // Its names in the order it first names them: the flag, the hatch, the hull and the two
    // rockets. Unarmored: the hull; armored, bit 2: the flag shown, the hatch hidden, and the
    // hull. A clip that lacks no round shows both, the flag too, over its state; one round lacked
    // hides the first rocket; the first group's lack hides none; both lacked hide both rockets
    // and the flag.
    assert_eq!(hidden(ConditionBits::NONE, &[]), ["hull"]);
    assert_eq!(hidden(ConditionBits::bit(2), &[]), ["hatch", "hull"]);
    assert_eq!(hidden(ConditionBits::bit(3), &[2, 0]), ["hull"]);
    assert_eq!(hidden(ConditionBits::NONE, &[0, 1]), ["hull", "rocket01"]);
    assert_eq!(
        hidden(ConditionBits::bit(2), &[0, 2]),
        ["flag", "hatch", "hull", "rocket01", "rocket02"]
    );
    assert!(model.shows_rounds());
    // A stock shows ⌈3 × left / most⌉ boxes, the hatch with the last over its upgrades: 334 of
    // 1000 is 1.002 of 3, so 2 boxes; 333 is 0.999, so 1; 1 is 0.003, so 1; none left hides all
    // three; a full stock, or more than full, shows all three; a most of 0 is no stock, whose
    // boxes its state and upgrades show and hide, as a unit of no node.
    assert_eq!(stocked(1000, 1000), ["hull"]);
    assert_eq!(stocked(2000, 1000), ["hull"]);
    assert_eq!(stocked(334, 1000), ["hatch", "hull", "box03"]);
    assert_eq!(stocked(333, 1000), ["hatch", "hull", "box02", "box03"]);
    assert_eq!(stocked(1, 1000), ["hatch", "hull", "box02", "box03"]);
    assert_eq!(
        stocked(0, 1000),
        ["hatch", "hull", "box01", "box02", "box03"]
    );
    assert_eq!(NodeStock::of(5, 0), None);
    assert!(model.shows_stock());
    // Its upgrades test bit 2 alone; a source of no conditions holds none.
    assert_eq!(model.upgraded(), ConditionBits::bit(2));
    let still = ModelSource::still(PackageIndex::MODE);
    let tank = LookModel::all(still, &[model_file()], &mut scenes);
    assert_eq!(tank[0].upgraded(), ConditionBits::NONE);
    // A look of the same file is of the same scene, its names at the places the first gave
    // them, and its new one, `hatch` already placed, adds none.
    assert_eq!(tank[0].scene, model.scene);
    assert_eq!(
        scenes
            .names(model.scene)
            .iter()
            .map(|name| &**name)
            .collect::<Vec<_>>(),
        [
            "flag", "hatch", "hull", "rocket01", "rocket02", "box01", "box02", "box03"
        ]
    );
    assert_eq!(
        scenes.place(model.scene, "hatch"),
        scenes.place(tank[0].scene, "hatch")
    );
    assert_eq!(scenes.place(model.scene, "turret"), None);

    // A scene holds 256 names: a model that hides 257 hides the first 256, and the last, logged,
    // masks nothing, alone or after.
    let many = ClientModel {
        model: PackagePath::parse("many.glb").unwrap(),
        hide: (0..257).map(|at| format!("node{at}")).collect(),
        ..model_file()
    };
    let models = LookModel::all(still, &[many.clone(), many], &mut scenes);
    for model in &models {
        let hidden = model.rest_nodes().hidden(&scenes);
        assert_eq!(hidden.len(), 256);
        assert_eq!((hidden[0], hidden[255]), ("node0", "node255"));
    }
    assert_eq!(scenes.place(models[0].scene, "node256"), None);
}

/// A model file of an upgrade of a condition, as a look of no conditions reads it.
fn model_file() -> ClientModel {
    ClientModel {
        rounds: Vec::new(),
        stock: Vec::new(),
        model: PackagePath::parse("tank.glb").unwrap(),
        scale: ModelScale::ONE,
        hide: Vec::new(),
        top: None,
        upgrades: vec![NodeUpgrade {
            condition: DeclaredName::new("armor").unwrap(),
            show: Vec::new(),
            hide: vec!["hatch".to_owned()],
        }],
        bone: None,
    }
}

#[test]
fn a_draw_stands_still_under_a_stilling_mark_unless_its_look_plays_it_on() {
    let draw = |marked| DrawStates {
        states: Box::new([]),
        rest: 0,
        transitions: Box::new([]),
        marked,
        system_bones: SystemBones::Placed,
    };
    let (stilled, played) = (draw(MarkedClips::Stilled), draw(MarkedClips::Played));
    assert!(stilled.stands(true));
    assert!(!stilled.stands(false));
    assert!(!played.stands(true));
    assert!(!played.stands(false));
}

#[test]
fn a_states_barrels_are_places_in_the_scene_of_their_model() {
    // A state of a tank and a gun: slot 0 fires from the gun's `muzzle`, flashing its
    // `muzzle.flash` 80 ms, then from a barrel of no bone; slot 1 names the model at place 2,
    // which the state holds none of.
    let barrel = |bone: Option<&str>, flash: Option<&str>| FireBarrel {
        bone: bone.map(str::to_owned),
        flash: flash.map(|node| BarrelFlash {
            node: node.to_owned(),
            ms: 80,
        }),
    };
    let bones = [
        FireBone {
            slot: 0,
            model: 1,
            barrels: vec![
                barrel(Some("muzzle"), Some("muzzle.flash")),
                barrel(None, None),
            ],
        },
        FireBone {
            slot: 1,
            model: 2,
            barrels: vec![barrel(Some("muzzle"), Some("muzzle.flash"))],
        },
    ];
    let file = |name: &str| ClientModel {
        model: PackagePath::parse(name).unwrap(),
        upgrades: Vec::new(),
        ..model_file()
    };
    let mut scenes = LookScenes::default();
    let still = ModelSource::still(PackageIndex::MODE);
    let models = LookModel::all(still, &[file("tank.glb"), file("gun.glb")], &mut scenes);
    let barrels = StateBarrels::all(&bones, &models, &mut scenes);
    // Its systems: a smoke at the gun's `vent`, of the effects' second system; a smoke of a model
    // it does not show, at its unit; and a system the effects lack, which runs not.
    let name = |text: &str| DeclaredName::new(text).unwrap();
    let state_system = |system: &str, bone: Option<(u8, &str)>| StateSystem {
        system: name(system),
        bone: bone.map(|(model, node)| StateBone {
            model,
            node: node.to_owned(),
        }),
    };
    let systems = [
        state_system("smoke", Some((1, "vent"))),
        state_system("smoke", Some((2, "vent"))),
        state_system("lost", None),
    ];
    let ids = BTreeMap::from([
        (name("fire"), SystemId::nth(0)),
        (name("smoke"), SystemId::nth(1)),
    ]);
    let systems = SystemAt::all(&systems, &models, &ids, &mut scenes);
    let gun = models[1].scene;
    let place = |name: &str| scenes.place(gun, name);
    assert_eq!(scenes.names(models[0].scene).len(), 0);
    assert_eq!(
        scenes
            .names(gun)
            .iter()
            .map(|name| &**name)
            .collect::<Vec<_>>(),
        ["muzzle", "muzzle.flash", "vent"]
    );
    let vent = ModelNode {
        model: 1,
        node: place("vent").unwrap(),
    };
    let smoke = SystemId::nth(1);
    assert_eq!(
        *systems,
        [
            SystemAt {
                system: smoke,
                bone: Some(vent),
            },
            SystemAt {
                system: smoke,
                bone: None,
            },
        ]
    );
    let flash = FlashAt {
        node: place("muzzle.flash").unwrap(),
        time: Duration::from_millis(80),
    };
    let fires = BarrelAt {
        bone: place("muzzle"),
        flash: Some(flash),
    };
    let bare = BarrelAt {
        bone: None,
        flash: None,
    };
    assert_eq!(
        *barrels,
        [
            StateBarrels {
                slot: 0,
                model: 1,
                barrels: Box::new([fires, bare]),
            },
            StateBarrels {
                slot: 1,
                model: 2,
                barrels: Box::new([bare]),
            },
        ]
    );
}
