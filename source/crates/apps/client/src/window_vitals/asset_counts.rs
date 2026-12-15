use bevy::animation::AnimationClip;
use bevy::asset::{Asset, Assets};
use bevy::audio::AudioSource;
use bevy::ecs::system::{Res, SystemParam};
use bevy::image::Image;
use bevy::mesh::Mesh;
use bevy::pbr::StandardMaterial;
use bevy::world_serialization::WorldAsset;
use serde::{Deserialize, Serialize};

/// The window's assets alive, by type, as a handle never dropped grows them where the heap may
/// not show it (02-engine-core.md, What lives in each world).
#[derive(SystemParam)]
pub(crate) struct LiveAssets<'w> {
    meshes: Option<Res<'w, Assets<Mesh>>>,
    materials: Option<Res<'w, Assets<StandardMaterial>>>,
    images: Option<Res<'w, Assets<Image>>>,
    models: Option<Res<'w, Assets<WorldAsset>>>,
    clips: Option<Res<'w, Assets<AnimationClip>>>,
    sounds: Option<Res<'w, Assets<AudioSource>>>,
}

/// The count of each type's assets alive.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssetCounts {
    pub meshes: u64,
    pub materials: u64,
    pub images: u64,
    pub models: u64,
    pub clips: u64,
    pub sounds: u64,
}

impl LiveAssets<'_> {
    pub(crate) fn counts(&self) -> AssetCounts {
        AssetCounts {
            meshes: Self::count(self.meshes.as_deref()),
            materials: Self::count(self.materials.as_deref()),
            images: Self::count(self.images.as_deref()),
            models: Self::count(self.models.as_deref()),
            clips: Self::count(self.clips.as_deref()),
            sounds: Self::count(self.sounds.as_deref()),
        }
    }

    /// The assets alive of a type's store, none of a type the app does not hold.
    fn count<A: Asset>(assets: Option<&Assets<A>>) -> u64 {
        assets.map_or(0, |assets| {
            u64::try_from(assets.len()).expect("a count fits 64 bits")
        })
    }
}
