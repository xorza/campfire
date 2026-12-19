use std::collections::BTreeMap;
use std::f32::consts::TAU;
use std::num::{NonZeroU8, NonZeroU32};
use std::sync::Arc;

use bevy::asset::Handle;
use bevy::math::Rect;
use campfire_actions::{BarredOrder, SlotKind, TypeBar, UnitCommand};
use campfire_capabilities::{Directive, Match};
use campfire_client_files::{
    ButtonLook, ClientUnits, GridCell, HudFile, Key, KeysFile, PanelCommand, PanelGrid, PlaceOrder,
};
use campfire_codec::Toml;
use campfire_common::Tick;
use campfire_declarations::{ByIdBuilder, Role};
use campfire_math::{Num, Vec3};
use campfire_names::{Filter, TagNames};
use campfire_orders::GuardTargets;
use campfire_players::{OrderUnits, ResourceAmount};
use campfire_production::internals::TestBuild;
use campfire_production::{
    BuildStart, HeadTimes, NewBuild, Production, QueuePace, Queued, RallyTarget, ResearchHolder,
    ResearchSpec, SiteStart, Style, TrainSpec,
};
use campfire_sim::{Capability, IdAllocator, UnitDues};
use campfire_stats::{TypeUpgrade, TypeUpgrades, UpgradeLasts, UpgradeTest};
use campfire_units::{BodyForm, BodyShape, GroundPoint, Layer, TypeOrigin};
use campfire_values::{ModifierId, NameId, PackageIndex, PackagePath, Rank, Share};

use campfire_test_packages::TestMode;

use super::*;
use crate::command_panel::button::Pressed;
use crate::command_panel::panel_looks::{CellFace, FaceIcon, LookPlace, PlacedButton};
use crate::orders::cast_takes::CastTakes;
use crate::test_app;

/// A cell of the grid.
const fn cell(column: u8, row: u8) -> GridCell {
    GridCell { column, row }
}

