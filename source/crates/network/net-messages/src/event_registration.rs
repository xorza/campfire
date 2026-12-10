use bevy_app::App;
use bevy_ecs::{entity::MapEntities, event::Event};
use campfire_net_core::LinkDirections;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::message_codec::ErasedCodec;
use crate::message_registry::MessageRegistry;

#[derive(Debug)]
pub struct EventRegistration<'a, M> {
    pub app: &'a mut App,
    pub(crate) _marker: core::marker::PhantomData<M>,
}

impl<M: Event> EventRegistration<'_, M> {
    /// Says that the event names entities, which a client maps between the server's world and
    /// its own as it writes and reads them.
    pub fn add_map_entities(&mut self) -> &mut Self
    where
        M: Serialize + DeserializeOwned + Clone + MapEntities,
    {
        let mut registry = self.app.world_mut().resource_mut::<MessageRegistry>();
        registry.map_entities::<M>(ErasedCodec::mapped::<M>());
        self
    }

    /// Widens the directions the event travels in.
    pub fn add_direction(&mut self, directions: impl Into<LinkDirections>) -> &mut Self {
        MessageRegistry::add_directions::<M>(self.app, directions.into());
        self
    }
}
