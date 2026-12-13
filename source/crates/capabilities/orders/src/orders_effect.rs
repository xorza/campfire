use bevy_ecs::world::World;
use campfire_actions::ProgressDues;
use campfire_navigation::Route;
use campfire_script::{Effect, EffectKind, Frame};
use campfire_sim::{SimWorld, UnitDues};
use campfire_units::MapBook;

use crate::attack_move::AttackMove;
use crate::resetting::Resetting;
use crate::unit_order::{HeldOrder, OrderDues, OrderedUnit, UnitOrder};
use crate::waypoints::Waypoints;

/// An order an AI call queued for the unit that thinks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct OrdersEffect(pub(crate) UnitOrder);

/// For the unit that thinks in the call, which checked the order against the units as the phase
/// began; no unit dies within Think. A unit that resets takes none.
impl Effect for OrdersEffect {
    const KIND: EffectKind = EffectKind::Order;

    fn apply(self, world: &mut World, frame: &mut Frame) {
        let now = frame.now();
        let id = frame
            .acting()
            .expect("an order comes from the unit that thinks");
        let entity = world.entity_of(id).expect("a unit that thinks lives");
        let bounds = world.resource::<MapBook>().bounds;
        if world.entity(entity).contains::<Resetting>() {
            return;
        }
        let given = ProgressDues::with(world, id, entity, |world, progress| {
            UnitDues::<Route>::with(world, id, entity, |world, routes| {
                UnitDues::<AttackMove>::with(world, id, entity, |world, goals| {
                    UnitDues::<HeldOrder>::with(world, id, entity, |world, holds| {
                        UnitDues::<Waypoints>::with(world, id, entity, |world, paths| {
                            let mut unit = world.entity_mut(entity);
                            let parts = unit
                                .get_components_mut::<OrderedUnit>()
                                .expect("an ordered unit stands");
                            let mut dues = OrderDues {
                                progress: progress.reborrow(),
                                routes: routes.reborrow(),
                                goals: goals.reborrow(),
                                held: holds.reborrow(),
                                paths: paths.reborrow(),
                            };
                            self.0.give(parts, &bounds, now, &mut dues)
                        })
                    })
                })
            })
        });
        if let Some(given) = given {
            given.announce(world);
        }
    }
}