#[test]
fn a_look_lays_its_buttons_at_its_places_and_one_of_none_its_trains_in_slot_order() {
    let mut world = Match::builder(&[Capability::Production, Capability::Stats])
        .role(Role::Client)
        .build();
    let (ranger, barracks, dozer) = (UnitType::new(1), UnitType::new(2), UnitType::new(3));
    let time = Ticks::new(150);
    let train = Production::add_train(&mut world, ranger, time, None);
    let build = TestBuild {
        range: Num::int(10),
        time: Ticks::new(300),
        cooldown: Ticks::ZERO,
        resource_cost: None,
        build: NewBuild {
            unit_type: barracks,
            form: BodyForm::new(
                BodyShape::box_sized([Num::int(4), Num::int(2)]).unwrap(),
                Layer::FIRST,
            ),
            start: BuildStart::Arrival,
            style: Style::Builder,
            start_life: None,
            refund: Share::ALL,
            life: None,
            near: Vec::new(),
            away: Vec::new(),
        },
    };
    let build = Production::add_build(&mut world, build);
    let drill = ModifierId::new(0);
    let research = Production::add_research(&mut world, drill, ResearchHolder::Player, time, None);
    let mut sales = ById::<UnitType, SellSpec>::default().reopen();
    let sale = SellSpec {
        refund: Box::new([]),
        time: Ticks::new(1),
    };
    sales.set(dozer, sale);
    let sales = sales.build();
    let books = MakingBooks {
        actions: world.resource::<ActionBook>(),
        builds: world.resource::<BuildBook>(),
        queued: world.resource::<ById<ActionId, QueuedSpec>>(),
        sales: &sales,
    };
    let kind = SlotKind::new(0);
    let rank = Some(Rank::FIRST);
    // A dozer's slots: a build in slot 0, a train in slot 1 and a research in slot 2.
    let slots = ActionSlots::new([
        (build, kind, rank),
        (train, kind, rank),
        (research, kind, rank),
    ]);
    let mut queue = TrainQueue::default();
    let queued = Queued {
        action: train,
        rank: Rank::FIRST,
        time,
        paid: 0,
    };
    queue.push(
        queued,
        &[],
        Tick::new(0),
        QueuePace::Own,
        &mut UnitDues::loose(),
    );
    queue.push(
        queued,
        &[],
        Tick::new(0),
        QueuePace::Own,
        &mut UnitDues::loose(),
    );
    let mut ids = IdAllocator::default();
    let (center, wall) = (ids.allocate(), ids.allocate());
    let d = Some(Key::KeyD);
    let faces = BTreeMap::from([(train, CellFace { icon: None, key: d })]);
    let action = |slot, action, making| Does::Action {
        slot,
        action,
        making,
    };
    let researched = Makes::Research(ResearchSpec {
        modifier: drill,
        holder: ResearchHolder::Player,
    });

    // Of a look of no places, in Zero Hour's grid of 7 columns of 2, down each column: the
    // trains, builds and researches in slot order, from place 1 at the top left, place 2 under it
    // and place 3 at the top of the next column.
    let columns = PanelGrid {
        columns: NonZeroU8::new(7).unwrap(),
        rows: NonZeroU8::new(2).unwrap(),
        order: PlaceOrder::Columns,
        commands: BTreeMap::new(),
    };
    let looks = PanelLooks::new(columns.clone(), faces.clone(), Vec::new());
    let mut shown = Shown::default();
    let held = PanelUnit {
        unit_type: dozer,
        slots: Some(&slots),
        bars: None,
        queue: Some(&queue),
        site: None,
        tags: TagSet::default(),
        riders: &[],
    };
    assert!(shown.fill(center, held, books, &looks));
    assert_eq!(
        shown,
        Shown {
            unit: Some(center),
            buttons: vec![
                Button {
                    cell: cell(0, 0),
                    does: action(0, build, Makes::Build(barracks)),
                    key: None,
                },
                Button {
                    cell: cell(0, 1),
                    does: action(1, train, Makes::Train),
                    key: d,
                },
                Button {
                    cell: cell(1, 0),
                    does: action(2, research, researched),
                    key: None,
                },
            ],
            queue: vec![train, train],
            site: None,
        }
    );
    // A grid of one place lays the first alone.
    let one = PanelGrid {
        columns: NonZeroU8::MIN,
        rows: NonZeroU8::MIN,
        ..PanelGrid::default()
    };
    let looks = PanelLooks::new(one, faces.clone(), Vec::new());
    assert!(shown.fill(center, held, books, &looks));
    assert_eq!(shown.buttons.len(), 1);

    // The dozer's look places its build at 1, an action its slots do not hold at 2, two exits at 4
    // and 5, its train at 7, the 4th column's top, an evacuation at 9, and the stop, the rally and
    // the sale at 12, 13 and 14: each but the unheld action, the exits and the evacuation, as it
    // holds no rider, the rally as the dozer trains, the sale as its type sells.
    let at = |place: u8| columns.cell(NonZeroU8::new(place).unwrap()).unwrap();
    let placed = |place, button| LookPlace {
        cell: at(place),
        button,
    };
    let dozer_places = [
        placed(1, PlacedButton::Action(build)),
        placed(2, PlacedButton::Action(ActionId::new(99))),
        placed(4, PlacedButton::Command(PanelCommand::Exit)),
        placed(5, PlacedButton::Command(PanelCommand::Exit)),
        placed(7, PlacedButton::Action(train)),
        placed(9, PlacedButton::Command(PanelCommand::Evacuate)),
        placed(12, PlacedButton::Command(PanelCommand::Stop)),
        placed(13, PlacedButton::Command(PanelCommand::Rally)),
        placed(14, PlacedButton::Command(PanelCommand::Sell)),
    ];
    let mut places: Vec<Box<[LookPlace]>> = vec![Box::new([]); 4];
    places[3] = Box::new(dozer_places);
    let looks = PanelLooks::new(columns, faces, places);
    assert!(shown.fill(center, held, books, &looks));
    let command = |cell, command| Button {
        cell,
        does: Does::Command(command),
        key: None,
    };
    let laid = vec![
        Button {
            cell: cell(0, 0),
            does: action(0, build, Makes::Build(barracks)),
            key: None,
        },
        Button {
            cell: cell(3, 0),
            does: action(1, train, Makes::Train),
            key: d,
        },
        command(cell(5, 1), PanelCommand::Stop),
        command(cell(6, 0), PanelCommand::Rally),
        command(cell(6, 1), PanelCommand::Sell),
    ];
    assert_eq!(shown.buttons, laid);
    // With no sales and no queue, neither the sale nor the rally.
    let none = ById::<UnitType, SellSpec>::default();
    let unsold = MakingBooks {
        sales: &none,
        ..books
    };
    let idle = PanelUnit {
        queue: None,
        ..held
    };
    assert!(shown.fill(center, idle, unsold, &looks));
    assert_eq!(shown.buttons, laid[..3]);
    // Barred from the build and the sale, the dozer shows neither, nor do a barracks' bars hide a
    // dozer's button.
    let bar = |unit_type, order| TypeBar { unit_type, order };
    let bars = PlayerBars::of([
        bar(dozer, BarredOrder::Action(build)),
        bar(dozer, BarredOrder::Command(UnitCommand::Sell)),
        bar(barracks, BarredOrder::Action(train)),
    ]);
    let barred = PanelUnit {
        bars: Some(&bars),
        ..held
    };
    assert!(shown.fill(center, barred, books, &looks));
    assert_eq!(shown.buttons, laid[1..4]);
    // Holding three riders, its two exits show the first two in the order they entered, each by
    // its type, and its evacuation shows.
    let (first, second, third) = (ids.allocate(), ids.allocate(), ids.allocate());
    let riders = [(first, ranger), (second, dozer), (third, ranger)];
    let holding = PanelUnit {
        riders: &riders,
        ..held
    };
    assert!(shown.fill(center, holding, books, &looks));
    let exit = |cell, rider, unit_type| Button {
        cell,
        does: Does::Exit { rider, unit_type },
        key: None,
    };
    let mut full = laid;
    full.insert(1, exit(cell(1, 1), first, ranger));
    full.insert(2, exit(cell(2, 0), second, dozer));
    full.insert(4, command(cell(4, 0), PanelCommand::Evacuate));
    assert_eq!(shown.buttons, full);

    // A unit of no train or build and no places shows nothing.
    let none = ActionSlots::new([]);
    let held = PanelUnit {
        unit_type: ranger,
        slots: Some(&none),
        bars: None,
        queue: None,
        site: None,
        tags: TagSet::default(),
        riders: &[],
    };
    assert!(!shown.fill(wall, held, books, &looks));
    assert_eq!(shown, Shown::default());
    // A site shows its row alone, though its type trains.
    let site = Site::new(SiteStart {
        action: build,
        rank: Rank::FIRST,
        time: Num::int(4),
        gain: Num::ZERO,
        paid: &[],
        holder: None,
    });
    let held = PanelUnit {
        unit_type: dozer,
        slots: Some(&slots),
        bars: None,
        queue: Some(&queue),
        site: Some(&site),
        tags: TagSet::default(),
        riders: &[],
    };
    assert!(shown.fill(wall, held, books, &looks));
    assert_eq!(
        shown,
        Shown {
            unit: Some(wall),
            site: Some(build),
            ..Shown::default()
        }
    );
}

