use bevy_ecs::query::{Or, With, Without};
use bevy_ecs::system::{Query, Res};
use campfire_actions::ActionProgress;
use campfire_declarations::ById;
use campfire_math::{Num, RngStream, Vec3};
use campfire_sim::{Position, SimRng, StableId};
use campfire_units::{AtWork, Dead, Walk};
use campfire_values::UnitType;

use crate::acquiring::Acquiring;
use crate::guard::Guard;
use crate::wander_about::WanderAbout;
use crate::wander_book::WanderBook;
use crate::wander_data::WanderData;
use crate::wanders::Wanders;

/// The system of the wanderers, of a type that wanders and ordered (04-capabilities/control.md, A
/// unit may wander; 04-capabilities/control.md, A wander may be ordered about a place).
#[derive(Debug)]
pub(crate) struct Wandering;

/// The stream of a wanderer's offsets.
const WANDER_STREAM: RngStream = RngStream::new("orders.wander");

impl Wandering {
    /// Walks each living wanderer that stands idle, walking nowhere and unbusy as the idle scan
    /// counts it, to its place plus an offset drawn on `x` and then on `z` from its type's ranges,
    /// each tick it stands so, as `WanderAIUpdate::update` moves its idle object each frame; and
    /// one ordered to wander to the place it wanders about plus an offset of the mode's ranges, as
    /// `AIWanderInPlaceState` computes a goal about its origin at each arrival.
    pub(crate) fn wander(
        (rng, book, ordered): (
            Res<'_, SimRng>,
            Res<'_, ById<UnitType, WanderData>>,
            Res<'_, WanderBook>,
        ),
        mut wanderers: Query<
            '_,
            '_,
            (
                (&StableId, &Position, &UnitType, Walk, Option<&WanderAbout>),
                (Option<&ActionProgress>, Option<&Guard>, Option<&AtWork>),
            ),
            (Or<(With<Wanders>, With<WanderAbout>)>, Without<Dead>),
        >,
    ) {
        for ((&id, at, &unit_type, mut walk, about), (progress, guard, at_work)) in &mut wanderers {
            if walk.goal().is_some() || !Acquiring::unbusy(progress, guard, at_work) {
                continue;
            }
            let (from, wander) = if let Some(about) = about {
                let wander = ordered.0.as_ref().expect("the mode of a wander's order");
                (about.place(), wander)
            } else {
                let wander = book.get(unit_type).expect("a wanderer's type wanders");
                (at.get(), wander)
            };
            let mut draws = rng.open(WANDER_STREAM, id);
            let x = wander.x.draw(&mut draws);
            let z = wander.z.draw(&mut draws);
            walk.to(Some(from + Vec3::new(x, Num::ZERO, z)));
        }
    }
}
