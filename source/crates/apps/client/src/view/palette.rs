use bevy::asset::Handle;
use bevy::ecs::resource::Resource;
use bevy::mesh::Mesh;
use bevy::pbr::StandardMaterial;

/// The meshes and materials units are drawn with.
#[derive(Resource, Debug)]
pub(crate) struct Palette {
    pub(crate) projectile: Handle<Mesh>,
    pub(crate) own: Handle<StandardMaterial>,
    pub(crate) shot: Handle<StandardMaterial>,
    /// By the place of a team's or a player's color in the match's.
    pub(crate) worn: Vec<Handle<StandardMaterial>>,
    pub(crate) dead: Handle<StandardMaterial>,
}
