use bevy_app::App;
use bevy_ecs::component::{Component, RequiredComponentsError};
use bevy_ecs::entity::MapEntities;
use campfire_common::ErrorReport;
use campfire_net_connection::Client;
use campfire_net_connection::ClientOf;
use campfire_net_connection::LinkSide;
use campfire_net_core::LinkDirections;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::message::Message;
use crate::message_codec::ErasedCodec;
use crate::message_receiver::MessageReceiver;
use crate::message_registry::MessageRegistry;

#[derive(Debug)]
pub struct MessageRegistration<'a, M> {
    pub app: &'a mut App,
    pub(crate) _marker: core::marker::PhantomData<M>,
}

impl<M: Message> MessageRegistration<'_, M> {
    /// Says that the message names entities, which a client maps between the server's world and
    /// its own as it writes and reads them.
    pub fn add_map_entities(&mut self) -> &mut Self
    where
        M: Serialize + DeserializeOwned + Clone + MapEntities,
    {
        let mut registry = self.app.world_mut().resource_mut::<MessageRegistry>();
        registry.map_entities::<M>(ErasedCodec::mapped::<M>());
        self
    }

    /// Widens the directions the message travels in, and gives each link of a side that receives
    /// it in `directions` its receiver, which comes with the link.
    pub fn add_direction(&mut self, directions: impl Into<LinkDirections>) -> &mut Self {
        let directions = directions.into();
        MessageRegistry::add_directions::<M>(self.app, directions);
        receive_on::<MessageReceiver<M>>(self.app, directions);
        self
    }
}

/// Makes `R` a required component of each link of a side that receives what travels in
/// `directions`: a client receives what its server's side sends, and a server's link what its
/// client's sends.
fn receive_on<R: Component + Default>(app: &mut App, directions: LinkDirections) {
    if directions.contains(ClientOf::SENDS) {
        require::<Client, R>(app);
    }
    if directions.contains(Client::SENDS) {
        require::<ClientOf, R>(app);
    }
}

/// Makes `R` a required component of each link of the side `S`, which a direction declared
/// twice leaves as it is.
///
/// # Panics
///
/// When a link of the side exists, as it would hold no `R` for what its peer sends.
fn require<S: LinkSide, R: Component + Default>(app: &mut App) {
    match app.try_register_required_components::<S, R>() {
        Ok(()) | Err(RequiredComponentsError::DuplicateRegistration(..)) => {}
        Err(error) => panic!(
            "{} declares its direction before a link of its side exists: {}",
            core::any::type_name::<R>(),
            ErrorReport::of(&error)
        ),
    }
}
