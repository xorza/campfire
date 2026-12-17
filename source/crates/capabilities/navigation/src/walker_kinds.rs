use std::slice;

use campfire_geometry::Grid;

use crate::kind_room::KindRoom;
use crate::room_rule::RoomRule;
use crate::walker::Walker;

/// The kinds of walker of a match: each once, by layer, then by radius, as the pathing grid keeps
/// one clearance for each; and the mode's rule of their rooms.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WalkerKinds {
    kinds: Vec<Walker>,
    rule: RoomRule,
}

impl WalkerKinds {
    pub fn iter(&self) -> slice::Iter<'_, Walker> {
        self.kinds.iter()
    }

    pub const fn len(&self) -> usize {
        self.kinds.len()
    }

    pub const fn is_empty(&self) -> bool {
        self.kinds.is_empty()
    }

    /// The same kinds, their rooms by `rule`.
    #[must_use]
    pub fn ruled(self, rule: RoomRule) -> Self {
        Self { rule, ..self }
    }

    /// The place of `walker` among the kinds, when it is one.
    pub(crate) fn position(&self, walker: Walker) -> Option<usize> {
        self.kinds.binary_search(&walker).ok()
    }

    /// These kinds and `more`, their rooms by the same rule.
    #[must_use]
    pub(crate) fn joined(&self, more: impl IntoIterator<Item = Walker>) -> Self {
        let kinds = self.kinds.iter().copied().chain(more);
        kinds.collect::<Self>().ruled(self.rule.clone())
    }

    /// The widest kind of each layer, by layer, trampling nothing, as the one every static body
    /// blocks, their rooms by the same rule.
    pub(crate) fn widest(&self) -> Self {
        let widest = self
            .kinds
            .chunk_by(|a, b| a.layer == b.layer)
            .map(|layer| Walker {
                tramples: false,
                ..*layer.last().expect("a chunk is never empty")
            });
        widest.collect::<Self>().ruled(self.rule.clone())
    }

    /// The room of `walker`, of the mode's rule, on `grid`, the map's pathing cells.
    pub(crate) fn room(&self, grid: Grid, walker: Walker) -> KindRoom {
        KindRoom::new(grid, &self.rule, walker)
    }
}

impl FromIterator<Walker> for WalkerKinds {
    fn from_iter<I: IntoIterator<Item = Walker>>(walkers: I) -> Self {
        let mut kinds: Vec<Walker> = walkers.into_iter().collect();
        kinds.sort_unstable();
        kinds.dedup();
        Self {
            kinds,
            rule: RoomRule::Radius,
        }
    }
}

impl<const N: usize> From<[Walker; N]> for WalkerKinds {
    fn from(walkers: [Walker; N]) -> Self {
        walkers.into_iter().collect()
    }
}

impl<'a> IntoIterator for &'a WalkerKinds {
    type Item = &'a Walker;
    type IntoIter = slice::Iter<'a, Walker>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

#[cfg(test)]
mod tests {
    use campfire_math::{Distance, Num};
    use campfire_units::Layer;

    use super::*;

    #[test]
    fn kinds_hold_each_walker_once_by_layer_then_radius() {
        let walker = |layer, radius| Walker {
            layer: Layer::new(layer),
            radius: Distance::new(Num::int(radius)).unwrap(),
            tramples: false,
        };
        let kinds = WalkerKinds::from([walker(1, 2), walker(0, 3), walker(0, 1), walker(0, 3)]);
        let held: Vec<Walker> = kinds.iter().copied().collect();
        assert_eq!(held, [walker(0, 1), walker(0, 3), walker(1, 2)]);
        assert_eq!(kinds.iter().size_hint(), (3, Some(3)));
        assert_eq!(kinds.position(walker(0, 3)), Some(1));
        assert_eq!(kinds.position(walker(1, 1)), None);
        let widest: Vec<Walker> = kinds.widest().iter().copied().collect();
        assert_eq!(widest, [walker(0, 3), walker(1, 2)]);
        // A trampler is a kind of its own beside the walker of its radius, after it; the widest
        // of a layer tramples nothing, whichever of the two its radius has.
        let trampler = |layer, radius| Walker {
            tramples: true,
            ..walker(layer, radius)
        };
        let kinds = WalkerKinds::from([trampler(0, 3), walker(0, 3), trampler(1, 4), walker(0, 1)]);
        let held: Vec<Walker> = kinds.iter().copied().collect();
        assert_eq!(
            held,
            [walker(0, 1), walker(0, 3), trampler(0, 3), trampler(1, 4)]
        );
        let widest: Vec<Walker> = kinds.widest().iter().copied().collect();
        assert_eq!(widest, [walker(0, 3), walker(1, 4)]);
    }
}
