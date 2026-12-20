use bevy_ecs::entity::Entity;
use bevy_ecs::lifecycle::{Insert, Remove};
use bevy_ecs::observer::On;
use bevy_ecs::query::{Allow, Has, Or, With, Without};
use bevy_ecs::system::{Query, ResMut};
use campfire_sim::{Position, StableId, Unpredicted};
use campfire_units::{Body, Dead, MoveStep, Remains, TrackedUnits, UnitTracker};

use crate::rail::offstage::Offstage;
use crate::rail::rolling::Rolling;
use crate::toppled::Toppled;

/// The static bodies: the units with a body that cannot walk and stand unfelled, those the client
/// only holds among them, which the static index and the pathing grid hold, as a felled unit's
/// body goes as it falls (04-capabilities/navigation.md, A felled unit's body goes as it falls),
/// but a railcar's as it rolls (04-capabilities/navigation.md, A standing railcar is a static body)
/// or is off its rail (04-capabilities/navigation.md, A railcar off its rail is unseen),
/// and a dead unit's as it dies, but one of a type of remains
/// (04-capabilities/navigation.md, A dead body leaves ground of its remains). A static body that
/// moves or changes its body shows in the change ticks; one that comes or goes changes no part
/// the tracker holds, so the observers here mark it.
#[derive(Debug)]
pub struct StaticBodies;

/// Whether each unit with a body, a place and a stable id walks, whether it is dead, and whether
/// its type has remains.
type BodyParts<'w, 's> = Query<
    'w,
    's,
    (Has<MoveStep>, Has<Dead>, Has<Remains>),
    (
        With<StableId>,
        With<Position>,
        With<Body>,
        Allow<Unpredicted>,
    ),
>;

impl TrackedUnits for StaticBodies {
    type Filter = (
        With<Body>,
        Without<MoveStep>,
        Without<Toppled>,
        Without<Rolling>,
        Without<Offstage>,
        Or<(Without<Dead>, With<Remains>)>,
    );
}

impl StaticBodies {
    /// A static body loses a part it needs, or is despawned.
    pub(super) fn part_removed(
        removed: On<'_, '_, Remove<(Position, Body, StableId)>>,
        parts: BodyParts<'_, '_>,
        mut tracker: ResMut<'_, UnitTracker<Self>>,
    ) {
        if Self::stands(removed.entity, &parts) {
            tracker.mark();
        }
    }

    /// A unit is felled, once and for good: it was static if its body stood.
    pub(super) fn felled(
        felled: On<'_, '_, Insert<Toppled>>,
        parts: BodyParts<'_, '_>,
        mut tracker: ResMut<'_, UnitTracker<Self>>,
    ) {
        if Self::stands(felled.entity, &parts) {
            tracker.mark();
        }
    }

    /// A railcar starts to roll or leaves its rail, and its body is static no more.
    pub(super) fn rolled(
        _: On<'_, '_, Insert<(Rolling, Offstage)>>,
        mut tracker: ResMut<'_, UnitTracker<Self>>,
    ) {
        tracker.mark();
    }

    /// A railcar stands or comes on its rail, and its body may be static.
    pub(super) fn stood(
        _: On<'_, '_, Remove<(Rolling, Offstage)>>,
        mut tracker: ResMut<'_, UnitTracker<Self>>,
    ) {
        tracker.mark();
    }

    /// Whether the body of `entity`, unfelled, stands: it cannot walk, and lives or leaves its
    /// remains.
    fn stands(entity: Entity, parts: &BodyParts<'_, '_>) -> bool {
        parts
            .get(entity)
            .is_ok_and(|(walks, dead, remains)| !walks && (!dead || remains))
    }

    /// A unit dies or walks: it was static if, as it is now, it lacks the other of the two, and
    /// the body of one of remains that dies turns to ground of them.
    pub(super) fn state_inserted(
        inserted: On<'_, '_, Insert<(MoveStep, Dead)>>,
        parts: BodyParts<'_, '_>,
        tracker: ResMut<'_, UnitTracker<Self>>,
    ) {
        Self::state_changed(inserted.entity, &parts, tracker);
    }

    /// A unit lives again or stops walking: it becomes static if it lacks the other of the two.
    /// The removed one is still on it as the observer runs.
    pub(super) fn state_removed(
        removed: On<'_, '_, Remove<(MoveStep, Dead)>>,
        parts: BodyParts<'_, '_>,
        tracker: ResMut<'_, UnitTracker<Self>>,
    ) {
        Self::state_changed(removed.entity, &parts, tracker);
    }

    /// `entity` gained or lost walking or being dead: it was or becomes static unless it has
    /// both, and so stays a walker or dead either way.
    fn state_changed(
        entity: Entity,
        parts: &BodyParts<'_, '_>,
        mut tracker: ResMut<'_, UnitTracker<Self>>,
    ) {
        if parts
            .get(entity)
            .is_ok_and(|(walks, dead, _)| !(walks && dead))
        {
            tracker.mark();
        }
    }
}
