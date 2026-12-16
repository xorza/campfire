use bevy_math::Vec3;
use campfire_math::Num;
use campfire_navigation::{Deck, DeckData};
use campfire_units::{Ground, MapPoint};

use crate::zero_hour::error::MapError;
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::roads_ini::RoadsIni;
use crate::zero_hour::format::map::map_object::MapObject;
use crate::zero_hour::looks::axes;
use crate::zero_hour::looks::model_import::laid_model::{LaidMesh, LaidPart};
use crate::zero_hour::loss::bridge_drop_cause::BridgeDropCause;
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::map::bridge_model::{BridgeEnds, LaidSections};
use crate::zero_hour::map::bridge_models::BridgeModels;

/// A map's drawn bridges as the import lays them (09-zero-hour.md, A drawn bridge is a map's deck
/// and a map's model): the deck of each, in the map's order; their sections laid as one mesh, none
/// for a map of none; and those it drops, by their template, each with why.
#[derive(Debug)]
pub(crate) struct MapBridges {
    pub(crate) decks: Vec<DeckData>,
    pub(crate) laid: Option<LaidBridges>,
    pub(crate) dropped: Vec<Dropped<BridgeDropCause>>,
}

/// The sections of a map's drawn bridges, laid as one mesh from its first bridge's start, which
/// stands at `position` of the ground plane, `FLOAT` above the ground there, and how many bridges
/// they draw.
#[derive(Debug)]
pub(crate) struct LaidBridges {
    pub(crate) position: [Num; 2],
    pub(crate) bridges: usize,
    pub(crate) mesh: LaidMesh,
}

/// What a map's bridges are laid of: its objects, the bridges of `Roads.ini`, their models, and
/// its ground.
#[derive(Debug, Clone, Copy)]
pub(crate) struct BridgeSources<'a> {
    pub(crate) objects: &'a [MapObject],
    pub(crate) roads: &'a RoadsIni,
    pub(crate) models: &'a BridgeModels,
    pub(crate) ground: &'a Ground,
}

/// A bridge laid: its template's texture, and the triangles of its sections.
#[derive(Debug)]
struct LaidBridge<'a> {
    texture: &'a str,
    triangles: std::ops::Range<usize>,
}

/// The most drawn bridges a map lays, as `W3DBridgeBuffer::addBridge` takes no more
/// (`MAX_BRIDGES`).
const MOST: usize = 200;

impl MapBridges {
    /// How far above the ground a drawn bridge's ends stand (`BRIDGE_FLOAT_AMT`), exact in a
    /// `Num`.
    pub(crate) const FLOAT: Num = Num::from_bits(1 << (Num::FRAC_BITS - 2));

