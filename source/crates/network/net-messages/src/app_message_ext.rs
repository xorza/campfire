use bevy_app::App;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::message::Message;
use crate::message_codec::ErasedCodec;
use crate::message_receiver::MessageReceiver;
use crate::message_registration::MessageRegistration;
use crate::message_registry::{MessageDelivery, MessageRegistry};

/// Add messages to the list of types that can be sent.
pub trait AppMessageExt {
    /// Registers the message type `M`, which a link of a side that receives it buffers in its
    /// `MessageReceiver<M>`, as [`MessageRegistration::add_direction`] gives it.
    fn register_message<M: Message + Serialize + DeserializeOwned>(
        &mut self,
    ) -> MessageRegistration<'_, M>;
}

impl AppMessageExt for App {
    fn register_message<M: Message + Serialize + DeserializeOwned>(
        &mut self,
    ) -> MessageRegistration<'_, M> {
        self.init_resource::<MessageRegistry>();
        let receiver = self.world_mut().register_component::<MessageReceiver<M>>();
        let delivery = MessageDelivery::Buffered {
            receiver,
            receive: MessageReceiver::<M>::receive_message_typed,
            clear: MessageReceiver::<M>::clear_typed,
        };
        let mut registry = self.world_mut().resource_mut::<MessageRegistry>();
        registry.register::<M>(delivery, ErasedCodec::plain::<M>());
        MessageRegistration {
            app: self,
            _marker: core::marker::PhantomData,
        }
    }
}
