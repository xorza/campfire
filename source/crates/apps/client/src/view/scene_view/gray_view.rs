use bevy::core_pipeline::fullscreen_material::FullscreenMaterial;
use bevy::ecs::component::Component;
use bevy::render::RenderApp;
use bevy::render::extract_component::ExtractComponent;
use bevy::render::render_resource::ShaderType;
use bevy::shader::ShaderRef;

/// Draws the camera's view in shades of gray, as far as its share, from 0, its own colors, to 1.
#[derive(Component, ExtractComponent, ShaderType, Debug, Clone, Copy, Default, PartialEq)]
#[extract_app(RenderApp)]
pub(crate) struct GrayView {
    share: f32,
}

/// The gray's shader, embedded in the client by `SceneViewPlugin`, from this module's directory.
pub(crate) const SHADER: &str = "embedded://campfire_client/view/scene_view/gray.wesl";

impl GrayView {
    pub(crate) const fn new(share: f32) -> Self {
        Self { share }
    }
}

impl FullscreenMaterial for GrayView {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}
