use bevy::app::{App, Update};
use campfire_common::Tick;
use campfire_units::Dead;

use super::*;

#[test]
fn a_drawing_that_leaves_a_ghost_stays_where_its_team_does_not_see_and_no_other() {
    // A fog of 2 × 2 cells of 1 m; a drawing at (1.5, 0.5), cell 1.
    let fog = MatchFog::of_cells(2, 2);
    let at = Vec3::new(1.5, 3.0, 0.5);
    let left = |leaves: bool, torn: bool| Left {
        leaves: leaves.then_some(&fog),
        torn,
        trails: false,
        at,
    };
    assert_eq!(left(true, false).stays(), Stays::Ghost(Ghost { cell: 1 }));
    // A unit that does not leave one, or past the grid: gone.
    assert_eq!(left(false, false).stays(), Stays::Gone);
    let past = Left {
        at: Vec3::new(5.0, 0.0, 0.5),
        ..left(true, false)
    };
    assert_eq!(past.stays(), Stays::Gone);
    // A drawing torn off its unit outlives it, whatever it leaves.
    assert_eq!(left(true, true).stays(), Stays::Torn);
    // One that has still to glide to its unit's last state trails there, but a ghost stays as
    // one and a torn drawing as it is.
    let trails = |leaves: bool, torn: bool| Left {
        trails: true,
        ..left(leaves, torn)
    };
    assert_eq!(trails(false, false).stays(), Stays::Trails);
    assert_eq!(trails(true, false).stays(), Stays::Ghost(Ghost { cell: 1 }));
    assert_eq!(trails(false, true).stays(), Stays::Torn);
}

#[test]
fn a_unit_its_death_takes_away_leaves_no_ghost_and_a_dead_one_that_stays_does() {
    let mut app = App::new();
    app.add_systems(Update, Ghost::forget_dying);
    let draw = |app: &mut App, unit| app.world_mut().spawn((LeavesGhost, DrawingOf(unit))).id();
    let [living, rubble, dying, late] = [(); 4].map(|()| app.world_mut().spawn_empty().id());
    let roots = [living, rubble, dying].map(|unit| draw(&mut app, unit));
    let leaves = |app: &App| roots.map(|root| app.world().get::<LeavesGhost>(root).is_some());
    app.update();
    assert_eq!(leaves(&app), [true; 3]);
    // One dies and stays; one dies and decays; and one is seen first as it decays, its drawing a
    // frame after it.
    let decay = Decay { at: Tick::new(50) };
    app.world_mut().entity_mut(rubble).insert(Dead);
    for unit in [dying, late] {
        app.world_mut().entity_mut(unit).insert((Dead, decay));
    }
    app.update();
    assert_eq!(leaves(&app), [true, true, false]);
    let root = draw(&mut app, late);
    app.update();
    assert!(app.world().get::<LeavesGhost>(root).is_none());
}
