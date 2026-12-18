use std::slice;

use campfire_geometry::Grid;
use campfire_units::Surfaces;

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

    /// The widest kind of each layer that moves on the first surface, by layer, trampling nothing
    /// and on that surface alone, as the one every static body and every wall of a surface
    /// blocks, their rooms by the same rule; none of a layer of no such kind.
    pub(crate) fn widest(&self) -> Self {
        let widest = self
            .kinds
            .chunk_by(|a, b| a.layer == b.layer)
            .filter_map(|layer| {
                let radius = layer
                    .iter()
                    .filter(|kind| kind.grounded())
                    .map(|kind| kind.radius)
                    .max()?;
                Some(Walker {
                    radius,
                    tramples: false,
                    surfaces: Surfaces::FIRST,
                    ..layer[0]
                })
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
    use campfire_units::{Layer, Surface};

    use super::*;

    #[test]
    fn kinds_hold_each_walker_once_by_layer_then_radius() {
        let walker = |layer, radius| Walker {
            layer: Layer::new(layer),
            radius: Distance::new(Num::int(radius)).unwrap(),
            tramples: false,
            surfaces: Surfaces::FIRST,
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
        // A kind of other surfaces is a kind of its own; the widest of a layer is of the widest
        // kind that moves on the first surface, on it alone, and a layer of no such kind has
        // none: a boat of radius 5 widens no layer, and an amphibian's radius 4 widens the first,
        // on the ground alone.
        let water = Surface::new(1);
        let on = |surfaces, layer, radius| Walker {
            surfaces,
            ..walker(layer, radius)
        };
        let boat = on(Surfaces::NONE.with(water), 0, 5);
        let amphibian = on(Surfaces::FIRST.with(water), 0, 4);
        let kinds = WalkerKinds::from([boat, walker(0, 3), amphibian, on(boat.surfaces, 1, 2)]);
        let held: Vec<Walker> = kinds.iter().copied().collect();
        assert_eq!(
            held,
            [walker(0, 3), amphibian, boat, on(boat.surfaces, 1, 2)]
        );
        let widest: Vec<Walker> = kinds.widest().iter().copied().collect();
        assert_eq!(widest, [walker(0, 4)]);
    }
}
