use std::sync::Arc;

use bevy::time::TimeUpdateStrategy;
use bevy::ui::widget::Text;
use campfire_client_files::{EndFile, ScoreCell, ScoreRow, ScoreScreen, ScoreSides, SideGroup};
use campfire_common::Tick;
use campfire_mode::{MatchResult, PlayerSlotPicks};
use campfire_test_packages::{Edit, PackageTree, TestMode};
use campfire_values::{Names, Relation, TextId};

use super::*;
use crate::test_app;
use crate::view::client_data::diplomacy_binding::samples as rows;
use crate::view::client_data::end_binding::samples;
use crate::window_layouts::WindowLayoutsPlugin;
use crate::window_layouts::drawn_window::DrawnWindow;

/// The app of a client of the lane mode's second team, whose mode has no tallies, with the end's
/// screens of `samples::end_file`.
fn ending() -> App {
    let mut app = test_app::view();
    test_app::play(&mut app);
    app.add_plugins((WindowLayoutsPlugin, EndScreensPlugin));
    app.add_message::<WindowCloseRequested>();
    app.insert_resource(ClientPackages::of(&Arc::new(TestMode::Lane.packages())));
    app.insert_resource(EngineText::english());
    app.init_resource::<MatchNames>();
    let binding = EndBinding::bind(samples::end_file(), samples::read).unwrap();
    app.insert_resource(MatchEnding(Some(binding)));
    app.update();
    app
}

/// The widths of the layouts drawn.
fn drawn(app: &mut App) -> Vec<u16> {
    let world = app.world_mut();
    let mut layouts = world.query::<&DrawnLayout>();
    let mut widths: Vec<u16> = layouts
        .iter(world)
        .map(|layout| layout.size()[0].get())
        .collect();
    widths.sort_unstable();
    widths
}

#[test]
fn a_victory_shows_its_banner_for_its_time_then_the_score_screen() {
    let mut app = ending();
    assert!(drawn(&mut app).is_empty());
    let won = MatchEnd::new(Tick::new(9), MatchResult::Won(Team::new(1)));
    app.world_mut().spawn(won);
    app.update();
    assert_eq!(drawn(&mut app), [801]);
    // A frame short of 4 s keeps it; at 4 s the score screen takes its place.
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        3999,
    )));
    app.update();
    assert_eq!(drawn(&mut app), [801]);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(1)));
    app.update();
    app.update();
    assert_eq!(drawn(&mut app), [800]);
}

#[test]
fn a_defeat_shows_its_banner_and_a_draw_goes_straight_to_the_score_screen() {
    let mut lost = ending();
    let defeat = MatchEnd::new(Tick::new(9), MatchResult::Won(Team::new(0)));
    lost.world_mut().spawn(defeat);
    lost.update();
    assert_eq!(drawn(&mut lost), [802]);

    let mut drawn_match = ending();
    let draw = MatchEnd::new(Tick::new(9), MatchResult::Draw);
    drawn_match.world_mut().spawn(draw);
    drawn_match.update();
    drawn_match.update();
    assert_eq!(drawn(&mut drawn_match), [800]);
}

/// The map's own players of the test of a mission's sides, the client's the second.
const MAP_PLAYERS: &str = r#"
[[players]]
name = "Foe"
team = "player_1"

[[players]]
name = "Own"
team = "player_2"
plays = "person"

[[players]]
name = "Late"
team = "player_3"
"#;

