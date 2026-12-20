use std::f32::consts::FRAC_PI_2;

use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::Allow;
use bevy::ecs::system::{Commands, Local, Query, Res};
use bevy::math::{Quat, Vec3};
use bevy::mesh::Mesh3d;
use bevy::pbr::MeshMaterial3d;
use bevy::transform::components::Transform;
use campfire_actions::{ActionProgress, AttackAim};
use campfire_sim::{EntityIndex, StableId, Unpredicted};

use crate::hud::HudPalette;
use crate::own_player::OwnPlayer;
use crate::selection::marked_units::MarkedUnits;
use crate::view::drawing::Drawing;
use crate::view::look::UnitShape;
use crate::view::scene_view::MARKS;

/// A ring under a unit, a child of the root of its drawing, which the unit's despawn takes along:
/// the unit, what the ring marks, the root it stands under, and the ring.
#[derive(Debug, Clone, Copy)]
pub(super) struct UnitRing {
    unit: StableId,
    marks: Marks,
    root: Entity,
    ring: Entity,
}

/// What a ring under a unit marks: that the player selected the unit, or that the own avatar
/// attacks it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Marks {
    Selected,
    Target,
}

/// A unit and what a ring under it marks, the order rings are kept in.
type RingKey = (StableId, Marks);

/// A ring's width, as a share of its inner radius, which its scale takes to the unit's reach.
pub(super) const RING_WIDTH: f32 = 0.12;

/// How far over the ground a selected unit's ring lies, over an area's disc, and a target's,
/// over that, and how much wider than its reach a target's is.
const SELECTED_LIFT: f32 = 0.035;
const TARGET_LIFT: f32 = 0.04;
const TARGET_SCALE: f32 = 1.25;

impl UnitRing {
    /// Puts a ring under each unit the HUD marks as selected, at its reach, and a wider one under
    /// the unit the own avatar attacks, once each one's drawing has its shape, and again
    /// under a new drawing of it; takes each ring away as its unit leaves the selection or the
    /// attack.
    #[expect(
        clippy::too_many_arguments,
        reason = "a system takes each resource and query it reads"
    )]
    pub(super) fn mark(
        (marked, index): (Res<'_, MarkedUnits>, Res<'_, EntityIndex>),
        palette: Res<'_, HudPalette>,
        own: OwnPlayer<'_, '_>,
        slots: Query<'_, '_, &ActionProgress>,
        units: Query<'_, '_, &Drawing, Allow<Unpredicted>>,
        shapes: Query<'_, '_, &UnitShape>,
        (mut rings, mut wanted): (Local<'_, Vec<Self>>, Local<'_, Vec<RingKey>>),
        mut commands: Commands<'_, '_>,
    ) {
        wanted.clear();
        wanted.extend(marked.units().iter().map(|&unit| (unit, Marks::Selected)));
        let target = own
            .avatar()
            .and_then(|avatar| slots.get(avatar.entity).ok())
            .and_then(ActionProgress::attack_target)
            .and_then(AttackAim::unit);
        wanted.extend(target.map(|target| (target, Marks::Target)));
        wanted.sort_unstable();
        wanted.dedup();
        let root_of = |unit| {
            let root = index
                .get(unit)
                .and_then(|unit| units.get(unit).ok())?
                .root();
            Some((root, shapes.get(root).ok()?))
        };
        rings.retain(|ring| {
            let wants = wanted.binary_search(&(ring.unit, ring.marks)).is_ok();
            let under = root_of(ring.unit).is_some_and(|(root, _)| root == ring.root);
            if !(wants && under) {
                commands.entity(ring.ring).try_despawn();
            }
            wants && under
        });
        let before = rings.len();
        for &(unit, marks) in &*wanted {
            let held = rings[..before]
                .binary_search_by_key(&(unit, marks), |ring| (ring.unit, ring.marks));
            if held.is_ok() {
                continue;
            }
            let Some((root, shape)) = root_of(unit) else {
                continue;
            };
            let (material, scale, lift) = match marks {
                Marks::Selected => (&palette.selected, shape.reach(), SELECTED_LIFT),
                Marks::Target => (&palette.target, TARGET_SCALE * shape.reach(), TARGET_LIFT),
            };
            let ring = commands
                .spawn((
                    Mesh3d(palette.unit_ring.clone()),
                    MARKS,
                    MeshMaterial3d(material.clone()),
                    Transform::from_translation(Vec3::Y * lift)
                        .with_rotation(Quat::from_rotation_x(-FRAC_PI_2))
                        .with_scale(Vec3::splat(scale)),
                    ChildOf(root),
                ))
                .id();
            rings.push(Self {
                unit,
                marks,
                root,
                ring,
            });
        }
        rings.sort_unstable_by_key(|ring| (ring.unit, ring.marks));
    }
}

#[cfg(test)]
mod tests;
