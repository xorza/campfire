use bevy_ecs::resource::Resource;
use bevy_ecs::world::World;
use campfire_common::Tick;
use campfire_math::{Num, Vec3};
use campfire_sim::SimResource;
use campfire_values::{NameId, Team};
use serde::{Deserialize, Serialize};

use crate::error::TooManyReveals;
use crate::vision_book::VisionBook;

/// The reveals under way, in the order made, `MOST` at the most: each shows its team's vision
/// group the grid cells whose centers lie within its radius of its place, in each Vision stage to
/// its last tick.
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reveals(Vec<Reveal>);

/// One reveal: its team, not its group, as the groups follow the relations while it lasts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reveal {
    pub team: Team,
    pub position: Vec3,
    pub(crate) radius: Num,
    pub(crate) last: Tick,
}

impl Reveals {
    /// The most reveals under way: each Vision stage scans them all, and a script makes one a
    /// call (04-capabilities/vision.md, The reveals have a most).
    pub const MOST: usize = 4096;

    /// Takes `reveal` after the others; an error, and no reveal, with `MOST` under way.
    pub fn push(&mut self, reveal: Reveal) -> Result<(), TooManyReveals> {
        if self.0.len() >= Self::MOST {
            return Err(TooManyReveals);
        }
        self.0.push(reveal);
        Ok(())
    }

    /// How many are under way.
    pub const fn len(&self) -> usize {
        self.0.len()
    }

    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The reveal at `at`, in the order made.
    pub(crate) fn get(&self, at: usize) -> &Reveal {
        &self.0[at]
    }

    /// The reveals from the one at `from` on, in the order made.
    pub(crate) fn since(&self, from: usize) -> &[Reveal] {
        &self.0[from..]
    }

    /// Whether a reveal's last tick came before `now`, so its fog's next stage ends it.
    pub(crate) fn any_ended(&self, now: Tick) -> bool {
        self.0.iter().any(|reveal| reveal.last < now)
    }

    /// Drops the reveals whose last tick came before `now`, the others kept in the order made: a
    /// reveal stays to the tick after its last, so a fog filled again in that tick, as after a
    /// restore, sees what the last Vision stage saw.
    pub(crate) fn end_before(&mut self, now: Tick) {
        self.0.retain(|under_way| under_way.last >= now);
    }
}

impl SimResource for Reveals {
    const NAME: &'static str = "vision.reveals";

    // At most `MOST` reveals, as `push` holds. A reveal of a team the grid's match lacks has no
    // group, and one of a negative radius no cells; a match with no grid makes none; its place
    // lies within the world's bound, as every place does.
    fn check(&self, world: &World) -> bool {
        let grid = world
            .get_resource::<VisionBook>()
            .and_then(VisionBook::grid);
        self.0.len() <= Self::MOST
            && self.0.iter().all(|reveal| {
                reveal.radius >= Num::ZERO
                    && grid.is_some_and(|grid| reveal.team.index() < grid.teams)
                    && reveal.position.within_bound()
            })
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use crate::reveals::{Reveal, Reveals};

    impl Reveals {
        /// The reveals `reveals`, with no most held: what a test of a restore's checks decodes.
        pub fn unchecked(reveals: impl IntoIterator<Item = Reveal>) -> Self {
            Self(reveals.into_iter().collect())
        }

        /// Its reveals, in the order made.
        pub fn iter(&self) -> impl ExactSizeIterator<Item = &Reveal> {
            self.0.iter()
        }
    }
}