#[test]
fn the_looks_load_each_actions_face_and_refuse_a_place_past_the_grid_or_of_no_action() {
    // The barracks' look places the ranger's train at 1, a stop at 16, past the 15 places of the
    // engine's grid of 5 by 3, and an action no action of the match is at 2; the train's look
    // gives its icon of 60 by 48 pixels and its key, and the HUD file the sale's key. Its bunker's
    // upgrade puts an exit at 3 in its panel's place, and an upgrade of a tag the match does not
    // name another. The train's look describes it by a text its package holds, the bomb's by one
    // it lacks, and the sale's by another it holds.
    let text = r#"
        [units.barracks]
        draws = []
        panel = [
            { place = 1, action = "train_ranger" },
            { place = 2, action = "nothing" },
            { place = 16, command = "stop" },
        ]
        panel_upgrades = [
            { tag = "bunker", panel = [{ place = 3, command = "exit" }] },
            { tag = "nothing", panel = [{ place = 1, command = "stop" }] },
        ]

        [actions.train_ranger]
        key = "KeyR"
        icon = { texture = "client/textures/atlas.ktx2", rect = [63, 301, 123, 349] }
        description = "tip-action-train-ranger"

        [actions.power_bomb]
        description = "tip-action-power-bomb"
    "#;
    let load = ClientLoad::of_looks([Toml::parse::<ClientUnits>(text).unwrap()]);
    let origins: TypeOriginBook = [TypeOrigin {
        package: PackageIndex::MODE,
        name: "barracks".into(),
    }]
    .into_iter()
    .collect();
    let mut actions = Names::<ActionId>::default();
    let train = actions.add((PackageIndex::MODE, "train_ranger"));
    let bomb = actions.add((PackageIndex::MODE, "power_bomb"));
    let mut names = MatchNames::default();
    names.set_table(Arc::new(actions));
    let mut tags = TagNames::default();
    let bunker = tags.names_mut().add("bunker");
    names.set_tags(tags);
    let mut hud = HudFile::default();
    let sell = ButtonLook {
        icon: None,
        key: Some(Key::KeyS),
        description: TextId::new("tip-command-sell"),
    };
    hud.panel.commands.insert(PanelCommand::Sell, sell);
    let text = EngineText::english();
    let sources = LookSources {
        origins: &origins,
        names: &names,
        load: &load,
        hud: &hud,
        text: &text,
    };
    let mut loaded = Vec::new();
    let image = |package, path: &PackagePath| {
        loaded.push((package, path.as_str().to_owned()));
        Handle::default()
    };
    let describe = |package, id: &TextId| match (package, id.as_str()) {
        (PackageIndex::MODE, "tip-action-train-ranger") => Some("Strong vs. infantry".to_owned()),
        (PackageIndex::MODE, "tip-command-sell") => Some("Sells it".to_owned()),
        _ => None,
    };
    let looks = PanelLooks::of(sources, image, describe);
    let barracks = origins.iter().next().unwrap().0;
    assert_eq!(
        looks.places(barracks, TagSet::NONE),
        [LookPlace {
            cell: cell(0, 0),
            button: PlacedButton::Action(train),
        }]
    );
    assert_eq!(
        looks.places(barracks, TagSet::NONE.with(bunker)),
        [LookPlace {
            cell: cell(2, 0),
            button: PlacedButton::Command(PanelCommand::Exit),
        }]
    );
    assert_eq!(
        looks.action(train),
        Some(&CellFace {
            icon: Some(FaceIcon {
                image: Handle::default(),
                rect: Rect::new(63.0, 301.0, 123.0, 349.0),
            }),
            key: Some(Key::KeyR),
        })
    );
    // The bomb's look gives a description of no text, so its button shows no face and no
    // description.
    assert_eq!(looks.action(bomb), None);
    assert_eq!(
        [looks.description(train), looks.description(bomb)],
        [Some("Strong vs. infantry"), None]
    );
    assert_eq!(
        loaded,
        [(PackageIndex::MODE, "client/textures/atlas.ktx2".to_owned())]
    );
    let sale = looks.command(PanelCommand::Sell);
    assert_eq!(
        (
            sale.face.key,
            sale.name.as_str(),
            sale.description.as_deref()
        ),
        (Some(Key::KeyS), "Sell", Some("Sells it"))
    );
    let stop = looks.command(PanelCommand::Stop);
    assert_eq!(
        (
            stop.face.key,
            stop.name.as_str(),
            stop.description.as_deref()
        ),
        (None, "Stop", None)
    );
    // A button of the train shows the train's description, one of the sale the sale's.
    let button = |does| Button {
        cell: cell(0, 0),
        does,
        key: None,
    };
    let trains = button(Does::Action {
        slot: 0,
        action: train,
        making: Makes::Train,
    });
    let sells = button(Does::Command(PanelCommand::Sell));
    assert_eq!(
        [trains.description(&looks), sells.description(&looks)],
        [Some("Strong vs. infantry"), Some("Sells it")]
    );
}

