use core::any::TypeId;

use bevy_ecs::resource::Resource;
use bevy_reflect::TypePath;
use campfire_common::HashDomain;
use campfire_net_channels::Channel;
use campfire_net_channels::ChannelReader;
use campfire_net_channels::ChannelSetup;
use campfire_net_channels::ChannelTypeId;
use campfire_net_channels::Channels;
use campfire_net_core::LinkDirection;
use campfire_net_core::LinkDirections;
use campfire_net_core::NetId;
use campfire_net_core::RegistrySeal;
use campfire_net_core::TypeMapper;
use campfire_net_core::{RegistryHash, RegistryHasher};

use crate::protocol_channel::ProtocolChannel;

/// The tag of the channel registry's hash.
const HASH_DOMAIN: HashDomain<RegistryHash> = HashDomain::new("campfire/channel-registry/v2");

/// The registered [`Channels`](Channel): the setup, type_id and net id of each.
///
/// ### Adding channels
///
/// You can add a new channel to the registry by calling the
/// [`register_channel`](ChannelRegistry::register_channel) method.
///
///
#[derive(Resource, Debug, TypePath)]
pub struct ChannelRegistry {
    channels: TypeMapper<ChannelTypeId, RegisteredChannel>,
    seal: RegistrySeal,
}

/// A registered channel: its setup, the directions it travels in, the links that get its receiver,
/// and the layer that reads it.
#[derive(Clone, Copy, Debug)]
struct RegisteredChannel {
    setup: ChannelSetup,
    directions: LinkDirections,
    gate: ChannelGate,
    reader: ChannelReader,
}

/// Which links of a channel's receiving side get its receiver (11-net-stack/transport.md, A
/// channel opens to a link the app admits).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ChannelGate {
    /// Every link, as its transport comes.
    #[default]
    Open,
    /// A link once it holds the component of this type.
    After(TypeId),
}

/// A registered channel, as a link opens it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct OpenedChannel {
    pub(crate) id: NetId,
    pub(crate) type_id: ChannelTypeId,
    pub(crate) name: &'static str,
    pub(crate) setup: ChannelSetup,
    pub(crate) reader: ChannelReader,
    pub(crate) directions: LinkDirections,
    pub(crate) gate: ChannelGate,
}

/// The registry of the protocol check's channel alone, at the first id, whichever layer
/// registers a channel first (11-net-stack/transport.md, The protocol check goes first on a
/// reserved channel).
impl Default for ChannelRegistry {
    fn default() -> Self {
        let mut registry = Self {
            channels: TypeMapper::default(),
            seal: RegistrySeal::default(),
        };
        let id = registry.register_channel::<ProtocolChannel>(ProtocolChannel::setup());
        debug_assert_eq!(id, ProtocolChannel::ID, "the check's channel is the first");
        registry.add_direction::<ProtocolChannel>(LinkDirections::BOTH, ChannelGate::Open);
        registry.read_by_owner::<ProtocolChannel>();
        registry
    }
}

impl ChannelRegistry {
    /// Its name, in its seal's messages and in the protocol check, where it names its hash.
    pub(crate) const NAME: &'static str = "channel registry";

    /// The most [`Self::held_max`] may be: the receive budget and the partials of five ordered
    /// channels of the default largest message, of which a link receives three today.
    pub(crate) const HELD_MAX: usize = 4 * 1024 * 1024;

    /// Registers the channel `C` with its setup, and returns its net id; a channel registered
    /// before keeps its first setup.
    pub fn register_channel<C: Channel>(&mut self, setup: ChannelSetup) -> NetId {
        self.open();
        if let Some(net_id) = self.channels.id::<C>() {
            return net_id;
        }
        self.channels.add::<C>(RegisteredChannel {
            setup,
            directions: LinkDirections::default(),
            gate: ChannelGate::default(),
            reader: ChannelReader::default(),
        })
    }

    /// The channel `C`, registered before it is configured.
    fn channel_mut<C: Channel>(&mut self) -> &mut RegisteredChannel {
        let net_id = self.channels.id::<C>();
        let net_id = net_id.expect("a channel is registered before it is configured");
        &mut self.channels.get_mut(net_id).value
    }

