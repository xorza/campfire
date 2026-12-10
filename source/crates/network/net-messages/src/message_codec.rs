use std::any::Any;

use bevy_ecs::entity::MapEntities;
use campfire_codec::{Binary, Sink};
use campfire_net_bytes::Reader;
use campfire_net_bytes::WriteInteger;
use campfire_net_bytes::Writer;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::message_error::MessageError;
use crate::receive_map_view::ReceiveMapView;
use crate::send_map_view::SendMapView;

/// How a type is written and read: each of its two fns takes the entity view of the link's side,
/// which a type that names no entity leaves unread.
pub(crate) struct MessageCodec<M> {
    pub(crate) write: fn(&M, &mut Writer, &SendMapView<'_>),
    pub(crate) read: fn(&mut Reader, &ReceiveMapView<'_, '_, '_>) -> Result<M, MessageError>,
}

// A derive would bound `M`, which only appears in fn pointer types.
impl<M> core::fmt::Debug for MessageCodec<M> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("MessageCodec").finish_non_exhaustive()
    }
}

impl<M: Serialize + DeserializeOwned> MessageCodec<M> {
    /// The codec of a type that names no entity.
    pub(crate) const PLAIN: Self = Self {
        write: |message, writer, _| write(message, writer),
        read: |reader, _| read(reader),
    };
}

impl<M: Serialize + DeserializeOwned + MapEntities + Clone> MessageCodec<M> {
    /// The codec of a type that maps the entities it names through the link's view.
    pub(crate) const MAPPED: Self = Self {
        write: |message, writer, view| {
            // A view that writes each entity as it is maps nothing, so the message is not
            // cloned.
            if matches!(view, SendMapView::AsIs) {
                return write(message, writer);
            }
            let mut message = message.clone();
            // The view only reads, so the type's mapping runs with no exclusive hold of a map.
            let mut view = *view;
            message.map_entities(&mut view);
            write(&message, writer);
        },
        read: |reader, view| {
            let mut message: M = read(reader)?;
            let mut view = *view;
            message.map_entities(&mut view);
            Ok(message)
        },
    };
}

/// The codec of one type, erased so that a registry holds those of every type.
#[derive(Debug)]
pub(crate) struct ErasedCodec {
    /// The `MessageCodec` of the type.
    codec: Box<dyn Any + Send + Sync>,
    /// Whether the codec maps the entities the type names.
    pub(crate) maps_entities: bool,
}

impl ErasedCodec {
    /// The codec of `M`, which names no entity.
    pub(crate) fn plain<M: Serialize + DeserializeOwned + 'static>() -> Self {
        Self {
            codec: Box::new(MessageCodec::<M>::PLAIN),
            maps_entities: false,
        }
    }

    /// The codec of `M`, which maps the entities it names.
    pub(crate) fn mapped<M: Serialize + DeserializeOwned + MapEntities + Clone + 'static>() -> Self
    {
        Self {
            codec: Box::new(MessageCodec::<M>::MAPPED),
            maps_entities: true,
        }
    }

    /// The codec of `M`, whose these must be.
    fn typed<M: 'static>(&self) -> &MessageCodec<M> {
        self.codec
            .downcast_ref()
            .expect("a message's codec is used as its own type's")
    }

    /// Writes `message` into `writer`, its entities as `view` gives them.
    pub(crate) fn write<M: 'static>(
        &self,
        message: &M,
        writer: &mut Writer,
        view: &SendMapView<'_>,
    ) {
        (self.typed::<M>().write)(message, writer, view);
    }

    /// Reads a value from `reader`, its entities as `view` gives them.
    pub(crate) fn read<M: 'static>(
        &self,
        reader: &mut Reader,
        view: &ReceiveMapView<'_, '_, '_>,
    ) -> Result<M, MessageError> {
        (self.typed::<M>().read)(reader, view)
    }
}

/// The writer as `codec`'s sink, which the orphan rule keeps from `Writer` itself.
#[derive(Debug)]
struct WriterSink<'a>(&'a mut Writer);

impl Sink for WriterSink<'_> {
    fn put(&mut self, bytes: &[u8]) {
        self.0.write_bytes(bytes);
    }
}

/// A value's encode in `codec`'s binary encoding, the one every message and component takes.
pub(crate) fn write<M: Serialize + ?Sized>(message: &M, writer: &mut Writer) {
    Binary::encode_to(message, &mut WriterSink(writer));
}

/// A value's decode from its one encoding in `codec`'s binary encoding; on an error, the reader
/// stays where it was.
pub(crate) fn read<M: Serialize + DeserializeOwned>(
    reader: &mut Reader,
) -> Result<M, MessageError> {
    let taken = Binary::take::<M>(reader.rest())?;
    let read = reader.remaining() - taken.rest.len();
    let value = taken.value;
    reader.skip(read)?;
    Ok(value)
}

#[cfg(test)]
mod tests {
    use campfire_net_bytes::{Reader, Writer};

    use crate::message_codec;
    use crate::message_error::MessageError;

    #[test]
    fn values_encode_through_codec_and_decode_only_from_their_one_encoding() {
        // "ab", then 300, the varint 0xAC 0x02, as a packet carries two messages one after
        // another.
        let mut writer = Writer::with_capacity(8);
        message_codec::write("ab", &mut writer);
        message_codec::write(&300_u32, &mut writer);
        let written = writer.take_written();
        assert_eq!(&*written, [2, b'a', b'b', 0xAC, 0x02]);
        let mut reader = Reader::from(written);
        assert_eq!(message_codec::read::<String>(&mut reader).unwrap(), "ab");
        assert_eq!(reader.remaining(), 2);
        assert_eq!(message_codec::read::<u32>(&mut reader).unwrap(), 300);
        assert_eq!(reader.remaining(), 0);
        // 0 over-long, 0x80 0x00, is no value's one encoding: refused, and the reader stays.
        let mut reader = Reader::from(vec![0x80, 0x00]);
        assert!(matches!(
            message_codec::read::<u32>(&mut reader),
            Err(MessageError::Binary(_))
        ));
        assert_eq!(reader.remaining(), 2);
    }
}
