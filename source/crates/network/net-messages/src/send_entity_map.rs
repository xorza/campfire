use bevy_derive::Deref;
use bevy_ecs::entity::Entity;
use bevy_ecs::entity::hash_map::EntityHashMap;

#[derive(Default, Debug, Deref)]
pub struct SendEntityMap(pub(crate) EntityHashMap<Entity>);
