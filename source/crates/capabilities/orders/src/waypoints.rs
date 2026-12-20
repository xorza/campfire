use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Added, Has, With, Without};
use bevy_ecs::system::{Local, Query, ResMut};
use bevy_ecs::world::World;
use campfire_actions::ActionProgress;
use campfire_common::Tick;
use campfire_math::Vec3;
use campfire_sim::{DueIndex, DueUnit, SimComponent, TimedKept, TimedProcess, TimedRuns};
use campfire_states::{Replication, SentPredicted};
use campfire_units::{Dead, Destination, UnitEntity, Walk};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::attack_move::AttackMove;

/// The waypoint path of a unit that walks, a part of it from its spawn: none off a move, and on a
/// move the points it walks to after its destination, in turn, at most `MAX`
/// (04-capabilities/control.md, A waypoint appends a move; 04-capabilities/control.md, A path holds
/// 64 points). A move or an attack-move starts an empty path, a waypoint appends to it, and any
/// other order drops it (04-capabilities/control.md, Any order other than a waypoint drops the
/// path; 04-capabilities/control.md, An attack-move may walk a path); the move ends, and its path
/// with it, once its unit stands with no point left and no goal of an attack-move.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Waypoints(Option<Vec<Vec3>>);

impl Waypoints {
    /// The most points a path holds after its destination.
    pub const MAX: usize = 64;

    /// Off any move.
    pub const NONE: Self = Self(None);

    /// On a move, with no point after its destination.
    pub(crate) const fn moving() -> Self {
        Self(Some(Vec::new()))
    }

    /// The points after the destination, while it is on a move.
    pub fn path(&self) -> Option<&[Vec3]> {
        self.0.as_deref()
    }

    /// Whether a waypoint appends to it: on a move with fewer than `MAX` points after its
    /// destination.
    pub(crate) fn takes_more(&self) -> bool {
        self.0.as_ref().is_some_and(|path| path.len() < Self::MAX)
    }

    /// Appends `point`, as a waypoint does to a path that takes more.
    pub(crate) fn append(&mut self, point: Vec3) {
        let path = self.0.as_mut().expect("a waypoint appends to a move");
        debug_assert!(
            path.len() < Self::MAX,
            "a path takes no point past its most"
        );
        path.push(point);
    }

    /// Takes the next point of a path that holds one, as its unit walks on to it; none off a move
    /// and at a path's end.
    pub(crate) fn next(&mut self) -> Option<Vec3> {
        let path = self.0.as_mut().filter(|path| !path.is_empty())?;
        Some(path.remove(0))
    }

    /// For each living unit of the index on a move that stands, with no destination, no target
    /// and nothing under way: it walks on to its next point, an attack-move's goal for one that
    /// walks one, or, with none left, its move ends once it attack-moves no more; one its
    /// attack-move's scan stopped walks on to that goal first (04-capabilities/control.md, An
    /// attack-move may walk a path). A unit that died since the last run drops its path. The index
    /// forgets each unit whose move ended, and each that is dead, gone or walks not.
    pub(super) fn walk_on(
        mut units: Query<
            '_,
            '_,
            (
                &mut Self,
                Option<&ActionProgress>,
                Walk,
                Option<&mut AttackMove>,
            ),
            Without<Dead>,
        >,
        mut dead: Query<'_, '_, &mut Self, (Added<Dead>, With<Self>)>,
        (mut index, mut held): (ResMut<'_, DueIndex<Self>>, Local<'_, Vec<DueUnit>>),
    ) {
        for mut waypoints in &mut dead {
            waypoints.set_if_neq(Self::NONE);
        }
        held.clear();
        index.peek_due(Tick::ZERO, &mut held);
        for &DueUnit { entity, .. } in &*held {
            let Ok((mut waypoints, progress, mut walk, attack_move)) = units.get_mut(entity) else {
                index.forget(entity);
                continue;
            };
            let stands = walk.goal().is_none()
                && progress.is_none_or(|progress| {
                    progress.attack_target().is_none() && progress.in_progress().is_none()
                });
            let goal = attack_move.as_deref().copied().unwrap_or_default();
            match (waypoints.0.as_deref(), goal) {
                (None, _) => index.forget(entity),
                (Some(_), _) if !stands => {}
                (Some(_), AttackMove::Stopped { .. }) | (Some([]), AttackMove::Walking { .. }) => {}
                (Some([]), AttackMove::None) => {
                    *waypoints = Self::NONE;
                    index.forget(entity);
                }
                (Some([_, ..]), _) => {
                    let next = waypoints.next().expect("a path of a point");
                    if let (Some(mut attack_move), AttackMove::Walking { .. }) = (attack_move, goal)
                    {
                        *attack_move = AttackMove::Walking { goal: next };
                    }
                    walk.to(Some(next));
                }
            }
        }
    }
}

/// The living units that walk and are on a move: each is due at once, and stays held while its
/// move lasts, as `walk_on` checks in each tick whether it stands, on every role, so a predicting
/// client ends a path as the server does.
impl TimedProcess for Waypoints {
    const RUNS: TimedRuns = TimedRuns::EveryRole;
    const KEPT: TimedKept = TimedKept::BySetters;
    type Parts = (&'static Self, Has<Destination>, Has<Dead>);
    type Books = ();

    fn due((): &(), (waypoints, walks, dead): (&Self, bool, bool)) -> Option<Tick> {
        waypoints
            .path()
            .filter(|_| walks && !dead)
            .map(|_| Tick::ZERO)
    }
}

impl SimComponent for Waypoints {
    const NAME: &'static str = "orders.waypoints";
    type Host = UnitEntity;

    // A path holds at most its most, each point within the world's bound, as every place does.
    fn check(&self, _: &World, _: Entity) -> bool {
        self.path().is_none_or(|path| {
            path.len() <= Self::MAX && path.iter().copied().all(Vec3::within_bound)
        })
    }
}

/// Public, as the destination it walks to next is, and sent predicted, as a predicting client
/// gives its own units' orders.
impl Replication for Waypoints {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentPredicted;
}
