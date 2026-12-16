use bevy_ecs::query::{With, Without};
use bevy_ecs::system::{Query, Res};
use campfire_actions::ActionProgress;
use campfire_declarations::ById;
use campfire_math::{Num, RngStream, Vec3};
use campfire_sim::{Position, SimRng, StableId};
use campfire_units::{AtWork, Dead, Walk};
use campfire_values::UnitType;

use crate::acquiring::Acquiring;
use crate::guard::Guard;
use crate::wander_data::WanderData;
use crate::wanders::Wanders;

/// The system of the wanderers (04-capabilities/control.md, A unit may wander).
#[derive(Debug)]
pub(crate) struct Wandering;

/// The stream of a wanderer's offsets.
const WANDER_STREAM: RngStream = RngStream::new("orders.wander");

impl Wandering {
    /// Walks each living wanderer that stands idle, walking nowhere and unbusy as the idle scan
    /// counts it, to its place plus an offset drawn on `x` and then on `z` from its type's ranges,
    /// each tick it stands so, as `WanderAIUpdate::update` moves its idle object each frame.
    pub(crate) fn wander(
        (rng, book): (Res<'_, SimRng>, Res<'_, ById<UnitType, WanderData>>),
        mut wanderers: Query<
            '_,
            '_,
            (
                (&StableId, &Position, &UnitType, Walk),
                (Option<&ActionProgress>, Option<&Guard>, Option<&AtWork>),
            ),
            (With<Wanders>, Without<Dead>),
        >,
    ) {
        for ((&id, at, &unit_type, mut walk), (progress, guard, at_work)) in &mut wanderers {
            if walk.goal().is_some() || !Acquiring::unbusy(progress, guard, at_work) {
                continue;
            }
            let wander = book.get(unit_type).expect("a wanderer's type wanders");
            let mut draws = rng.open(WANDER_STREAM, id);
            let x = wander.x.draw(&mut draws);
            let z = wander.z.draw(&mut draws);
            walk.to(Some(at.get() + Vec3::new(x, Num::ZERO, z)));
        }
    }
}
