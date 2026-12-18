use campfire_values::{Article, NameId, NameKind, NameScope, Named};
use serde::{Deserialize, Serialize};

/// A surface walkers move on: its index in the mode's `[navigation] surfaces`, the first the
/// ground of every cell that no wall of a surface covers (04-capabilities/navigation.md, A walker
/// moves on its surfaces).
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Surface(u8);

impl Surface {
    pub const FIRST: Self = Self(0);

    pub const fn new(index: u8) -> Self {
        assert!((index as usize) < Surfaces::MOST, "a surface of a set");
        Self(index)
    }
}

impl NameId for Surface {
    type Scope = ();
    const LIMIT: usize = Surfaces::MOST;

    fn at(index: usize) -> Self {
        Self::new(u8::try_from(index).expect("surfaces fit u8"))
    }

    fn index(self) -> usize {
        self.0 as usize
    }
}

impl Named for Surface {
    const NAMES: NameKind = NameKind::new("surface", Article::A, NameScope::Match);
}

/// The surfaces a walker moves on, a bit each by its index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Surfaces(u16);

impl Surfaces {
    /// The most surfaces a mode declares, a bit each.
    pub const MOST: usize = u16::BITS as usize;
    /// None: a body that stands moves on no surface, so every wall blocks it.
    pub const NONE: Self = Self(0);
    /// The mode's first surface alone, as a walker moves that names none.
    pub const FIRST: Self = Self(1);

    /// These and `surface`.
    #[must_use]
    pub const fn with(self, surface: Surface) -> Self {
        Self(self.0 | (1 << surface.0))
    }

    /// Whether `surface` is one of them.
    pub const fn holds(self, surface: Surface) -> bool {
        self.0 & (1 << surface.0) != 0
    }
}

impl FromIterator<Surface> for Surfaces {
    fn from_iter<I: IntoIterator<Item = Surface>>(surfaces: I) -> Self {
        surfaces.into_iter().fold(Self::NONE, Self::with)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_set_holds_the_surfaces_it_was_made_of_and_no_other() {
        let water = Surface::new(1);
        let set: Surfaces = [Surface::FIRST, water].into_iter().collect();
        // The ground's bit and water's: 0b11.
        assert_eq!(set, Surfaces(0b11));
        assert!(set.holds(Surface::FIRST) && set.holds(water));
        assert!(!set.holds(Surface::new(2)));
        assert_eq!(Surfaces::NONE.with(Surface::FIRST), Surfaces::FIRST);
        assert!(!Surfaces::NONE.holds(Surface::FIRST));
        let last = Surface::at(Surfaces::MOST - 1);
        assert_eq!(Surfaces::NONE.with(last), Surfaces(1 << 15));
    }
}
