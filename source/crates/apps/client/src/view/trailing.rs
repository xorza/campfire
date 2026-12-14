use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::query::With;
use bevy::ecs::system::{Commands, Query};

use crate::view::glide::{FrameClocks, Glide};

/// On the drawing of a received unit that left the client while it had still to glide to the
/// unit's last state, as the interpolation timeline shows the past: it glides on, and goes once
/// it stands there (02-engine-core.md, A received unit is drawn on the interpolation timeline).
#[derive(Component, Debug)]
pub(crate) struct Trailing;

impl Trailing {
    /// Takes down each trailing drawing that reached its unit's last state.
    pub(crate) fn end(
        clocks: FrameClocks<'_>,
        trails: Query<'_, '_, (Entity, &Glide), With<Self>>,
        mut commands: Commands<'_, '_>,
    ) {
        let clock = clocks.get();
        for (root, glide) in &trails {
            if !glide.ends_after(clock) {
                commands.entity(root).despawn();
            }
        }
    }
}
