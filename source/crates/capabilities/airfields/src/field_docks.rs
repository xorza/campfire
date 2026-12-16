use bevy_ecs::change_detection::{DetectChanges, DetectChangesMut};
use bevy_ecs::observer::On;
use bevy_ecs::query::{Allow, With, Without};
use bevy_ecs::system::{Query, Res};
use campfire_production::Sold;
use campfire_sim::{EntityIndex, Position, Unpredicted};
use campfire_units::{Dead, Destination, FlightGoal, Life, OrderKind, UnitOrdered};

use crate::field_dock::FieldDock;
use crate::field_docking::FieldDocking;
use crate::runways::Runways;
use crate::sortie::Sortie;

/// Where each airfield stands, of those that live unsold.
type StandingFields<'w, 's> =
    Query<'w, 's, &'static Position, (With<Runways>, Without<Dead>, Without<Sold>)>;

/// The living fliers of no sortie a dock steps: each one's dock, flight goal, destination and
/// life.
type DockingFliers<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut FieldDock,
        &'static mut FlightGoal,
        &'static mut Destination,
        &'static Life,
    ),
    (Without<Sortie>, Without<Dead>),
>;

/// The docks of hurt fliers at airfields (04-capabilities/airfields.md, A hurt aircraft lands at
/// its airfield to heal).
#[derive(Debug)]
pub(crate) struct FieldDocks;

impl FieldDocks {
    /// The observer that sets a flier's dock as an order is given: an order to dock at an airfield
    /// that takes it docks it there, and any other order ends its dock, lifting a flier that
    /// landed for it, as Zero Hour's aircraft takes off as it is ordered away. An order to a
    /// container's riders leaves it as it is.
    pub(crate) fn ordered(
        ordered: On<'_, '_, UnitOrdered>,
        docking: FieldDocking<'_, '_>,
        mut units: Query<'_, '_, (&mut FieldDock, Option<&mut FlightGoal>), Allow<Unpredicted>>,
    ) {
        let entity = ordered.entity;
        let Ok((mut dock, goal)) = units.get_mut(entity) else {
            return;
        };
        let to = match ordered.order {
            OrderKind::Exit { .. } | OrderKind::Evacuate => return,
            OrderKind::Dock { target } => docking.aim(entity, target).then_some(target),
            _ => None,
        };
        if to.is_none()
            && dock.get().is_some()
            && let Some(mut goal) = goal
            && goal.is_landing()
        {
            *goal = FlightGoal::Height;
        }
        dock.set_if_neq(to.map_or(FieldDock::NONE, FieldDock::at));
    }

    /// Steps each flier of no sortie docked at an airfield: one hurt whose airfield stands flies
    /// to it and lands where navigation finds room about it, as Zero Hour's aircraft lands at
    /// `findPositionAround` the airfield, routed again as it is docked anew while it lands
    /// elsewhere; one whole, or whose airfield fell or was sold, ends its dock and lifts off, as
    /// the original's takes off once healed. A jet's sortie takes its own.
    pub(crate) fn step(
        index: Res<'_, EntityIndex>,
        fields: StandingFields<'_, '_>,
        mut fliers: DockingFliers<'_, '_>,
    ) {
        for (mut dock, mut goal, mut destination, life) in &mut fliers {
            let Some(field) = dock.get() else {
                continue;
            };
            let stands = index.get(field).and_then(|field| fields.get(field).ok());
            match stands {
                Some(at) if !life.is_whole() => {
                    if dock.is_changed() || !goal.is_landing() {
                        Destination::route_to(&mut destination, Some(at.get().ground()));
                        *goal = FlightGoal::Land;
                    }
                }
                _ => {
                    *dock = FieldDock::NONE;
                    if goal.is_landing() {
                        *goal = FlightGoal::Height;
                    }
                }
            }
        }
    }
}