/// The lines of the rows the score screen shows, each its name and its count, of the skirmish
/// mode's field, or, given `map`, of the field with those players: three players of the faction
/// `base`, the second the client's own, of the counts 7, 3 and 5, the third shown when `last`
/// does.
fn scores(map: Option<&str>, last: bool) -> Vec<[String; 2]> {
    let name = samples::name;
    let text = |id: &str| TextId::new(id).unwrap();
    let mut app = test_app::view();
    test_app::play(&mut app);
    app.add_plugins((WindowLayoutsPlugin, EndScreensPlugin));
    app.add_message::<WindowCloseRequested>();
    let mut tree = PackageTree::of(TestMode::Skirmish);
    if let Some(players) = map {
        let map = "test/engine/modes/skirmish/map/field/map.toml";
        tree.edit(map, Edit::Append(players));
    }
    app.insert_resource(ClientPackages::of(&Arc::new(tree.packages())));
    app.insert_resource(EngineText::english());
    let mut names = MatchNames::default();
    let mut tallies = Names::<TallyId>::default();
    tallies.try_add("kills").unwrap();
    names.set_table(Arc::new(tallies));
    app.insert_resource(names);
    // The enemies of `base`, named by the text `base`, and the own player's by `alone`.
    let group = SideGroup {
        name: text("base"),
        relation: Relation::Hostile,
        picks: [name("base")].into(),
    };
    let picks = ScorePicks {
        choice: name("faction"),
        icons: [].into(),
        sides: Some(ScoreSides::new(text("alone"), vec![group]).unwrap()),
    };
    let row = |at: usize| ScoreRow {
        name: name(&format!("player{at}")),
        icon: None,
        cells: vec![ScoreCell {
            window: name(&format!("side{at}")),
            tally: name("kills"),
        }],
    };
    let drawn = (0..rows::ROWS).map(row).collect();
    let file = EndFile {
        score: ScoreScreen::new(name("diplomacy"), drawn, name("close"), Some(picks)).unwrap(),
        ..samples::end_file()
    };
    let binding = EndBinding::bind(file, |_| Some(rows::layout())).unwrap();
    app.insert_resource(MatchEnding(Some(binding)));
    let world = app.world_mut();
    for at in 0..3 {
        world.spawn((Player::new(PlayerSlot::new(at)), Team::new(at as u8)));
    }
    // The skirmish's listed choices by name: color, faction, rank, start and start_place; base is
    // the faction's first value.
    let none = PlayerSlotPicks::NONE;
    let places = [[none, 0, none, none, none]; 3].concat();
    world.spawn((
        MatchPicks::of_places(places),
        Relations::default(),
        MatchTallies::of_rows(&[(7, true), (3, true), (5, last)]),
        MatchEnd::new(Tick::new(9), MatchResult::Draw),
    ));
    for _ in 0..4 {
        app.update();
    }
    let world = app.world_mut();
    let mut layouts = world.query::<&DrawnLayout>();
    let windows: Vec<Entity> = {
        let layout = layouts.single(world).unwrap();
        (2..2 + 4 * rows::ROWS)
            .map(|at| layout.window(at))
            .collect()
    };
    let line = |window: Entity| {
        let drawn = world.get::<DrawnWindow>(window).unwrap();
        world
            .get::<Text>(drawn.text().unwrap().entity)
            .unwrap()
            .0
            .clone()
    };
    (windows.chunks(4).map(|row| [line(row[0]), line(row[1])]))
        .filter(|[name, _]| !name.is_empty())
        .collect()
}

#[test]
fn a_map_of_players_is_scored_by_side_and_one_of_none_by_player() {
    let lines = |rows: &[[&str; 2]]| -> Vec<[String; 2]> {
        rows.iter().map(|row| row.map(str::to_owned)).collect()
    };
    // No player of the map's: each player by its score, 7, 5 and 3, and the one left out none.
    assert_eq!(
        scores(None, true),
        lines(&[["Player 1", "7"], ["Player 3", "5"], ["Player 2", "3"]])
    );
    assert_eq!(
        scores(None, false),
        lines(&[["Player 1", "7"], ["Player 2", "3"]])
    );
    // The map's: the client's own first, then its enemies of `base`, 7 + 5, less the one left out.
    assert_eq!(
        scores(Some(MAP_PLAYERS), true),
        lines(&[["None", "3"], ["Base", "12"]])
    );
    assert_eq!(
        scores(Some(MAP_PLAYERS), false),
        lines(&[["None", "3"], ["Base", "7"]])
    );
}
