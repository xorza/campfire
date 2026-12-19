use campfire_units::{Surface, Surfaces};

use crate::walker::Walker;

/// Which walkers pass through a body that stands: each trampler, through one that is `trampled`
/// (04-capabilities/navigation.md, A type's static body may be trampled), and each walker that
/// moves on `surface`, through the body of a dead unit that is ground of it
/// (04-capabilities/navigation.md, A dead body leaves ground of its remains); and every walker
/// under one that is `raised` (04-capabilities/navigation.md, A raised body leaves its ground free).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BodyOpening {
    pub trampled: bool,
    pub raised: bool,
    pub surface: Option<Surface>,
}

/// What of a walker opens a body's opening to it: whether it tramples, and its surfaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Passer {
    tramples: bool,
    surfaces: Surfaces,
}

impl BodyOpening {
    /// A body that blocks every walker.
    pub const NONE: Self = Self {
        trampled: false,
        raised: false,
        surface: None,
    };

    pub(crate) fn admits(self, passer: Passer) -> bool {
        let over = |surface| passer.surfaces.holds(surface);
        self.raised || (self.trampled && passer.tramples) || self.surface.is_some_and(over)
    }
}

impl Passer {
    /// One that passes through no body.
    pub(crate) const NONE: Self = Self {
        tramples: false,
        surfaces: Surfaces::NONE,
    };
}

impl From<Walker> for Passer {
    fn from(walker: Walker) -> Self {
        Self {
            tramples: walker.tramples,
            surfaces: walker.surfaces,
        }
    }
}