    /// Widens the directions `C` travels in, its receiver behind `gate`: one gate for every
    /// direction of a channel.
    pub(crate) fn add_direction<C: Channel>(
        &mut self,
        directions: LinkDirections,
        gate: ChannelGate,
    ) {
        self.open();
        let channel = self.channel_mut::<C>();
        assert!(
            channel.directions.is_empty() || channel.gate == gate,
            "channel {} opens behind two gates",
            core::any::type_name::<C>()
        );
        channel.directions = channel.directions.union(directions);
        channel.gate = gate;
    }

    /// Whether a channel opens behind `gate`.
    pub(crate) fn gates(&self, gate: ChannelGate) -> bool {
        self.registered()
            .any(|channel| !channel.directions.is_empty() && channel.gate == gate)
    }

    /// Each channel that travels in a direction, as a link opens it.
    pub(crate) fn channels(&self) -> impl Iterator<Item = OpenedChannel> + '_ {
        let traveling = self
            .channels
            .iter()
            .filter(|(_, channel)| !channel.value.directions.is_empty());
        traveling.map(|(id, registered)| {
            let channel = registered.value;
            OpenedChannel {
                id,
                type_id: registered.type_id,
                name: registered.name,
                setup: channel.setup,
                reader: channel.reader,
                directions: channel.directions,
                gate: channel.gate,
            }
        })
    }

    /// Each registered channel, in the order of its id.
    fn registered(&self) -> impl Iterator<Item = &RegisteredChannel> {
        self.channels.iter().map(|(_, channel)| &channel.value)
    }

    /// Makes the layer that registered `C` its reader.
    pub(crate) fn read_by_owner<C: Channel>(&mut self) {
        self.open();
        self.channel_mut::<C>().reader = ChannelReader::Owner;
    }

    fn open(&self) {
        self.seal.assert_open(Self::NAME);
    }

    /// The most a peer can make one link hold for messages its channels can not deliver yet:
    /// the receive budget, and past it the partial of the message each ordered channel the link
    /// receives on delivers next, on the side that receives the more of them
    /// (11-net-stack/transport.md, A link holds its budget and one partial for each ordered
    /// channel at most).
    pub fn held_max(&self) -> usize {
        let past_budget = |direction| {
            self.registered()
                .filter(|channel| channel.directions.contains(direction))
                .map(|channel| channel.setup.held_past_budget())
                .sum::<usize>()
        };
        Channels::RECEIVE_BUDGET
            + past_budget(LinkDirection::ClientToServer)
                .max(past_budget(LinkDirection::ServerToClient))
    }

    /// Seals the registry, as `TransportPlugin::finish` does, once each channel's bounds and the
    /// links' hold. Its hash holds each channel's type, what the wire depends on of its setup,
    /// its directions and whether a gate holds its receiver back, which a peer that sends at once
    /// must know, in the order of its id.
    pub(crate) fn seal(&mut self) {
        let mut hasher = RegistryHasher::new(HASH_DOMAIN);
        for (_, registered) in self.channels.iter() {
            let channel = &registered.value;
            channel.setup.assert_bounds();
            hasher.name(registered.name);
            channel.setup.hash_into(&mut hasher);
            hasher.write(&[
                u8::from(channel.directions),
                u8::from(channel.gate != ChannelGate::Open),
            ]);
        }
        let held_max = self.held_max();
        assert!(
            held_max <= Self::HELD_MAX,
            "a peer could make a link hold {held_max} bytes, past {}",
            Self::HELD_MAX
        );
        self.seal.seal(Self::NAME, hasher.finish());
    }

    /// The hash peers compare, once the registry is sealed.
    pub const fn hash(&self) -> Option<RegistryHash> {
        self.seal.hash()
    }

    /// The net id of the channel `type_id`, if it is registered.
    pub fn net_id(&self, type_id: ChannelTypeId) -> Option<NetId> {
        self.channels.id_of(&type_id)
    }

    /// The setup of the channel `net_id`, if it is registered.
    pub fn setup(&self, net_id: NetId) -> Option<&ChannelSetup> {
        self.channels
            .find(net_id)
            .map(|channel| &channel.value.setup)
    }

    /// The type_id of the channel `net_id`, if it is registered.
    pub fn type_id(&self, net_id: NetId) -> Option<ChannelTypeId> {
        self.channels.find(net_id).map(|channel| channel.type_id)
    }

    /// The type name of the channel `net_id`, one of the registry's.
    pub fn name(&self, net_id: NetId) -> &'static str {
        self.channels.get(net_id).name
    }
}

#[cfg(test)]
mod tests;