#[test]
fn a_key_presses_the_first_shown_button_of_it_and_each_press_does_its_button_s_work() {
    // Three buttons of the key D, the second the first's twin, and a stop of S; a press of D and
    // of S takes D once and gives the first button of D, and leaves S, the engine's stop act's,
    // to the act.
    let mut ids = IdAllocator::default();
    let [dozer, tank] = [(); 2].map(|()| ids.allocate());
    let train = Does::Action {
        slot: 1,
        action: ActionId::new(0),
        making: Makes::Train,
    };
    let keyed = |cell, does, key| Button { cell, does, key };
    let stop = keyed(
        cell(1, 0),
        Does::Command(PanelCommand::Stop),
        Some(Key::KeyS),
    );
    let first = keyed(cell(0, 0), train, Some(Key::KeyD));
    let shown = Shown {
        unit: Some(dozer),
        buttons: vec![
            first,
            keyed(
                cell(0, 1),
                Does::Command(PanelCommand::Sell),
                Some(Key::KeyD),
            ),
            stop,
            keyed(cell(2, 0), Does::Command(PanelCommand::Rally), None),
        ],
        ..Shown::default()
    };
    let input = InputMap::default();
    let mut keys = ButtonInput::<KeyCode>::default();
    keys.press(KeyCode::KeyD);
    keys.press(KeyCode::KeyS);
    let mut asked = Vec::new();
    let pressed: Vec<(usize, Button)> = shown
        .keyed(|key| {
            asked.push(key);
            input.take_unbound(Chord::plain(key), &mut keys)
        })
        .collect();
    assert_eq!(pressed, [(0, first)]);
    assert_eq!(asked, [Key::KeyD, Key::KeyS]);
    // D is the panel's alone: the frame's other readers see it go down no more, and see S, which
    // stops.
    assert!(!keys.just_pressed(KeyCode::KeyD));
    assert!(input.pressed(Act::Stop, &keys));
    // A keys file of no stop leaves S to its button.
    let unbound = InputMap::new(KeysFile {
        stop: Vec::new(),
        ..KeysFile::default()
    });
    let take = |key| unbound.take_unbound(Chord::plain(key), &mut keys);
    assert_eq!(shown.keyed(take).collect::<Vec<_>>(), [(2, stop)]);
    assert!(!keys.just_pressed(KeyCode::KeyS));
    // A key with a modifier presses nothing.
    let mut keys = ButtonInput::<KeyCode>::default();
    keys.press(KeyCode::ShiftLeft);
    keys.press(KeyCode::KeyD);
    let take = |key| input.take_unbound(Chord::plain(key), &mut keys);
    assert_eq!(shown.keyed(take).count(), 0);

    // A train orders its unit; a stop and a sale the selection, none for an empty one; an attack
    // move and a rally aim, and the aim orders the selection at the point it picks.
    let mut selection = Selection::default();
    let angle = |_| Num::ZERO;
    let press = |does, selection: &Selection| {
        keyed(cell(0, 0), does, None).pressed(dozer, selection, angle)
    };
    let slot = OrdersDirective::Slot {
        slot: 1,
        target: ActionTarget::None,
    };
    assert_eq!(
        press(train, &selection),
        Some(Pressed::Order(Order::one(dozer, slot)))
    );
    assert_eq!(press(Does::Command(PanelCommand::Stop), &selection), None);
    selection.pick(&[tank, dozer], |_| None);
    let order = |directive: Directive| Pressed::Order(selection.order(directive).unwrap());
    assert_eq!(
        press(Does::Command(PanelCommand::Stop), &selection),
        Some(order(OrdersDirective::Stop.into()))
    );
    assert_eq!(
        press(Does::Command(PanelCommand::Sell), &selection),
        Some(order(ProductionDirective::Sell.into()))
    );
    assert_eq!(
        press(Does::Command(PanelCommand::AttackMove), &selection),
        Some(Pressed::Aim(AimedCommand::Point(PointCommand::AttackMove)))
    );
    assert_eq!(
        press(Does::Command(PanelCommand::Rally), &selection),
        Some(Pressed::Aim(AimedCommand::Point(PointCommand::Rally)))
    );
    // Each guard button aims at a point, for its targets.
    let guard = |targets| {
        Some(Pressed::Aim(AimedCommand::Point(PointCommand::Guard(
            targets,
        ))))
    };
    assert_eq!(
        press(Does::Command(PanelCommand::Guard), &selection),
        guard(GuardTargets::All)
    );
    assert_eq!(
        press(Does::Command(PanelCommand::GuardAir), &selection),
        guard(GuardTargets::Air)
    );
    // An evacuation orders the selection; a rider's button its container, the dozer here, to let
    // that rider out.
    assert_eq!(
        press(Does::Command(PanelCommand::Evacuate), &selection),
        Some(order(OrdersDirective::Evacuate.into()))
    );
    let rider = Does::Exit {
        rider: tank,
        unit_type: UnitType::new(0),
    };
    assert_eq!(
        press(rider, &selection),
        Some(Pressed::Order(Order::one(
            dozer,
            OrdersDirective::Exit { rider: tank }
        )))
    );
    let to = GroundPoint {
        x: Num::int(30),
        z: Num::int(-12),
    };
    let at = Vec3::new(Num::int(30), Num::int(2), Num::int(-12));
    let ordered = |directive: Directive| selection.order(directive);
    assert_eq!(
        PointCommand::AttackMove.order(to, at, &selection),
        ordered(OrdersDirective::AttackMove { to }.into())
    );
    assert_eq!(
        PointCommand::Guard(GuardTargets::Air).order(to, at, &selection),
        ordered(
            OrdersDirective::Guard {
                at: to,
                targets: GuardTargets::Air,
            }
            .into()
        )
    );
    // A beacon's is its player's, to no unit, whatever the selection.
    let beacon = Order {
        units: OrderUnits::NONE,
        directive: OrdersDirective::PlaceBeacon { at: to }.into(),
    };
    for selected in [&selection, &Selection::default()] {
        assert_eq!(
            PointCommand::Beacon.order(to, at, selected),
            Some(beacon.clone())
        );
    }
    assert_eq!(
        PointCommand::Rally.order(to, at, &selection),
        ordered(
            ProductionDirective::Rally {
                target: Some(RallyTarget::Point(to)),
            }
            .into()
        )
    );
    // A cast is aimed as its action takes, three buttons of the dozer's slot 2: of no target, it
    // orders its unit at once; of a unit, it aims at one; of a point, at the ground, and that
    // aim orders its unit to cast at the point of the world it picks, whatever the selection.
    let cast = |takes| Does::Action {
        slot: 2,
        action: ActionId::new(7),
        making: Makes::Cast(takes),
    };
    let slot = |target| Order::one(dozer, OrdersDirective::Slot { slot: 2, target });
    let at_once = Pressed::Order(slot(ActionTarget::None));
    let at_unit = Pressed::Aim(AimedCommand::Unit {
        unit: dozer,
        slot: 2,
    });
    let pointed = PointCommand::Cast {
        unit: dozer,
        slot: 2,
        action: ActionId::new(7),
    };
    let at_point = Pressed::Aim(AimedCommand::Point(pointed));
    let pressed = [CastTakes::Nothing, CastTakes::Unit, CastTakes::Point]
        .map(|takes| press(cast(takes), &selection));
    assert_eq!(pressed, [Some(at_once), Some(at_unit), Some(at_point)]);
    assert_eq!(
        pointed.order(to, at, &Selection::default()),
        Some(slot(ActionTarget::Point(at)))
    );
    // The aim of a cast is its action's kind of target, none for one of none.
    let aim = |takes| AimedCommand::cast(dozer, 2, ActionId::new(7), takes);
    assert_eq!(aim(CastTakes::Nothing), None);
    assert_ne!(aim(CastTakes::Unit), aim(CastTakes::Point));
}

