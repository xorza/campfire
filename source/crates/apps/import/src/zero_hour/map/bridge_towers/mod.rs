use std::collections::BTreeMap;
use std::f32::consts::PI;

use bevy_math::Vec2;
use campfire_client_files::{ClientObject, ObjectLook};
use campfire_common::DeclaredName;
use campfire_units::Ground;

use crate::zero_hour::error::MapError;
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::format::map::map_object::{MapObject, ObjectPlace};
use crate::zero_hour::looks::axes;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::types::import_names::ImportNames;

/// The towers a landmark bridge stands on, as `Bridge::Bridge(Object*)` creates them
/// (09-zero-hour.md, A landmark bridge holds a deck and stands on its towers).
#[derive(Debug)]
pub(crate) struct BridgeTowers;

/// A landmark bridge placed on a map: its object, where the map places it, its place in the
/// game's frame, and its index among the map's objects.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PlacedBridge<'a> {
    pub(crate) template: &'a IniObject,
    pub(crate) place: ObjectPlace,
    pub(crate) object: &'a MapObject,
    pub(crate) at: usize,
}

/// What a landmark bridge's towers are found by: the install's rules, the names the objects took,
/// the object looks of the package, and the map's ground.
#[derive(Debug)]
pub(crate) struct TowerSources<'a, 'r> {
    pub(crate) rules: &'r ZeroHourRules,
    pub(crate) names: &'a mut ImportNames<'r>,
    pub(crate) object_looks: &'a BTreeMap<DeclaredName, ObjectLook>,
    pub(crate) ground: &'a Ground,
}

impl BridgeTowers {
    /// The client objects of the towers of `bridge`, of `Roads.ini`'s bridge of its name: from its
    /// start's left corner, its start's right, its end's left and its end's right, each of the
    /// tower template the bridge names there, pushed out across the bridge from the box's corner
    /// by the template's radius, at the bridge's height, turned as the bridge is, half a turn more
    /// at its start; none of a template the INI lacks, and none drawn of a template of no look.
    /// An error for a tower at no place the engine holds.
    pub(crate) fn of(
        bridge: PlacedBridge<'_>,
        sources: TowerSources<'_, '_>,
    ) -> Result<Vec<ClientObject>, MapError> {
        let PlacedBridge {
            template,
            place,
            object,
            at,
        } = bridge;
        let TowerSources {
            rules,
            names,
            object_looks,
            ground,
        } = sources;
        let Some(roads) = rules.roads.bridge(&template.name) else {
            return Ok(Vec::new());
        };
        let geometry = template.geometry();
        let [half_x, half_y] = [geometry.major, geometry.minor];
        let [x, y, _] = object.position;
        let (s, c) = libm::sincosf(place.radians);
        let corners = [
            Vec2::new(x - half_x * c - half_y * s, y + half_y * c - half_x * s),
            Vec2::new(x - half_x * c + half_y * s, y - half_y * c - half_x * s),
            Vec2::new(x + half_x * c - half_y * s, y + half_y * c + half_x * s),
            Vec2::new(x + half_x * c + half_y * s, y - half_y * c + half_x * s),
        ];
        let out = (corners[2] - corners[3]).normalize_or_zero();
        let center = axes::ground(place.ground).ok_or(MapError::Placement(at))?;
        let top = ground.height(center[0], center[1]) + place.height;
        let mut towers = Vec::new();
        for (side, (name, corner)) in roads.towers.iter().zip(corners).enumerate() {
            let Some(tower) = name.as_deref().and_then(|name| rules.objects.named(name)) else {
                continue;
            };
            let offset = tower.geometry().major;
            // Left towers stand out to the left, right ones to the right; the start's, the first
            // two, half a turn round.
            let left = side % 2 == 0;
            let point = if left {
                corner + out * offset
            } else {
                corner - out * offset
            };
            let turn = if side < 2 { PI } else { 0.0 };
            let look = DeclaredName::from(names.take(tower)?);
            if !object_looks.contains_key(&look) {
                continue;
            }
            let point = match [point.x, point.y].map(game_float::to_num) {
                [Ok(x), Ok(y)] => axes::ground([x, y]),
                _ => None,
            };
            let point = point.ok_or(MapError::Placement(at))?;
            let angle =
                MapObject::degrees_of(place.radians + turn).ok_or(MapError::Placement(at))?;
            towers.push(ClientObject {
                look,
                position: point,
                height: top - ground.height(point[0], point[1]),
                angle,
                conditions: None,
            });
        }
        Ok(towers)
    }
}

#[cfg(test)]
mod tests;
