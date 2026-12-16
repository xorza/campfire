use bevy::ecs::query::{Allow, With, Without};
use bevy::ecs::system::{Query, Res, SystemParam};
use bevy::math::Vec3;
use campfire_navigation::{Deck, DeckBook, Decked};
use campfire_sim::{Position, Unpredicted};
use campfire_units::{Body, Dead, MatchGround};

use crate::view::float_num::FloatNum;

/// The surfaces of the living decks the client holds, which a click picks its point on: the
/// map's, and each living unit's of a deck (02-engine-core.md, A click over a deck picks its point
/// on the deck).
#[derive(SystemParam)]
pub(super) struct DeckSurfaces<'w, 's> {
    book: Res<'w, DeckBook>,
    ground: Res<'w, MatchGround>,
    units: DeckedUnits<'w, 's>,
}

/// The living units of a deck the client holds, each one's position and body.
type DeckedUnits<'w, 's> = Query<
    'w,
    's,
    (&'static Position, &'static Body),
    (With<Decked>, Without<Dead>, Allow<Unpredicted>),
>;

impl DeckSurfaces<'_, '_> {
    /// The highest point where the ray from `origin` along `direction` meets a deck, as
    /// `TerrainLogic::pickBridge` picks a bridge; none past them all.
    pub(super) fn hit(&self, origin: Vec3, direction: Vec3) -> Option<Vec3> {
        let Some(layer) = &self.book.layer else {
            return None;
        };
        let units = (self.units.iter())
            .map(|(position, body)| Deck::of_unit(&self.ground, position.get(), body));
        let decks = layer.decks.iter().copied().chain(units);
        let hits = decks.filter_map(|deck| {
            let corners = deck
                .surface()
                .map(|corner| Vec3::new(corner.x.float(), corner.y.float(), corner.z.float()));
            surface_hit(origin, direction, corners)
        });
        hits.max_by(|a, b| a.y.total_cmp(&b.y))
    }
}

/// Where the ray from `origin` along `direction` meets the parallelogram of `corners`, in turn
/// about it, ahead of `origin`, its edges in; none for a ray along its plane. Its corner 2 lies
/// where its edges from corner 0 meet, so corners 0, 1 and 3 give it.
fn surface_hit(origin: Vec3, direction: Vec3, corners: [Vec3; 4]) -> Option<Vec3> {
    let [corner, along_end, _, across_end] = corners;
    let along = along_end - corner;
    let across = across_end - corner;
    // Möller–Trumbore, on a parallelogram, whose two coordinates each run from 0 to 1.
    let normal = direction.cross(across);
    let determinant = along.dot(normal);
    if determinant == 0.0 {
        return None;
    }
    let offset = origin - corner;
    let u = offset.dot(normal) / determinant;
    let side = offset.cross(along);
    let v = direction.dot(side) / determinant;
    let t = across.dot(side) / determinant;
    let within = |coordinate: f32| (0.0..=1.0).contains(&coordinate);
    (within(u) && within(v) && t >= 0.0).then(|| origin + direction * t)
}

#[cfg(test)]
mod tests;