#[test]
fn progress_shows_in_whole_percent_a_site_s_to_the_nearest_and_its_clock_darkens_what_remains() {
    // A head of 150 ticks from tick 0, done at 150: at 60, 60 / 150 = 40 %; at 149, 99.3 %
    // shows 99; at 150 and past, 100.
    let head = |start, time| HeadTimes::from(Tick::new(start), Ticks::new(time));
    let at = |now| button::head_percent(head(0, 150), Tick::new(now));
    assert_eq!(
        [at(0), at(60), at(149), at(150), at(400)],
        [0, 40, 99, 100, 100]
    );
    // A head that reached the head at 100, after another: at 160, 60 of its 150 ticks.
    assert_eq!(button::head_percent(head(100, 150), Tick::new(160)), 40);
    // A head its player's power slows to 300 ticks: at 160, 60 of 300 is 20 %; of none, 100.
    assert_eq!(button::head_percent(head(100, 300), Tick::new(160)), 20);
    assert_eq!(button::head_percent(head(100, 0), Tick::new(100)), 100);
    // A cast of a cooldown of 300 ticks with 240 left ran 60, 20 %; with 1 left, 299 / 300 shows
    // 99; with more left than its cooldown, or of none, 0.
    let ready = |left| button::ready_percent(left, Ticks::new(300));
    assert_eq!(
        [ready(300), ready(240), ready(1), ready(0)],
        [0, 20, 99, 100]
    );
    assert_eq!(ready(301), 0);
    assert_eq!(button::ready_percent(5, Ticks::ZERO), 0);
    // The clock over a head 25 % done is clear to a quarter turn, then dark to twelve; at 0 the
    // dark runs the whole turn, and at 100, as for no head, all is clear.
    let dark = Color::srgba_u8(0, 0, 0, 160);
    let angles = |percent| button::clock_stops(percent, dark).map(|stop| stop.angle.unwrap());
    let colors = |percent| button::clock_stops(percent, dark).map(|stop| stop.color);
    assert_eq!(angles(Some(25)), [0.0, TAU / 4.0, TAU / 4.0, TAU]);
    assert_eq!(colors(Some(25)), [Color::NONE, Color::NONE, dark, dark]);
    assert_eq!(angles(Some(0)), [0.0, 0.0, 0.0, TAU]);
    assert_eq!(colors(Some(0)), [Color::NONE, Color::NONE, dark, dark]);
    assert_eq!(colors(Some(99))[2], dark);
    assert_eq!(colors(Some(100)), [Color::NONE; 4]);
    assert_eq!(colors(None), [Color::NONE; 4]);
    // A site 0.7 of the way to 300 ticks: 210 / 300 = 70 % exactly; one 2⁻³² below it, still 70.
    let time = Num::int(300);
    let progress = Num::int(210);
    assert_eq!(button::site_percent(progress, time), 70);
    assert_eq!(
        button::site_percent(Num::from_bits(progress.to_bits() - 1), time),
        70
    );
    // Of 200 ticks a tick is 0.5 %: 139 ticks are 69.5 %, a tie to the even 70; 141 are 70.5 %,
    // a tie to the even 70 too; 141 and a 2⁻³² past the tie, 71; 140.5 ticks are 70.25 %, 70.
    let time = Num::int(200);
    assert_eq!(button::site_percent(Num::int(139), time), 70);
    assert_eq!(button::site_percent(Num::int(141), time), 70);
    assert_eq!(
        button::site_percent(Num::from_bits(Num::int(141).to_bits() + 1), time),
        71
    );
    assert_eq!(button::site_percent(Num::int(281) / Num::int(2), time), 70);
    // 199.5 of 200 ticks are 99.75 %, 100 before the site is done, as `%.0f` shows it.
    assert_eq!(button::site_percent(Num::int(399) / Num::int(2), time), 100);
    assert_eq!(button::site_percent(Num::ZERO, time), 0);
    assert_eq!(button::site_percent(time, time), 100);
    assert_eq!(button::site_percent(Num::ZERO, Num::ZERO), 100);
}

