use std::ops::Range;

use bevy_ecs::resource::Resource;
use bevy_ecs::world::World;
use campfire_common::Tick;
use campfire_geometry::CellSpan;
use campfire_math::{Num, Vec3};
use campfire_sim::SimResource;
use campfire_values::{NameId, Team};
use serde::{Deserialize, Serialize};

use crate::error::TooManyReveals;
use crate::vision_book::VisionBook;
use crate::vision_grid::VisionGrid;

/// The reveals under way, in the order made, `MOST` at the most: each shows its team's vision
/// group, or its team alone, its area's cells of the play area in each Vision stage until it ends.
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reveals(Vec<Reveal>);

/// One reveal: its team, not its group, as the groups follow the relations while it lasts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reveal {
    pub team: Team,
    pub area: RevealArea,
    pub(crate) lasts: RevealLasts,
}

/// What a reveal shows: the grid cells its sight reveals within `radius` of `position`, or every
/// one of the play area.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RevealArea {
    Disc { position: Vec3, radius: Num },
    All,
}

/// How long a reveal lasts: to its last tick, or until a script ends it, which it then did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum RevealLasts {
    To(Tick),
    Held,
    Ended,
}

impl RevealArea {
    /// Calls `reveal` with each row's run of its cells of `area`, the play area's on `grid`, rows in
    /// order; `widths` is a buffer the caller keeps.
    pub(crate) fn runs(
        self,
        grid: &VisionGrid,
        area: &CellSpan,
        widths: &mut Vec<u32>,
        mut reveal: impl FnMut(Range<usize>),
    ) {
        match self {
            Self::Disc { position, radius } => {
                let from = grid.look_from(position);
                grid.sight_runs(from, radius, widths, |run| {
                    if let Some(run) = area.clip(run) {
                        reveal(run);
                    }
                });
            }
            Self::All => area.runs().filter(|run| !run.is_empty()).for_each(reveal),
        }
    }
}

impl Reveal {
    /// Whether it shows its cells to its team alone, as one a script holds, not to its group.
    pub(crate) const fn shows_team_alone(&self) -> bool {
        matches!(self.lasts, RevealLasts::Held | RevealLasts::Ended)
    }

    /// Whether the Vision stage of the tick that starts at `now` ends it.
    pub(crate) fn has_ended(&self, now: Tick) -> bool {
        match self.lasts {
            RevealLasts::To(last) => last < now,
            RevealLasts::Held => false,
            RevealLasts::Ended => true,
        }
    }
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

    /// Ends the first reveal of `area` to `team` that a script holds; nothing when it holds none.
    /// It goes in the next Vision stage, whose fog takes back what it counted.
    pub(crate) fn end(&mut self, team: Team, area: RevealArea) {
        let held = Reveal {
            team,
            area,
            lasts: RevealLasts::Held,
        };
        if let Some(reveal) = self.0.iter_mut().find(|reveal| **reveal == held) {
            reveal.lasts = RevealLasts::Ended;
        }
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

    /// Whether the Vision stage of the tick that starts at `now` ends one.
    pub(crate) fn any_ended(&self, now: Tick) -> bool {
        self.0.iter().any(|reveal| reveal.has_ended(now))
    }

    /// Whether one's last tick came before `now`.
    pub(crate) fn any_past(&self, now: Tick) -> bool {
        let past = |reveal: &Reveal| matches!(reveal.lasts, RevealLasts::To(last) if last < now);
        self.0.iter().any(past)
    }

    /// Drops the reveals that ended by `now`, the others kept in the order made: a reveal stays to
    /// the Vision stage after its last, so a fog filled again in that tick, as after a restore, sees
    /// what the last Vision stage saw.
    pub(crate) fn drop_ended(&mut self, now: Tick) {
        self.0.retain(|under_way| !under_way.has_ended(now));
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
                let placed = match reveal.area {
                    RevealArea::Disc { position, radius } => {
                        radius >= Num::ZERO && position.within_bound()
                    }
                    RevealArea::All => true,
                };
                placed && grid.is_some_and(|grid| reveal.team.index() < grid.teams)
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
