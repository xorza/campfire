use bevy::camera::Camera3d;
use bevy::ecs::entity::Entity;
use bevy::ecs::world::World;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key as LogicalKey, KeyboardInput, NativeKey};
use bevy::math::Vec2;
use bevy::transform::components::Transform;
use bevy::window::{PrimaryWindow, Window, WindowResolution};
use campfire_client_files::{Chord, HudFile, Key, KeysFile};
use campfire_codec::Toml;
use campfire_common::{PlayerSlot, Tick, Ticks};
use campfire_interaction::Riding;
use campfire_math::Vec3;
use campfire_names::TagNames;
use campfire_production::Sold;
use campfire_sim::{EntityIndex, IdAllocator, Position};
use campfire_units::{Destination, Leader, Owner, SpawnOf, TagBook};
use campfire_values::{Tag, TagSet, Team};

use super::*;
use crate::pointer::unit_picking::UnderMouse;
use crate::selection_keys::key_targets::step;
use crate::selection_keys::own_units::OwnUnit;
use crate::test_app;
use crate::view::camera_rig::CameraRig;
use crate::view::drawing::DrawingOf;

/// The mode's tags of the tests: a worker, a hero, a structure and a command center.
struct Tags {
    names: TagNames,
    dozer: Tag,
    hero: Tag,
    structure: Tag,
    center: Tag,
}

impl Tags {
    fn new() -> Self {
        let mut names = TagNames::new(&[]);
        let [dozer, hero, structure, center] = ["dozer", "hero", "structure", "command_center"]
            .map(|name| names.names_mut().add(name));
        Self {
            names,
            dozer,
            hero,
            structure,
            center,
        }
    }

    /// The sets of a Zero Hour skirmish's file, less its aircraft.
    fn sets(&self) -> SelectionSets {
        let text = r#"
            army = "all:!structure:!dozer"
            workers = "all:dozer"
            heroes = "all:hero"
            bases = ["all:command_center", "all:structure"]
        "#;
        let file: SelectingFile = Toml::parse(text).unwrap();
        SelectionSets::resolve(&file, &self.names).unwrap()
    }
}

#[test]
fn a_step_goes_by_stable_id_and_wraps() {
    let mut ids = IdAllocator::default();
    let [two, five, nine] = [(); 3].map(|()| ids.allocate());
    let units = [nine, two, five];
    // Next from 5 takes 9, then from 9 wraps to 2; previous from nothing takes 9, from 2 wraps
    // to 9, from 9 takes 5.
    assert_eq!(step(units, Some(five), StepWay::Next), Some(nine));
    assert_eq!(step(units, Some(nine), StepWay::Next), Some(two));
    assert_eq!(step(units, None, StepWay::Next), Some(two));
    assert_eq!(step(units, None, StepWay::Previous), Some(nine));
    assert_eq!(step(units, Some(two), StepWay::Previous), Some(nine));
    assert_eq!(step(units, Some(nine), StepWay::Previous), Some(five));
    // From a unit not among them, it steps from its place; alone, a unit steps to itself; none
    // steps to none.
    let others = [two, nine];
    assert_eq!(step(others, Some(five), StepWay::Next), Some(nine));
    assert_eq!(step(others, Some(five), StepWay::Previous), Some(two));
    assert_eq!(step([five], Some(five), StepWay::Next), Some(five));
    assert_eq!(step([], Some(five), StepWay::Next), None);
}

#[test]
fn a_set_adds_the_screen_s_units_not_selected_then_the_map_s() {
    let mut ids = IdAllocator::default();
    let [shown, also_shown, far] = [(); 3].map(|()| ids.allocate());
    // The screen shows two of the set, the map holds a third.
    let set = |area, out: &mut Vec<StableId>| {
        out.extend([shown, also_shown]);
        if area == ShownArea::Map {
            out.push(far);
        }
    };
    let mut found = Vec::new();
    let mut selection = Selection::default();
    // From nothing: the screen's two.
    assert!(take_set(&mut selection, set, &mut found));
    assert_eq!(selection.get(), [shown, also_shown]);
    // With all of them selected: the map's, the far one joining.
    assert!(take_set(&mut selection, set, &mut found));
    assert_eq!(selection.get(), [shown, also_shown, far]);
    // Once all of the map's are too, nothing changes, and a set of none leaves the selection.
    assert!(!take_set(&mut selection, set, &mut found));
    assert!(!take_set(&mut selection, |_, _| {}, &mut found));
    assert_eq!(selection.get(), [shown, also_shown, far]);
}

