use bevy_app::App;
use bevy_ecs::event::Event;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::event_registration::EventRegistration;
use crate::message_codec::ErasedCodec;
use crate::message_registry::{MessageDelivery, MessageRegistry};
use crate::remote_event::receive_event_typed;

pub trait AppEventExt {
    /// Registers the event `M`, which a link triggers as a `RemoteEvent<M>` as it arrives.
    fn register_event<M: Event + Serialize + DeserializeOwned>(
        &mut self,
    ) -> EventRegistration<'_, M>;
}

impl AppEventExt for App {
    fn register_event<M: Event + Serialize + DeserializeOwned>(
        &mut self,
    ) -> EventRegistration<'_, M> {
        self.init_resource::<MessageRegistry>();
        let delivery = MessageDelivery::Triggered {
            receive: receive_event_typed::<M>,
        };
        let mut registry = self.world_mut().resource_mut::<MessageRegistry>();
        registry.register::<M>(delivery, ErasedCodec::plain::<M>());
        EventRegistration {
            app: self,
            _marker: core::marker::PhantomData,
        }
    }
}
