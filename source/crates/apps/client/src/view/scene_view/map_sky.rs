use bevy::asset::{AssetServer, Handle};
use bevy::camera::Camera3d;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::{Has, With};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::image::{Image, ImageSampler, ImageSamplerDescriptor};
use bevy::light::Skybox;
use bevy::math::Quat;

use crate::view::client_data::ClientLoad;
use crate::view::package_source::PackageAssets;
use crate::view::scene_lights::EXPOSURE;
use crate::view::scene_view::MatchStages;

/// The map's sky, behind all the world, at the colors its file gives whatever the lights
/// (02-engine-core.md, A map's sky is a cube of six pictures).
#[derive(Resource, Debug)]
pub(super) struct ShownSky(Handle<Image>);

impl ShownSky {
    /// Loads the map's sky, as the start reads the client files; none of a map of none.
    pub(super) fn load(
        load: Option<Res<'_, ClientLoad>>,
        assets: Option<Res<'_, AssetServer>>,
        mut commands: Commands<'_, '_>,
    ) {
        let sky = load.as_ref().and_then(|load| load.sky.as_ref());
        let (Some(sky), Some(assets)) = (sky, assets) else {
            return;
        };
        let sampler = ImageSampler::Descriptor(ImageSamplerDescriptor::linear());
        let image = PackageAssets::mode_texture(&assets, &sky.image, sampler);
        commands.insert_resource(Self(image));
    }

    /// Draws the sky but while the match's stage hides it.
    pub(super) fn show(
        sky: Res<'_, Self>,
        stages: MatchStages<'_, '_>,
        cameras: Query<'_, '_, (Entity, Has<Skybox>), With<Camera3d>>,
        mut commands: Commands<'_, '_>,
    ) {
        let shown = !stages.single().is_ok_and(|stage| stage.sky_hidden);
        for (camera, drawn) in &cameras {
            if shown && !drawn {
                commands.entity(camera).insert(Skybox {
                    image: Some(sky.0.clone()),
                    brightness: 1.0 / EXPOSURE.exposure(),
                    rotation: Quat::IDENTITY,
                });
            } else if !shown && drawn {
                commands.entity(camera).remove::<Skybox>();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::app::{App, Update};
    use bevy::ecs::schedule::IntoScheduleConfigs;
    use bevy::ecs::schedule::common_conditions::resource_exists;
    use campfire_mode::MatchStage;

    use super::*;

    #[test]
    fn the_sky_shows_but_while_the_stage_hides_it() {
        let mut app = App::new();
        app.add_systems(Update, ShownSky::show.run_if(resource_exists::<ShownSky>));
        let camera = app.world_mut().spawn(Camera3d::default()).id();
        let drawn = |app: &mut App| {
            app.update();
            app.world().get::<Skybox>(camera).is_some()
        };
        // A map of no sky draws none.
        assert!(!drawn(&mut app));
        app.insert_resource(ShownSky(Handle::default()));
        assert!(drawn(&mut app));
        let stage = MatchStage {
            sky_hidden: true,
            ..MatchStage::default()
        };
        let entity = app.world_mut().spawn(stage).id();
        assert!(!drawn(&mut app));
        app.world_mut()
            .entity_mut(entity)
            .insert(MatchStage::default());
        assert!(drawn(&mut app));
    }
}