    /// The bridges of `sources`, as `W3DBridgeBuffer::loadBridges` pairs them: each object that
    /// starts a drawn bridge and the one after it, when that one ends it, of a template of
    /// `Roads.ini`'s bridges whose model loads, up to `MOST`, each end `FLOAT` above the ground,
    /// drawn when its ends lie apart; a deck of each drawn that overlaps no earlier one; an error
    /// for an end of no number the engine holds, by its object's index.
    pub(crate) fn of(sources: BridgeSources<'_>) -> Result<Self, MapError> {
        let BridgeSources {
            objects,
            roads,
            models,
            ground,
        } = sources;
        let mut decks = Vec::new();
        let mut laid_decks: Vec<Deck> = Vec::new();
        let mut dropped = Vec::new();
        let mut sections = LaidSections::default();
        let mut laid = Vec::new();
        let mut first = None;
        let mut loaded = 0;
        let mut at = 0;
        while let Some(start) = objects.get(at) {
            at += 1;
            if !start.is_bridge_start() {
                continue;
            }
            let Some(end) = objects.get(at) else {
                break;
            };
            if !end.is_bridge_end() {
                continue;
            }
            at += 1;
            if loaded == MOST {
                continue;
            }
            let drop = |cause| Dropped::of(&start.template, cause);
            let Some(bridge) = roads.bridge(&start.template) else {
                dropped.push(drop(BridgeDropCause::NoTemplate));
                continue;
            };
            let Some(model) = models.get(&bridge.model) else {
                dropped.push(drop(BridgeDropCause::NoModel));
                continue;
            };
            loaded += 1;
            let [from, to] = [at - 2, at - 1].map(|at| Self::end(&objects[at], ground, at));
            let (from, to) = (from?, to?);
            let ends = BridgeEnds {
                from: from.game,
                to: to.game,
                scale: bridge.scale,
            };
            let deck = model.deck(ends);
            let point = |point: Vec3, at| {
                let ground = match [point.x, point.y].map(game_float::to_num) {
                    [Ok(x), Ok(y)] => axes::ground([x, y]),
                    _ => None,
                };
                ground.ok_or(MapError::Placement(at))
            };
            let deck_points = [point(deck.from, at - 2)?, point(deck.to, at - 1)?];
            let heights = [from.height, to.height];
            let laid_deck = game_float::to_num(deck.width).ok().and_then(|width| {
                let deck = Deck::new(deck_points[0], deck_points[1], width, heights).ok()?;
                Some(DeckData {
                    from: MapPoint::Ground(deck_points[0]),
                    to: MapPoint::Ground(deck_points[1]),
                    width,
                    heights,
                })
                .zip(Some(deck))
            });
            let Some((data, engine)) = laid_deck else {
                dropped.push(drop(BridgeDropCause::NoDeck));
                continue;
            };
            if laid_decks.iter().any(|earlier| earlier.overlaps(&engine)) {
                dropped.push(drop(BridgeDropCause::Overlaps));
            } else {
                laid_decks.push(engine);
                decks.push(data);
            }
            first.get_or_insert((from.point, from.game));
            let before = sections.triangles.len();
            model.lay(ends, &mut sections);
            laid.push(LaidBridge {
                texture: &bridge.texture,
                triangles: before..sections.triangles.len(),
            });
        }
        let laid = first.map(|(position, anchor)| LaidBridges {
            position,
            bridges: laid.len(),
            mesh: Self::mesh(&sections, &laid, anchor),
        });
        Ok(Self {
            decks,
            laid,
            dropped,
        })
    }

    /// The end `object`, at `at` among the map's objects, of a drawn bridge: its point on the
    /// engine's ground plane, its height there `FLOAT` above `ground`, and its place in the
    /// game's frame at that height.
    fn end(object: &MapObject, ground: &Ground, at: usize) -> Result<BridgeEnd, MapError> {
        let point = object.ground().and_then(axes::ground);
        let point = point.ok_or(MapError::Placement(at))?;
        let height = ground.height(point[0], point[1]) + Self::FLOAT;
        let [x, y, _] = object.position;
        Ok(BridgeEnd {
            point,
            height,
            game: Vec3::new(x, y, game_float::of_num(height)),
        })
    }

    /// The mesh of `sections` from `anchor`, on glTF's axes, a part of each texture, in the order
    /// its bridges first laid it, of its bridges' triangles in their order.
    fn mesh(sections: &LaidSections, laid: &[LaidBridge<'_>], anchor: Vec3) -> LaidMesh {
        let mut parts: Vec<LaidPart> = Vec::new();
        for bridge in laid {
            let triangles = &sections.triangles[bridge.triangles.clone()];
            match parts.iter_mut().find(|part| part.texture == bridge.texture) {
                Some(part) => part.triangles.extend_from_slice(triangles),
                None => parts.push(LaidPart {
                    texture: bridge.texture.to_owned(),
                    triangles: triangles.to_vec(),
                }),
            }
        }
        LaidMesh {
            positions: (sections.positions.iter())
                .map(|&position| axes::y_up((position - anchor).to_array()))
                .collect(),
            normals: (sections.normals.iter())
                .map(|normal| axes::y_up(normal.to_array()))
                .collect(),
            coordinates: sections.coordinates.clone(),
            parts,
        }
    }
}

/// An end of a drawn bridge: its point on the engine's ground plane, its height above the
/// ground's zero, and its place in the game's frame.
#[derive(Debug, Clone, Copy)]
struct BridgeEnd {
    point: [Num; 2],
    height: Num,
    game: Vec3,
}

#[cfg(test)]
mod tests;