#[test]
fn a_tooltip_shows_a_buttons_name_key_costs_whole_seconds_and_description_and_a_dimmed_one_is_unpaid()
 {
    // 150 ticks at 30 a second are 5 s; 151 round up to 6.
    let gold = ResourceAmount {
        resource: ResourceId::at(0),
        amount: 100,
    };
    let gems = ResourceAmount {
        resource: ResourceId::at(1),
        amount: 25,
    };
    let costs = [gold, gems];
    let seconds = |ticks: u64| ticks.div_ceil(30);
    let paid = ButtonValue::Costs {
        costs: &costs,
        price: Price::FULL,
        seconds: seconds(150),
    };
    let text = EngineText::english();
    let tip = |name, key, value| {
        let mut shown = String::new();
        let tip = ButtonTip {
            name,
            key,
            value,
            description: None,
        };
        tip.write(&text, &mut shown);
        shown
    };
    assert_eq!(
        tip("Dozer", Some(Key::KeyD), paid),
        "Dozer  [D]  100  25  5 s"
    );
    let free = ButtonValue::Costs {
        costs: &[],
        price: Price::FULL,
        seconds: seconds(151),
    };
    assert_eq!(tip("Wall", None, free), "Wall  6 s");
    assert_eq!(
        tip("Drill", Some(Key::Digit1), ButtonValue::Done),
        "Drill  [1]  done"
    );
    assert_eq!(tip("Sell", None, ButtonValue::Nothing), "Sell");
    // A description of two lines goes on the lines under the name and the cost.
    let mut shown = String::new();
    let described = ButtonTip {
        name: "Ranger",
        key: Some(Key::KeyG),
        value: paid,
        description: Some("Strong vs. infantry\nWeak vs. light vehicles"),
    };
    described.write(&text, &mut shown);
    assert_eq!(
        shown,
        "Ranger  [G]  100  25  5 s\nStrong vs. infantry\nWeak vs. light vehicles"
    );
    // At a price of a quarter off, 100 shows 75 and 25 shows 18.75, rounded down to 18.
    let cheap = ButtonValue::Costs {
        costs: &costs,
        price: Price::of_share(-Num::QUARTER),
        seconds: seconds(150),
    };
    assert_eq!(
        tip("Dozer", Some(Key::KeyD), cheap),
        "Dozer  [D]  75  18  5 s"
    );
    // A train is pressed while its player pays its costs; a research held, an action unlearned
    // never; a command always.
    let train = Button {
        cell: cell(0, 0),
        does: Does::Action {
            slot: 0,
            action: ActionId::new(0),
            making: Makes::Train,
        },
        key: None,
    };
    let rich = |costs: &[ResourceAmount]| costs.iter().all(|cost| cost.amount <= 100);
    let poor = |costs: &[ResourceAmount]| costs.is_empty();
    assert!(train.enabled(paid, rich));
    assert!(!train.enabled(paid, poor));
    // A player of 80 affords the train at a quarter off, and not at its whole cost.
    let some = |costs: &[ResourceAmount]| costs.iter().all(|cost| cost.amount <= 80);
    assert!(train.enabled(cheap, some));
    assert!(!train.enabled(paid, some));
    assert!(!train.enabled(ButtonValue::Done, rich));
    assert!(!train.enabled(ButtonValue::Nothing, rich));
    let stop = Button {
        does: Does::Command(PanelCommand::Stop),
        ..train
    };
    assert!(stop.enabled(ButtonValue::Nothing, poor));
}

