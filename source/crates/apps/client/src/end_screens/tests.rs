use std::sync::Arc;

use bevy::time::TimeUpdateStrategy;
use campfire_common::Tick;
use campfire_mode::MatchResult;
use campfire_test_packages::TestMode;
use campfire_values::Team;

use super::*;
use crate::test_app;
use crate::view::client_data::end_binding::samples;
use crate::window_layouts::WindowLayoutsPlugin;

#[test]
fn rows_go_from_the_highest_score_and_a_tie_keeps_the_slots_order() {
    // Scores 10, 30, 30, 5: the two of 30 by their slots, then 10, then 5.
    let order = rows_by_score(&[10, 30, 30, 5]);
    let places: Vec<usize> = order.iter().map(|slot| slot.index()).collect();
    assert_eq!(places, [1, 2, 0, 3]);
    assert!(rows_by_score(&[]).is_empty());
}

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
