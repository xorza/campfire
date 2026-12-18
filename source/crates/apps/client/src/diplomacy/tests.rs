use std::sync::Arc;

use bevy::asset::AssetApp;
use bevy::image::Image;
use bevy::text::TextColor;
use bevy::ui::widget::Text;
use campfire_client_files::{BarTexts, Chord, Key as ChordKey, KeysFile};
use campfire_mode::PlayerSlotPicks;
use campfire_test_packages::TestMode;
use campfire_values::TextId;

use super::*;
use crate::test_app;
use crate::view::client_data::diplomacy_binding::samples::{self, ROWS};
use crate::window_layouts::WindowLayoutsPlugin;

/// The app of a client of the skirmish mode, of the screen of `samples::screen` of 3 rows, Tab
/// its chord, the bar's button `button`, and two players: player slot 1 on the first team, out of
/// play, of no side's text, and player slot 0 on the third, of the side `base`, spawned in that
/// order.
fn diplomacy() -> (App, Entity) {
    let mut app = test_app::view();
    app.init_asset::<Image>();
    app.add_plugins((WindowLayoutsPlugin, DiplomacyPlugin));
    app.insert_resource(ClientPackages::of(&Arc::new(TestMode::Skirmish.packages())));
    app.insert_resource(EngineText::english());
    let binding = DiplomacyBinding::bind(samples::screen(ROWS), |_| Some(samples::layout()));
    app.insert_resource(MatchDiplomacy(Some(binding.unwrap())));
    app.insert_resource(InputMap::new(KeysFile {
        diplomacy: vec![Chord::plain(ChordKey::Tab)],
        ..KeysFile::default()
    }));
    // The skirmish's listed choices by name: color, faction, rank, start and start_place; base is
    // the faction's first value, outpost its second.
    let none = PlayerSlotPicks::NONE;
    let world = app.world_mut();
    world.spawn(MatchPicks::of_places(vec![
        none, 0, none, none, none, none, 1, none, none, none,
    ]));
    let player = |slot, team| (Player::new(PlayerSlot::new(slot)), Team::new(team));
    world.spawn((player(1, 0), OutOfPlay));
    world.spawn(player(0, 2));
    let button = world.spawn(Visibility::Inherited).id();
    app.update();
    (app, button)
}

/// Presses `key` for a frame, then lets it go.
fn press(app: &mut App, key: KeyCode) {
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(key);
    app.update();
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.release(key);
    keys.clear();
}

/// Whether the screen shows, by its root.
fn shown(app: &App) -> bool {
    let root = app.world().resource::<Diplomacy>().root;
    app.world().get::<Visibility>(root) == Some(&Visibility::Inherited)
}

/// Each row's windows' lines and colors, from its player's, none for a hidden row.
fn rows(app: &App) -> Vec<Option<[(String, Color); 4]>> {
    let world = app.world();
    let line = |window: Entity| {
        let drawn = world.get::<DrawnWindow>(window).unwrap();
        let text = world.entity(drawn.text().unwrap().entity);
        (
            text.get::<Text>().unwrap().0.clone(),
            text.get::<TextColor>().unwrap().0,
        )
    };
    let diplomacy = world.resource::<Diplomacy>();
    (diplomacy.rows.iter())
        .map(|row| {
            let hidden = world.get::<Visibility>(row.player) == Some(&Visibility::Hidden);
            (!hidden).then(|| row.windows().map(line))
        })
        .collect()
}

#[test]
fn the_chord_and_the_bar_show_a_row_of_each_player_in_its_colors_and_the_close_hides_it() {
    let (mut app, button) = diplomacy();
    assert!(!shown(&app));
    // Tab shows it: player slot 0's row first, of its side `Base` and its team, the third,
    // `Player 3`, in its own color, and its state `Open` in green; player slot 1's, of no side's
    // text and the first team, `Player 1`, its state `None` in red; the third row hidden.
    press(&mut app, KeyCode::Tab);
    assert!(shown(&app));
    let colors = app.world().resource::<MatchColors>();
    let [first, second] = [0, 1].map(|slot| colors.color(Wearer::Player(PlayerSlot::new(slot))));
    assert_ne!(first, second);
    let line = |text: &str, color| (text.to_owned(), color);
    let green = Color::srgb_u8(0, 255, 0);
    let red = Color::srgb_u8(255, 0, 0);
    let playing = [
        line("Player 1", first),
        line("Base", first),
        line("Player 3", first),
        line("Open", green),
    ];
    let out = [
        line("Player 2", second),
        line("", second),
        line("Player 1", second),
        line("None", red),
    ];
    assert_eq!(rows(&app), [Some(playing.clone()), Some(out), None]);
    // Player slot 1 back in play while it shows writes its state again.
    let world = app.world_mut();
    let mut players = world.query::<(Entity, &Player)>();
    let back = (players.iter(world))
        .find(|(_, player)| player.player_slot() == PlayerSlot::new(1))
        .map(|(entity, _)| entity)
        .unwrap();
    world.entity_mut(back).remove::<OutOfPlay>();
    app.update();
    let back = [
        line("Player 2", second),
        line("", second),
        line("Player 1", second),
        line("Open", green),
    ];
    assert_eq!(rows(&app), [Some(playing), Some(back), None]);
    // Tab hides it, and the bar's button, once the bar lays, shows it and hides it; a secondary
    // click does nothing.
    press(&mut app, KeyCode::Tab);
    assert!(!shown(&app));
    let homes = BarHomes {
        panel: Entity::PLACEHOLDER,
        places: Vec::new(),
        queue: Vec::new(),
        site: Entity::PLACEHOLDER,
        site_text: Entity::PLACEHOLDER,
        site_cancel: Entity::PLACEHOLDER,
        funds: Entity::PLACEHOLDER,
        minimap: Entity::PLACEHOLDER,
        power_bar: Entity::PLACEHOLDER,
        power_bar_size: [0.0, 0.0],
        idle_workers: Entity::PLACEHOLDER,
        perks: Entity::PLACEHOLDER,
        beacon: Entity::PLACEHOLDER,
        diplomacy: button,
        texts: BarTexts {
            funds: TextId::new("control-bar-funds").unwrap(),
            site: TextId::new("control-bar-site").unwrap(),
        },
    };
    app.insert_resource(homes);
    app.update();
    test_app::click(&mut app, button, PointerButton::Secondary);
    assert!(!shown(&app));
    test_app::click(&mut app, button, PointerButton::Primary);
    assert!(shown(&app));
    test_app::click(&mut app, button, PointerButton::Primary);
    assert!(!shown(&app));
    // The close button, place 1 of its layout, hides it.
    press(&mut app, KeyCode::Tab);
    assert!(shown(&app));
    let close = {
        let world = app.world_mut();
        let root = world.resource::<Diplomacy>().root;
        world.get::<DrawnLayout>(root).unwrap().window(1)
    };
    test_app::click(&mut app, close, PointerButton::Primary);
    assert!(!shown(&app));
}
