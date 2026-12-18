use bevy::app::{App, Plugin};
use bevy::asset::{Asset, embedded_asset};
use bevy::material::AlphaMode;
use bevy::pbr::{Material, MaterialPlugin};
use bevy::reflect::TypePath;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;

/// The material of the smudges' mesh (02-engine-core.md, A smudge bends what lies behind it): it
/// reads what the opaque pass drew, which Bevy's transmissive phase copies for it, and mixes by
/// its alpha, its shader drawing what lies behind each square; of no binding of its own, its
/// vertices carrying each smudge's tint, alpha and jitter.
#[expect(
    clippy::empty_structs_with_brackets,
    reason = "`AsBindGroup`'s derive takes a struct of named fields alone"
)]
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, Default)]
pub(crate) struct SmudgeMaterial {}

/// The smudges' material: its shader, embedded in the client, and its material's plugin.
#[derive(Debug)]
pub(crate) struct SmudgeMaterialPlugin;

/// The smudges' shader, embedded in the client by `SmudgeMaterialPlugin`, from this module's
/// directory.
const SHADER: &str = "embedded://campfire_client/view/effects/smudge_material/smudge.wesl";

impl Plugin for SmudgeMaterialPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "smudge.wesl");
        app.add_plugins(MaterialPlugin::<SmudgeMaterial>::default());
    }
}

impl Material for SmudgeMaterial {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    fn reads_view_transmission_texture(&self) -> bool {
        true
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

#[cfg(test)]
mod tests;