#[test]
fn a_research_is_done_as_its_player_or_its_unit_from_itself_holds_it() {
    // The player holds the drill; the unit 1 carries the walls from itself, and the drill
    // from unit 2.
    let [drill, walls] = [0, 1].map(ModifierId::new);
    let mut ids = IdAllocator::default();
    let [_, unit, other] = [(); 3].map(|()| ids.allocate());
    let player_holds = |modifier| modifier == drill;
    let unit_holds = |modifier, source| {
        (modifier == walls && source == unit) || (modifier == drill && source == other)
    };
    let research = |modifier, holder| Makes::Research(ResearchSpec { modifier, holder });
    let done = |making: Makes| making.done(unit, player_holds, unit_holds);
    assert!(done(research(drill, ResearchHolder::Player)));
    assert!(!done(research(walls, ResearchHolder::Player)));
    assert!(done(research(walls, ResearchHolder::Producer)));
    assert!(!done(research(drill, ResearchHolder::Producer)));
    assert!(!done(Makes::Train));
    // An upgrade of `drill` that `walls` holds back: the player's `walls` is held back, as its
    // player holds `drill`, the trigger of the upgrade it withholds; the player's `drill` and the
    // unit's, as the unit holds `walls`, which would withhold the upgrade `drill` buys; the
    // unit's `walls` is not, as the unit holds no `drill` from itself.
    let (tank, truck) = (UnitType::new(0), UnitType::new(1));
    let mut book = ById::<UnitType, TypeUpgrades>::default().reopen();
    book.set(
        tank,
        TypeUpgrades(Box::new([TypeUpgrade {
            test: UpgradeTest::Any {
                triggers: Box::new([drill]),
                sources: NonZeroU32::MIN,
            },
            below: None,
            conflicts: Box::new([walls]),
            when: None,
            modifier: ModifierId::new(2),
            lasts: UpgradeLasts::WhileMet,
        }])),
    );
    let conflicts = UpgradeConflicts::of_book(&book.build());
    let held_back =
        |making: Makes| making.held_back(&conflicts, tank, |spec| done(Makes::Research(spec)));
    assert!(held_back(research(walls, ResearchHolder::Player)));
    assert!(held_back(research(drill, ResearchHolder::Player)));
    assert!(held_back(research(drill, ResearchHolder::Producer)));
    assert!(!held_back(research(walls, ResearchHolder::Producer)));
    assert!(!held_back(Makes::Train));
    // A type of no upgrades holds back none, nor does a mode of no stats, of no conflicts.
    let none = |conflicts: &UpgradeConflicts, unit_type| {
        research(walls, ResearchHolder::Player)
            .held_back(conflicts, unit_type, |spec| done(Makes::Research(spec)))
    };
    assert!(!none(&conflicts, truck));
    assert!(!none(&UpgradeConflicts::default(), tank));
}

#[test]
fn a_cast_shows_while_its_when_passes_and_dims_while_it_cools() {
    // A cast of `when = "all:dead"` hides for a unit of no tag, and one of no `when` shows.
    let world = Match::builder(&[Capability::Stats])
        .role(Role::Client)
        .build();
    let dead = Filter::of_match(&world, "all:dead");
    let shown = |when, takes| Makes::cast(when, takes, TagSet::default());
    assert_eq!(shown(Some(dead), CastTakes::Point), None);
    for takes in [CastTakes::Nothing, CastTakes::Unit, CastTakes::Point] {
        assert_eq!(shown(None, takes), Some(Makes::Cast(takes)));
    }
    // Cooling, it is dimmed; ready and afforded, it is not.
    let button = Button {
        cell: GridCell { column: 0, row: 0 },
        does: Does::Action {
            slot: 0,
            action: ActionId::new(0),
            making: Makes::Cast(CastTakes::Point),
        },
        key: None,
    };
    let cooling = ButtonValue::Cooling {
        seconds: 240,
        percent: 20,
    };
    assert!(!button.enabled(cooling, |_| true));
    let costs = ButtonValue::Costs {
        costs: &[],
        price: Price::FULL,
        seconds: 0,
    };
    assert!(button.enabled(costs, |_| true));
    let mut shown = String::new();
    cooling.write(&EngineText::english(), &mut shown);
    assert_eq!(shown, "ready in 240 s");
}

