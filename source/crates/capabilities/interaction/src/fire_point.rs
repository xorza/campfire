use serde::{Deserialize, Serialize};

/// The place of a fire point among its container type's points, 256 at most
/// (04-capabilities/combat.md, A container may let its riders fire): a rider holds one a
/// `Riders::take` or an aim gave it, of its container's type, and a decoded one is held by the
/// check of `Riders`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct FirePoint(u8);

impl FirePoint {
    /// The point at `at` among a type's points; none past the 256th.
    pub(crate) fn new(at: usize) -> Option<Self> {
        u8::try_from(at).ok().map(Self)
    }

    pub(crate) fn index(self) -> usize {
        usize::from(self.0)
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use crate::fire_point::FirePoint;

    impl FirePoint {
        /// The point at `at`, of no container's type: what a test of a restore's checks decodes.
        pub const fn at(at: u8) -> Self {
            Self(at)
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::fire_point::FirePoint;

    #[test]
    fn a_point_is_one_of_256() {
        assert_eq!(FirePoint::new(0).map(FirePoint::index), Some(0));
        assert_eq!(FirePoint::new(255).map(FirePoint::index), Some(255));
        assert_eq!(FirePoint::new(256), None);
    }
}
