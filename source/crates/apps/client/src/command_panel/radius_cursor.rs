use std::f32::consts::FRAC_PI_2;

use bevy::asset::{Assets, Handle};
use bevy::camera::visibility::Visibility;
use bevy::color::Color;
use bevy::ecs::change_detection::DetectChangesMut;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::{With, Without};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Query, Res, ResMut, Single};
use bevy::material::AlphaMode;
use bevy::math::{Quat, Vec3};
use bevy::mesh::{Mesh, Mesh3d, Meshable};
use bevy::pbr::{MeshMaterial3d, StandardMaterial};
use bevy::shape::Annulus;
use bevy::transform::components::Transform;
use campfire_math::Distance;

use crate::command_panel::aimed_command::{AimedCommand, PointCommand};
use crate::command_panel::panel_looks::PanelLooks;
use crate::pointer::Pointer;
use crate::view::drawing::DrawingOf;
use crate::view::float_num::FloatNum;

/// The ring that follows the ground point under the cursor while the player aims a cast at a point
/// whose action's look gives the radius of its cursor, as `InGameUI::handleRadiusCursor` moves
/// the original's radius decal (02-engine-core.md, An aimed action shows its radius).
#[derive(Component, Debug)]
pub(super) struct RadiusCursor;

/// The cursor's ring, apart from the drawings whose places the pointer reads.
type Ring = (With<RadiusCursor>, Without<DrawingOf>);

/// The see-through tint every radius cursor draws in.
#[derive(Resource, Debug)]
pub(super) struct RadiusTint(Handle<StandardMaterial>);

/// The width of a cursor's ring, and its lift over the ground point, which keeps it above the
/// ground's faces about the point.
const RING_WIDTH_M: f32 = 2.0;

const LIFT_M: f32 = 0.5;

impl RadiusCursor {
    /// Adds the tint the cursors draw in.
    pub(super) fn add_tint(
        mut materials: ResMut<'_, Assets<StandardMaterial>>,
        mut commands: Commands<'_, '_>,
    ) {
        let tint = materials.add(StandardMaterial {
            base_color: Color::srgba(1.0, 0.85, 0.3, 0.6),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..StandardMaterial::default()
        });
        commands.insert_resource(RadiusTint(tint));
    }

    /// Spawns, hidden until it follows the cursor, the ring of the cast `aiming` aims in place of
    /// any of the aim before, as the aim starts or changes: none for a command other than a cast
    /// at a point, or of an action whose look gives no radius.
    pub(super) fn show(
        (aiming, looks, tint): (
            Res<'_, AimedCommand>,
            Res<'_, PanelLooks>,
            Res<'_, RadiusTint>,
        ),
        rings: Query<'_, '_, Entity, With<Self>>,
        mut meshes: ResMut<'_, Assets<Mesh>>,
        mut commands: Commands<'_, '_>,
    ) {
        Self::hide(rings, commands.reborrow());
        let AimedCommand::Point(PointCommand::Cast { action, .. }) = *aiming else {
            return;
        };
        let Some(radius) = looks.cursor_radius(action) else {
            return;
        };
        commands.spawn((
            Self,
            Mesh3d(meshes.add(Self::ring(radius).mesh())),
            MeshMaterial3d(tint.0.clone()),
            Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
            Visibility::Hidden,
        ));
    }

    /// The flat ring of a cursor of `radius`: `RING_WIDTH_M` wide inside its radius, a disc for a
    /// radius no wider.
    pub(super) fn ring(radius: Distance) -> Annulus {
        let outer = radius.get().float();
        Annulus::new((outer - RING_WIDTH_M).max(0.0), outer)
    }

    /// Stands the ring at the ground point under the cursor, hidden while the cursor is off the
    /// ground or over the UI.
    pub(super) fn follow(
        pointer: Pointer<'_, '_>,
        ring: Single<'_, '_, (&mut Transform, &mut Visibility), Ring>,
    ) {
        let (mut transform, mut visibility) = ring.into_inner();
        let Some(ground) = pointer.ground().filter(|_| !pointer.is_over_ui()) else {
            visibility.set_if_neq(Visibility::Hidden);
            return;
        };
        transform.translation = ground + Vec3::Y * LIFT_M;
        visibility.set_if_neq(Visibility::Inherited);
    }

    /// Takes the ring down as the aim ends.
    pub(super) fn hide(rings: Query<'_, '_, Entity, With<Self>>, mut commands: Commands<'_, '_>) {
        for ring in &rings {
            commands.entity(ring).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use bevy::ecs::query::With;
    use bevy::ecs::system::RunSystemOnce;
    use campfire_client_files::PanelGrid;
    use campfire_math::{Distance, Num};
    use campfire_sim::IdAllocator;
    use campfire_values::ActionId;

    use crate::command_panel::aimed_command::{AimedCommand, PointCommand};
    use crate::command_panel::panel_looks::PanelLooks;
    use crate::command_panel::radius_cursor::RadiusCursor;
    use crate::test_app;

    #[test]
    fn an_aimed_cast_of_a_cursor_radius_shows_its_ring_in_place_of_the_aim_before() {
        // The bomb's look gives a cursor of 170 m, the scan's none: a ring 2 m wide inside 170 m
        // shows for the bomb, none for the scan or an attack move, and a radius of 1 m is a disc.
        let ring = |radius| RadiusCursor::ring(Distance::new(Num::int(radius)).unwrap());
        assert_eq!(
            [ring(170), ring(1)].map(|ring| [ring.inner_circle.radius, ring.outer_circle.radius]),
            [[168.0, 170.0], [0.0, 1.0]]
        );
        let (bomb, scan) = (ActionId::new(1), ActionId::new(2));
        let radius = Distance::new(Num::int(170)).unwrap();
        let looks = PanelLooks::new(PanelGrid::default(), BTreeMap::new(), Vec::new())
            .with_cursor_radius(bomb, radius);
        let mut app = test_app::view();
        app.insert_resource(looks);
        let world = app.world_mut();
        world.run_system_once(RadiusCursor::add_tint).unwrap();
        let unit = IdAllocator::default().allocate();
        let cast = |action| {
            AimedCommand::Point(PointCommand::Cast {
                unit,
                slot: 0,
                action,
            })
        };
        let mut rings = |aim| {
            world.insert_resource(aim);
            world.run_system_once(RadiusCursor::show).unwrap();
            let mut rings = world.query_filtered::<(), With<RadiusCursor>>();
            rings.iter(world).count()
        };
        let shown = [
            rings(cast(bomb)),
            rings(cast(bomb)),
            rings(cast(scan)),
            rings(AimedCommand::Point(PointCommand::AttackMove)),
        ];
        assert_eq!(shown, [1, 1, 0, 0]);
    }
}