#[test]
fn a_file_s_sets_take_their_tags_and_an_act_of_no_set_is_named() {
    let tags = Tags::new();
    let sets = tags.sets();
    let of = |tags: &[Tag]| tags.iter().fold(TagSet::NONE, |set, &tag| set.with(tag));
    let (tank, dozer) = (of(&[]), of(&[tags.dozer]));
    let (center, barracks) = (of(&[tags.structure, tags.center]), of(&[tags.structure]));
    let hero = of(&[tags.hero]);
    // The army takes the tank and the hero, not the dozer or a structure; the workers the dozer.
    let takes = |set, unit| sets.takes(set, unit);
    let units = [tank, dozer, center, hero];
    assert_eq!(
        units.map(|unit| takes(UnitSet::Army, unit)),
        [true, false, false, true]
    );
    assert_eq!(
        units.map(|unit| takes(UnitSet::Workers, unit)),
        [false, true, false, false]
    );
    assert_eq!(
        units.map(|unit| takes(UnitSet::Heroes, unit)),
        [false, false, false, true]
    );
    // The file gives no aircraft, which takes none.
    assert_eq!(units.map(|unit| takes(UnitSet::Aircraft, unit)), [false; 4]);
    // A command center is the first tier of the bases, another structure the second, a tank none.
    let tiers = [center, barracks, tank].map(|unit| sets.base_tier(unit));
    assert_eq!(tiers, [Some(0), Some(1), None]);
    // A worker is idle as it stands idle.
    let mut ids = IdAllocator::default();
    let mut unit = |tags, idle| OwnUnit {
        id: ids.allocate(),
        unit_type: UnitType::new(0),
        tags,
        walks: true,
        rides: None,
        at: Vec2::ZERO,
        idle,
    };
    let idle = [unit(dozer, true), unit(dozer, false), unit(tank, true)];
    assert_eq!(
        idle.map(|unit| sets.is_idle_worker(&unit)),
        [true, false, false]
    );
    // Keys of select aircraft, select army and the idle worker: the aircraft's alone is named;
    // with no set at all, the button's idle worker too, and a file of a tag the match lacks
    // fails.
    let input = InputMap::new(KeysFile {
        cast: Vec::new(),
        select_army: vec![Chord::plain(Key::KeyQ)],
        select_aircraft: vec![Chord::plain(Key::KeyW)],
        idle_worker: vec![Chord::plain(Key::KeyI)],
        ..KeysFile::default()
    });
    assert_eq!(
        sets.unset(&input, IdleWorkers::Hidden),
        [Act::SelectAircraft]
    );
    let none = SelectionSets::default();
    let unset = [Act::SelectArmy, Act::SelectAircraft, Act::IdleWorker];
    assert_eq!(none.unset(&input, IdleWorkers::Hidden), unset);
    assert_eq!(none.unset(&InputMap::default(), IdleWorkers::Hidden), []);
    assert_eq!(
        none.unset(&InputMap::default(), IdleWorkers::Counted),
        [Act::IdleWorker]
    );
    let unknown: SelectingFile = Toml::parse(r#"heroes = "all:avatar""#).unwrap();
    assert!(SelectionSets::resolve(&unknown, &tags.names).is_err());
}

#[test]
fn the_keys_step_through_the_player_s_units_and_the_button_counts_its_idle_workers() {
    let tags = Tags::new();
    let mut app = test_app::view();
    test_app::play(&mut app);
    app.insert_resource(MatchHud(HudFile {
        idle_workers: IdleWorkers::Counted,
        ..HudFile::default()
    }));
    app.insert_resource(EngineText::english());
    app.insert_resource(InputMap::new(KeysFile {
        next_unit: vec![Chord::plain(Key::KeyN)],
        next_worker: vec![Chord::plain(Key::KeyK)],
        idle_worker: vec![Chord::plain(Key::KeyI)],
        select_hero: vec![Chord::plain(Key::KeyH)],
        view_base: vec![Chord::plain(Key::KeyV)],
        ..KeysFile::default()
    }));
    app.init_resource::<ButtonInput<KeyCode>>();
    app.add_message::<SelectionVoice>();
    app.insert_resource(CameraRig::new(CameraRig::DEFAULT, Vec2::ZERO, None));
    // A type for each kind: a tank, a dozer, a hero, a command center and a barracks.
    let types = [0, 1, 2, 3, 4].map(UnitType::new);
    let of = |tags: &[Tag]| tags.iter().fold(TagSet::NONE, |set, &tag| set.with(tag));
    let book = [
        of(&[]),
        of(&[tags.dozer]),
        of(&[tags.hero]),
        of(&[tags.structure, tags.center]),
        of(&[tags.structure]),
    ];
    app.insert_resource(TagBook::new(0, [], types.into_iter().zip(book)));
    app.add_plugins(SelectionKeysPlugin);
    app.world_mut().insert_resource(tags.sets());
    // The client plays slot 1. An idle dozer at (10, 20), a tank, a dozer that walks, a transport
    // at (40, 50) and the hero riding it, a command center at (60, 70), a barracks, and another
    // player's dozer, idle.
    let mut ids = IdAllocator::default();
    let mut unit = |app: &mut App, player_slot, kind: usize, at: (i32, i32)| {
        let parts = (
            ids.allocate(),
            Owner::new(PlayerSlot::new(player_slot)),
            types[kind],
            Position::from((at.0, 0, at.1)),
        );
        let entity = app.world_mut().spawn(parts).id();
        *app.world().get::<StableId>(entity).unwrap()
    };
    let walks = |app: &mut App, unit: StableId, to: Option<Vec3>| {
        let entity = app.world().resource::<EntityIndex>().get(unit).unwrap();
        app.world_mut()
            .entity_mut(entity)
            .insert(Destination::to(to));
    };
    let idle = unit(&mut app, 1, 1, (10, 20));
    let tank = unit(&mut app, 1, 0, (30, 0));
    let busy = unit(&mut app, 1, 1, (0, 0));
    let transport = unit(&mut app, 1, 0, (40, 50));
    let hero = unit(&mut app, 1, 2, (40, 50));
    unit(&mut app, 1, 3, (60, 70));
    unit(&mut app, 1, 4, (80, 90));
    let others = unit(&mut app, 0, 1, (0, 0));
    // The tank leads a mob, whose one spawn walks.
    let member = unit(&mut app, 1, 0, (0, 0));
    let entity = |app: &App, unit| app.world().resource::<EntityIndex>().get(unit).unwrap();
    let leader = entity(&app, tank);
    app.world_mut().entity_mut(leader).insert(Leader);
    let spawn = entity(&app, member);
    app.world_mut().entity_mut(spawn).insert(SpawnOf::new(tank));
    for walker in [idle, tank, transport, hero, others, member] {
        walks(&mut app, walker, None);
    }
    walks(&mut app, busy, Some(Vec3::ZERO));
    let rider = entity(&app, hero);
    app.world_mut()
        .entity_mut(rider)
        .insert(Riding::new(transport));
    let press = |app: &mut App, key: KeyCode| {
        let mut input = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        input.reset_all();
        input.press(key);
        app.update();
    };
    let selected = |app: &App| app.world().resource::<Selection>().get().to_vec();
    let pivot = |app: &App| app.world().resource::<CameraRig>().pivot();
    // Next unit from nothing takes the walker of the least id, the idle dozer, and looks at it;
    // again, the tank.
    press(&mut app, KeyCode::KeyN);
    assert_eq!(
        (selected(&app), pivot(&app)),
        (vec![idle], Vec2::new(10.0, 20.0))
    );
    press(&mut app, KeyCode::KeyN);
    assert_eq!(selected(&app), [tank]);
    // Next worker from the tank takes the busy dozer; the idle worker from it wraps to the idle
    // one, of the player's own alone.
    press(&mut app, KeyCode::KeyK);
    assert_eq!(selected(&app), [busy]);
    press(&mut app, KeyCode::KeyI);
    assert_eq!(
        (selected(&app), pivot(&app)),
        (vec![idle], Vec2::new(10.0, 20.0))
    );
    // The hero rides: its key selects the transport.
    press(&mut app, KeyCode::KeyH);
    assert_eq!(
        (selected(&app), pivot(&app)),
        (vec![transport], Vec2::new(40.0, 50.0))
    );
    // The base looks at the command center, of the first tier, and leaves the selection.
    press(&mut app, KeyCode::KeyV);
    assert_eq!(
        (selected(&app), pivot(&app)),
        (vec![transport], Vec2::new(60.0, 70.0))
    );
    // Next unit from the transport: the mob's spawn, of a greater id, is its leader's, so it
    // wraps to the idle dozer.
    press(&mut app, KeyCode::KeyN);
    assert_eq!(selected(&app), [idle]);
    // The button counts the one idle dozer of the player's, bright; once it walks, none, dimmed.
    let shown = |app: &mut App| {
        let world = app.world_mut();
        let mut buttons = world.query_filtered::<(&Text, &TextColor), With<IdleButton>>();
        let (text, color) = buttons.single(world).unwrap();
        (text.0.clone(), color.0)
    };
    assert_eq!(shown(&mut app), ("idle workers: 1".to_owned(), TEXT));
    walks(&mut app, idle, Some(Vec3::ZERO));
    app.update();
    assert_eq!(shown(&mut app), ("idle workers: 0".to_owned(), DIMMED));
}

#[test]
fn a_set_s_keys_take_the_screen_s_units_of_the_player_then_the_map_s() {
    // A camera at (0, 0.5, 10) facing −z on a window 800 × 600: units at z = 0 within 2 of the
    // origin, and the structure at z = −3, are on the screen; the tank at x = 1000 is not.
    let tags = Tags::new();
    let mut app = test_app::headless();
    test_app::add_match(&mut app);
    test_app::play(&mut app);
    app.init_resource::<UnderMouse>();
    app.add_message::<SelectionVoice>();
    app.insert_resource(InputMap::new(KeysFile {
        select_army: vec![Chord::plain(Key::KeyQ)],
        select_matching: vec![Chord::plain(Key::KeyE)],
        ..KeysFile::default()
    }));
    let types = [0, 1, 2].map(UnitType::new);
    let book = [
        TagSet::NONE,
        TagSet::NONE.with(tags.dozer),
        TagSet::NONE.with(tags.structure),
    ];
    app.insert_resource(TagBook::new(0, [], types.into_iter().zip(book)));
    app.add_plugins(SelectionKeysPlugin);
    app.insert_resource(tags.sets());
    let world = app.world_mut();
    let window = world
        .spawn((
            Window {
                resolution: WindowResolution::new(800, 600),
                ..Window::default()
            },
            PrimaryWindow,
        ))
        .id();
    world.spawn((Camera3d::default(), Transform::from_xyz(0.0, 0.5, 10.0)));
    let mut ids = IdAllocator::default();
    let mut unit = |world: &mut World, player_slot: u8, kind: usize, (x, z): (f32, f32)| {
        let id = ids.allocate();
        let parts = (
            id,
            Team::new(player_slot),
            Owner::new(PlayerSlot::new(u32::from(player_slot))),
            types[kind],
            Position::from((0, 0, 0)),
        );
        let unit = world.spawn(parts).id();
        world.spawn((DrawingOf(unit), Transform::from_xyz(x, 0.0, z)));
        (id, unit)
    };
    // The player's tanks near and beside the origin, one far, a dozer and a structure on the
    // screen, and a tank riding on the screen; another player's tank on the screen.
    let (near, near_unit) = unit(world, 1, 0, (0.0, 0.0));
    let (beside, beside_unit) = unit(world, 1, 0, (2.0, 0.0));
    let (far, far_unit) = unit(world, 1, 0, (1000.0, 0.0));
    let (dozer, _) = unit(world, 1, 1, (-2.0, 0.0));
    unit(world, 1, 2, (0.0, -3.0));
    let (_, rider) = unit(world, 1, 0, (1.0, 0.0));
    unit(world, 0, 0, (-1.0, 0.0));
    world.entity_mut(rider).insert(Riding::new(near));
    // Each walks, which matching asks of a type.
    let mut walkers = world.query_filtered::<Entity, With<UnitType>>();
    let walkers: Vec<_> = walkers.iter(world).collect();
    for walker in walkers {
        world.entity_mut(walker).insert(Destination::to(None));
    }
    // The window's input, which the default plugins read into the keys a frame holds: a key is
    // let go, then pressed, so it goes down that frame.
    let press = |app: &mut App, key_code: KeyCode| {
        for state in [ButtonState::Released, ButtonState::Pressed] {
            app.world_mut().write_message(KeyboardInput {
                key_code,
                logical_key: LogicalKey::Unidentified(NativeKey::Unidentified),
                state,
                text: None,
                repeat: false,
                window,
            });
        }
        app.update();
    };
    let pick = |app: &mut App, unit| {
        let mut selection = app.world_mut().resource_mut::<Selection>();
        selection.pick(&[unit], |_| None);
    };
    let selected = |app: &App| app.world().resource::<Selection>().get().to_vec();
    app.update();
    // From a selected dozer, select army starts afresh: the screen's two tanks, not the dozer,
    // the structure, the rider or another player's; again, the map's far one joins.
    pick(&mut app, dozer);
    press(&mut app, KeyCode::KeyQ);
    assert_eq!(selected(&app), [near, beside]);
    press(&mut app, KeyCode::KeyQ);
    assert_eq!(selected(&app), [near, beside, far]);
    // Select matching of the near tank adds the screen's other tank, then the map's.
    pick(&mut app, near);
    press(&mut app, KeyCode::KeyE);
    assert_eq!(selected(&app), [near, beside]);
    press(&mut app, KeyCode::KeyE);
    assert_eq!(selected(&app), [near, beside, far]);
    // With every tank sold, select army from the dozer takes none and leaves nothing selected.
    for tank in [near_unit, beside_unit, far_unit] {
        let sold = Sold::new(Tick::new(1), Ticks::new(1));
        app.world_mut().entity_mut(tank).insert(sold);
    }
    pick(&mut app, dozer);
    press(&mut app, KeyCode::KeyQ);
    assert_eq!(selected(&app), []);
}
