use bevy_ecs::resource::Resource;
use bevy_ecs::world::World;
use campfire_declarations::Cache;
use campfire_geometry::Metric;
use campfire_math::{Num, Vec3};

use crate::map::deck::Deck;
use crate::map::match_ground::MatchGround;

/// The match's living decks, the map's and its units', as the capability that walks them keeps
/// them: what an aim at a point and a shot that falls meet above the ground
/// (04-capabilities/combat.md, A shot meets the deck over its point). Derived from the map and the
/// living units, never state.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
pub struct MatchDecks {
    decks: Vec<Deck>,
    /// How many of them are the map's, before the units'.
    map_decks: usize,
}

impl Cache for MatchDecks {
    fn installed(_: &World) -> Option<Self> {
        Some(Self::default())
    }

    /// The map's decks alone.
    fn clear(&mut self) {
        self.set_units([]);
    }
}

impl MatchDecks {
    /// The decks of a map of `decks`, with no unit's yet.
    pub fn of_map(decks: &[Deck]) -> Self {
        Self {
            decks: decks.to_vec(),
            map_decks: decks.len(),
        }
    }

    /// Each deck, the map's first.
    pub fn all(&self) -> &[Deck] {
        &self.decks
    }

    /// Takes `units` for the living units' decks.
    pub fn set_units(&mut self, units: impl IntoIterator<Item = Deck>) {
        self.decks.truncate(self.map_decks);
        self.decks.extend(units);
    }

    /// The position on the surface at `point`, `[x, z]`, of a planar map of `ground`: on the
    /// highest deck over it, as `getHighestLayerForDestination` places a destination, else on the
    /// ground.
    pub fn surface(&self, ground: &MatchGround, point: [Num; 2]) -> Vec3 {
        debug_assert_eq!(ground.metric(), Metric::Planar, "3D space has no surface");
        let [x, z] = point;
        let on_ground = Vec3::new(x, Num::ZERO, z);
        let decks = self
            .decks
            .iter()
            .filter(|deck| deck.holds(point, Num::ZERO, Num::ZERO));
        let height = decks.map(|deck| deck.height_at(point)).max();
        height.map_or(on_ground, |height| {
            let over = height - ground.point(on_ground).y;
            Vec3::new(x, over.max(Num::ZERO), z)
        })
    }

    /// How high `position` stands over the surface under it, of `ground`: over the highest deck it
    /// does not stand under, as `HeightDieUpdate` measures a bomb's height, else over the ground;
    /// in 3D space, its height.
    pub fn height_over(&self, ground: &MatchGround, position: Vec3) -> Num {
        let over_decks = self.decks.iter().filter_map(|deck| {
            let over = ground.point(position).y - deck.height_at([position.x, position.z]);
            let holds = deck.holds([position.x, position.z], Num::ZERO, Num::ZERO);
            (holds && over >= Num::ZERO).then_some(over)
        });
        over_decks.fold(position.y, Num::min)
    }

    /// Where a shot aimed at the position `aimed` on `ground` falls that strays to `point`: on the
    /// surface there, or, of an aim that stands under a deck, on the ground, as Zero Hour's
    /// scatter falls on its target's layer (`WeaponTemplate::fireWeaponTemplate`); `point` itself
    /// in 3D space.
    pub fn strayed(&self, ground: &MatchGround, aimed: Vec3, point: Vec3) -> Vec3 {
        if ground.metric() == Metric::Spatial || self.decks.is_empty() {
            return point;
        }
        if aimed.y < self.surface(ground, [aimed.x, aimed.z]).y {
            return Vec3::new(point.x, Num::ZERO, point.z);
        }
        self.surface(ground, [point.x, point.z])
    }

    /// Where the line in space from `from` to `to` first falls through a deck; none where it falls
    /// through none.
    pub fn fallen_through(&self, from: Vec3, to: Vec3) -> Option<Vec3> {
        let met = self
            .decks
            .iter()
            .filter_map(|deck| deck.fallen_through(from, to));
        met.min_by_key(|&met| (met - from).length_squared_bits())
    }
}

#[cfg(test)]
mod tests;
