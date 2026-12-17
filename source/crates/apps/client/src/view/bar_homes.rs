use bevy::ecs::entity::Entity;
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::SystemSet;

/// The windows of the laid bar the HUD's parts move into, the texts' the entities of their lines,
/// and the power bar's size in its layout's pixels; inserted once, in `BarSystems`, so a part moves
/// in as it is added.
#[derive(Resource, Debug)]
pub(crate) struct BarHomes {
    pub(crate) panel: Entity,
    pub(crate) places: Vec<Entity>,
    pub(crate) queue: Vec<Entity>,
    pub(crate) site: Entity,
    pub(crate) site_text: Entity,
    pub(crate) site_cancel: Entity,
    pub(crate) funds: Entity,
    pub(crate) minimap: Entity,
    pub(crate) power_bar: Entity,
    pub(crate) power_bar_size: [f32; 2],
    pub(crate) idle_workers: Entity,
    pub(crate) perks: Entity,
    pub(crate) beacon: Entity,
    pub(crate) diplomacy: Entity,
}

/// The systems that lay the bar and insert its homes, which the parts that move into it run after.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct BarSystems;
