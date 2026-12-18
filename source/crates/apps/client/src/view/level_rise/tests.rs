use bevy::app::App;
use bevy::ecs::message::Messages;
use campfire_math::Num;
use campfire_sim::{IdAllocator, Position};
use campfire_units::{BodyUnit, Life};
use campfire_values::{Team, UnitType};

use super::*;
use crate::test_app;
use crate::view::ViewPlugin;

#[test]
fn a_rise_of_a_unit_seen_alive_tells_where_it_stood_and_a_first_level_or_a_fall_none() {
    let mut app = test_app::view();
    app.add_plugins(ViewPlugin);
    let parts = (
        IdAllocator::default().allocate(),
        BodyUnit,
        Position::from((3, 0, 4)),
        Team::new(0),
        UnitType::new(0),
        Life::full(Num::int(100)),
    );
    let unit = app.world_mut().spawn((parts, Level::new(2).unwrap())).id();
    let rises = |app: &mut App, level: u32| {
        *app.world_mut().get_mut::<Level>(unit).unwrap() = Level::new(level).unwrap();
        app.update();
        let mut messages = app.world_mut().resource_mut::<Messages<LevelRise>>();
        messages.drain().collect::<Vec<_>>()
    };
    // Seen first at level 2: no rise.
    app.update();
    assert!(app.world().resource::<Messages<LevelRise>>().is_empty());
    let root = app.world().get::<Drawing>(unit).unwrap().root();
    // Its root stands where the view placed it last frame.
    let at = Vec3::new(3.0, 0.5, 4.0);
    let placed = GlobalTransform::from_translation(at);
    app.world_mut().entity_mut(root).insert(placed);
    // To 3, a rise where its drawing stood; back to 1, none; to 2 again, past 1, a rise.
    assert_eq!(rises(&mut app, 3), [LevelRise { unit, at }]);
    assert_eq!(rises(&mut app, 1), []);
    assert_eq!(rises(&mut app, 2), [LevelRise { unit, at }]);
    // Hidden, none; dead, none.
    app.world_mut().entity_mut(root).insert(Visibility::Hidden);
    assert_eq!(rises(&mut app, 3), []);
    app.world_mut()
        .entity_mut(root)
        .insert(Visibility::Inherited);
    app.world_mut().entity_mut(unit).insert(Dead);
    assert_eq!(rises(&mut app, 4), []);
}
