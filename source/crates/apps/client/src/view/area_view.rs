use bevy::app::{App, Plugin, Startup, Update};
use bevy::asset::{Assets, Handle};
use bevy::camera::visibility::Visibility;
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::{Allow, Has, With, Without};
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::system::{Commands, Query, Res, ResMut};
use bevy::material::AlphaMode;
use bevy::math::Vec3;
use bevy::mesh::{Mesh, Mesh3d, Meshable};
use bevy::pbr::{MeshMaterial3d, StandardMaterial};
use bevy::shape::Cylinder;
use bevy::transform::components::Transform;
use campfire_areas::{Area, AreaReach};
use campfire_host::ReceivedTick;
use campfire_sim::{Position, Unpredicted};
use campfire_values::UnitType;

use crate::view::drawing::{Drawing, DrawingOf};
use crate::view::float_num::FloatNum;
use crate::view::glide::{Follows, Glide, Spot};
use crate::view::map_metric;
use crate::view::map_metric::Lifts;
use crate::view::view_systems::DrawSystems;

/// Draws each area the client receives, of a mode with areas: a see-through disc of its radius
/// on the ground, which glides as a unit's drawing does.
#[derive(Debug)]
pub(crate) struct AreaViewPlugin;

/// The disc of radius 1 an area's drawing scales to its radius, and its see-through tint, which
/// shows the ground under it.
#[derive(Resource, Debug)]
struct AreaPalette {
    disc: Handle<Mesh>,
    reach: Handle<StandardMaterial>,
}

/// The areas not drawn yet: where each lies, its type, and whether the client only receives it.
type NewAreas<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static Position,
        &'static UnitType,
        Has<Unpredicted>,
    ),
    (With<Area>, Without<Drawing>, Allow<Unpredicted>),
>;

/// An area's disc: how thick it is, and how far over the ground it lies, so the ground does not
/// hide it.
const AREA_THICKNESS: f32 = 0.02;
pub(crate) const AREA_LIFT: f32 = 0.03;

impl Plugin for AreaViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, Self::set_palette);
        app.add_systems(Update, Self::draw_areas.in_set(DrawSystems));
    }
}

impl AreaViewPlugin {
    fn set_palette(
        mut commands: Commands<'_, '_>,
        mut meshes: ResMut<'_, Assets<Mesh>>,
        mut materials: ResMut<'_, Assets<StandardMaterial>>,
    ) {
        commands.insert_resource(AreaPalette {
            disc: meshes.add(Cylinder::new(1.0, AREA_THICKNESS).mesh()),
            reach: materials.add(StandardMaterial {
                base_color: Color::srgba(1.0, 0.6, 0.2, 0.35),
                alpha_mode: AlphaMode::Blend,
                ..StandardMaterial::default()
            }),
        });
    }

    /// Gives each area the client received a drawing where it lies: a see-through disc of its
    /// radius on the ground, which glides as a unit's drawing does.
    fn draw_areas(
        palette: Res<'_, AreaPalette>,
        newest: Res<'_, ReceivedTick>,
        areas: NewAreas<'_, '_>,
        reach: AreaReach<'_>,
        lifts: Lifts<'_>,
        mut commands: Commands<'_, '_>,
    ) {
        let heights = lifts.get();
        for (area, &position, &unit_type, received) in &areas {
            let Some(follows) = Follows::of(received, *newest) else {
                continue;
            };
            let radius = reach
                .radius(unit_type)
                .expect("an area's type has its reach")
                .get()
                .float();
            let disc = commands
                .spawn((
                    Mesh3d(palette.disc.clone()),
                    MeshMaterial3d(palette.reach.clone()),
                    Transform::from_translation(Vec3::Y * AREA_LIFT)
                        .with_scale(Vec3::new(radius, 1.0, radius)),
                ))
                .id();
            let at = map_metric::ground(position, heights);
            commands
                .spawn((
                    DrawingOf(area),
                    Transform::from_translation(at),
                    Visibility::default(),
                    Glide::rest(
                        Spot {
                            point: at,
                            yaw: 0.0,
                        },
                        follows,
                    ),
                ))
                .add_child(disc);
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::hierarchy::Children;
    use bevy::math::Vec3;
    use bevy::transform::components::Transform;
    use campfire_areas::{AreaSpec, Areas};
    use campfire_capabilities::internals::AreasFixtures;
    use campfire_declarations::ById;
    use campfire_math::Num;
    use campfire_names::MatchNames;
    use campfire_sim::{IdAllocator, Position};
    use campfire_units::{TypeOrigin, TypeOriginBook};
    use campfire_values::{PackageIndex, Team, UnitType};

    use crate::test_app;
    use crate::view::area_view::{AREA_LIFT, AreaViewPlugin};
    use crate::view::drawing::Drawing;

    #[test]
    fn an_area_is_drawn_where_it_lies_as_a_disc_of_its_radius() {
        let origins: TypeOriginBook = [TypeOrigin {
            package: PackageIndex::MODE,
            name: "fire_pool".into(),
        }]
        .into_iter()
        .collect();
        let (unit_type, _) = origins.iter().next().unwrap();
        // An area 2.5 m wide at (3, −4), whose reach the view's areas read from the first frame.
        let mut area = None;
        let mut app = test_app::match_view(|app| {
            let radius = Num::from_bits(5 << (Num::FRAC_BITS - 1));
            // The client holds the areas' book as the client's areas declare it, and the match's
            // names.
            app.init_resource::<ById<UnitType, AreaSpec>>();
            app.init_resource::<MatchNames>();
            area = Some(Areas::standing(app.world_mut(), unit_type, radius));
            app.add_plugins(AreaViewPlugin);
        });
        let area = area.unwrap();
        let lies = app
            .world_mut()
            .spawn((
                IdAllocator::default().allocate(),
                Position::from((3, 0, -4)),
                Team::new(0),
                unit_type,
                area,
            ))
            .id();
        app.update();
        let world = app.world();
        let root = world.get::<Drawing>(lies).unwrap().root();
        let at = world.get::<Transform>(root).unwrap().translation;
        assert_eq!(at, Vec3::new(3.0, 0.0, -4.0));
        let disc = world.get::<Children>(root).unwrap()[0];
        let disc = world.get::<Transform>(disc).unwrap();
        assert_eq!(disc.scale, Vec3::new(2.5, 1.0, 2.5));
        assert_eq!(disc.translation, Vec3::Y * AREA_LIFT);
    }
}
