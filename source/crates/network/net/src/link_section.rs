use campfire_net_channels::ChannelsSection;
use campfire_net_packets::PacketSessionSection;
use serde::{Deserialize, Serialize};

/// A link in a window: its packet session, and its channels when it holds a transport.
#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkSection {
    pub session: PacketSessionSection,
    pub channels: Option<ChannelsSection>,
}

/// Field by field, so the ring's slot a sample is cloned into keeps its buffers.
impl Clone for LinkSection {
    fn clone(&self) -> Self {
        Self {
            session: self.session,
            channels: self.channels.clone(),
        }
    }

    fn clone_from(&mut self, source: &Self) {
        self.session = source.session;
        self.channels.clone_from(&source.channels);
    }
}