#[test]
fn a_train_at_a_place_is_dimmed_while_no_place_is_free_of_units_and_queued_trains() {
    // A train at a place, action 0, and one at the exit, action 1; two places, one held by a unit.
    let at_place = ActionId::new(0);
    let train = |unit_type, at_place| {
        QueuedSpec::Train(TrainSpec {
            unit_type: UnitType::new(unit_type),
            at_place,
        })
    };
    let mut made = ByIdBuilder::default();
    made.set(at_place, train(1, true));
    made.set(ActionId::new(1), train(2, false));
    let made = made.build();
    let held = HeldPlaces::of([Some(IdAllocator::default().allocate()), None]);
    let queued = |count: usize| {
        let mut queue = TrainQueue::default();
        let queued = Queued {
            action: at_place,
            rank: Rank::FIRST,
            time: Ticks::new(1),
            paid: 0,
        };
        for _ in 0..count {
            queue.push(
                queued,
                &[],
                Tick::new(0),
                QueuePace::Own,
                &mut UnitDues::loose(),
            );
        }
        queue
    };
    let button = |action| Button {
        cell: GridCell { column: 0, row: 0 },
        does: Does::Action {
            slot: 0,
            action,
            making: Makes::Train,
        },
        key: None,
    };
    let has_place =
        |action, queue: &TrainQueue| button(action).has_place(&made, Some(&held), Some(queue));
    // One place free: pressed with an empty queue, dimmed once a train at a place waits for it;
    // a train at the exit needs none.
    assert!(has_place(at_place, &queued(0)));
    assert!(!has_place(at_place, &queued(1)));
    assert!(has_place(ActionId::new(1), &queued(1)));
}

#[test]
fn a_train_of_a_modifier_its_player_lacks_is_dimmed() {
    // A train that requires the modifier 3, which its player lacks, then holds; an action that
    // requires nothing, and a command, need none.
    let mut world = Match::builder(&[Capability::Production, Capability::Stats])
        .role(Role::Client)
        .build();
    let train = Production::add_train(&mut world, UnitType::new(1), Ticks::new(1), None);
    let science = ModifierId::new(3);
    let mut requirements = RequirementBook::default();
    requirements.push(train, Vec::<[UnitType; 1]>::new(), [science]);
    let button = |action| Button {
        cell: GridCell { column: 0, row: 0 },
        does: Does::Action {
            slot: 0,
            action,
            making: Makes::Train,
        },
        key: None,
    };
    let lacks = |_| false;
    assert!(!button(train).meets(&requirements, lacks));
    assert!(button(train).meets(&requirements, |held| held == science));
    assert!(button(ActionId::new(9)).meets(&requirements, lacks));
    let stop = Button {
        does: Does::Command(PanelCommand::Stop),
        ..button(train)
    };
    assert!(stop.meets(&requirements, lacks));
}

#[test]
fn the_line_of_amounts_shows_them_in_its_form_and_is_written_again_only_as_they_change() {
    let mut app = test_app::view();
    app.insert_resource(ClientPackages::of(&Arc::new(TestMode::Lane.packages())));
    let resource = |at, name: &str| ShownResource {
        id: ResourceId::at(at),
        name: name.to_owned(),
    };
    let resources = vec![resource(0, "gold"), resource(1, "gems")];
    app.insert_resource(PanelSetup { resources });
    let line = app.world_mut().spawn(Text::default()).id();
    let home = |text| PanelHome {
        funds: FundsLine {
            entity: line,
            text,
            shown: None,
        },
        cells: CellHome::Corner {
            root: Entity::PLACEHOLDER,
            rows: Entity::PLACEHOLDER,
        },
    };
    app.insert_resource(home(LineText::Mode(TextId::new("funds").unwrap())));
    app.add_systems(Update, CommandPanelPlugin::show_funds);
    let shown = |app: &App| app.world().get::<Text>(line).unwrap().0.clone();
    // The lane's text `funds`, `Gold { $gold }`, takes the gold's amount by its name, 0 of a
    // client that plays no player yet.
    app.update();
    assert_eq!(shown(&app), "Gold 0");
    // Amounts as they were write the line no more.
    app.world_mut().get_mut::<Text>(line).unwrap().0 = "kept".to_owned();
    app.update();
    assert_eq!(shown(&app), "kept");
    // The corner's own form: each amount, apart by two spaces.
    app.insert_resource(home(LineText::Own));
    app.update();
    assert_eq!(shown(&app), "0  0");
}
