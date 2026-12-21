use bevy_ecs::world::World;
use campfire_actions::ProgressDues;
use campfire_navigation::Route;
use campfire_script::{Effect, EffectKind, Frame};
use campfire_sim::{SimWorld, UnitDues};
use campfire_units::{MapBook, Owner};

use crate::attack_move::AttackMove;
use crate::resetting::Resetting;
use crate::stance_book::StanceBook;
use crate::unit_order::{HeldOrder, OrderDues, OrderedUnit, UnitOrder};
use crate::unit_stance::UnitStance;
use crate::waypoints::Waypoints;

/// An order the acting unit of a call takes: one an AI's call queued for the unit that thinks, or
/// the sweep an action's list gives its caster (04-capabilities/control.md, A guard may sweep an
/// area).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct OrdersEffect(pub(crate) UnitOrder);

/// For the acting unit of the call, which lives as the call applies its effects: the unit that
/// thinks, whose call checked the order against the units as the phase began, as no unit dies
/// within Think, or an action's caster. A unit that resets takes none.
impl Effect for OrdersEffect {
    const KIND: EffectKind = EffectKind::Order;

    fn apply(self, world: &mut World, frame: &mut Frame) {
        let now = frame.running().now;
        let id = frame
            .running()
            .acting()
            .expect("an order goes to the acting unit");
        let entity = world.entity_of(id).expect("an acting unit lives");
        let bounds = world.resource::<MapBook>().bounds;
        let unit = world.entity(entity);
        if unit.contains::<Resetting>() {
            return;
        }
        let stance = world
            .resource::<StanceBook>()
            .of_unit(unit.get::<UnitStance>(), unit.get::<Owner>());
        let order = self.0.held(stance, unit.get::<Waypoints>());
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
                            order.give(parts, &bounds, now, &mut dues)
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
