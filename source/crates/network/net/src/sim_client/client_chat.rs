use bevy_ecs::entity::Entity;
use bevy_ecs::query::With;
use bevy_ecs::resource::Resource;
use bevy_ecs::system::{Res, ResMut, Single};
use campfire_host::{ChatHeard, ChatSay, JoinState};
use campfire_net_connection::Client;
use campfire_net_messages::{MessageReceiver, MessageSender};

use crate::net_protocol::JoinChannel;

/// A client's chat (08-sessions.md, Chat): the lines its player says, which go to its server
/// while it plays a player slot, each dropped otherwise, and the lines its server passes on,
/// which its app takes each frame, the newest `MOST_HEARD` kept of those it leaves.
#[derive(Resource, Debug, Default)]
pub struct ClientChat {
    said: Vec<ChatSay>,
    heard: Vec<ChatHeard>,
}

impl ClientChat {
    /// The most lines heard kept for the app: more than a frame brings.
    const MOST_HEARD: usize = 64;

    /// Says `line`, which the next frame sends.
    pub fn say(&mut self, line: ChatSay) {
        self.said.push(line);
    }

    /// Moves the lines heard since the last take into `heard`, in their order.
    pub fn take_heard(&mut self, heard: &mut Vec<ChatHeard>) {
        heard.append(&mut self.heard);
    }

    /// Sends the lines said, while the client plays a player slot.
    pub(crate) fn send(
        mut chat: ResMut<'_, Self>,
        state: Res<'_, JoinState>,
        client: Single<'_, '_, Entity, With<Client>>,
        mut sender: MessageSender<'_, '_>,
    ) {
        let plays = state.player_slot().is_some();
        for line in chat.said.drain(..) {
            if plays {
                sender.send::<_, JoinChannel>(&line, [*client]);
            }
        }
    }

    /// Takes the lines the server passed on.
    pub(crate) fn receive(
        mut chat: ResMut<'_, Self>,
        mut receiver: Single<'_, '_, &mut MessageReceiver<ChatHeard>, With<Client>>,
    ) {
        chat.hear(receiver.receive());
    }

    /// Keeps `lines`, after those kept, the newest `MOST_HEARD` of them all.
    fn hear(&mut self, lines: impl IntoIterator<Item = ChatHeard>) {
        self.heard.extend(lines);
        let past = self.heard.len().saturating_sub(Self::MOST_HEARD);
        self.heard.drain(..past);
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use campfire_host::{ChatHeard, ChatSay};

    use crate::sim_client::client_chat::ClientChat;

    impl ClientChat {
        /// Keeps `line`, as the server passed it on.
        pub fn hear_line(&mut self, line: ChatHeard) {
            self.hear([line]);
        }

        /// Moves the lines said and not yet sent into `said`, in their order.
        pub fn take_said(&mut self, said: &mut Vec<ChatSay>) {
            said.append(&mut self.said);
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy_ecs::system::RunSystemOnce;
    use bevy_ecs::world::World;
    use campfire_common::PlayerSlot;
    use campfire_protocol::ChatText;

    use super::*;
    use crate::net_protocol::MatchChannel;

    #[test]
    fn the_client_keeps_the_newest_64_lines_its_app_leaves() {
        // 70 lines in one frame: the app takes the newest 64, the 7th to the 70th, in order.
        let mut world = World::new();
        world.init_resource::<ClientChat>();
        let mut receiver = MessageReceiver::<ChatHeard>::default();
        for n in 1..=70 {
            receiver.bridge_push::<MatchChannel>(ChatHeard {
                from: PlayerSlot::new(0),
                text: ChatText::new(&n.to_string()).unwrap(),
            });
        }
        world.spawn((Client, receiver));
        world.run_system_once(ClientChat::receive).unwrap();
        let mut heard = Vec::new();
        world.resource_mut::<ClientChat>().take_heard(&mut heard);
        let texts: Vec<&str> = heard.iter().map(|line| line.text.as_str()).collect();
        let newest: Vec<String> = (7..=70).map(|n: u32| n.to_string()).collect();
        assert_eq!(texts, newest);
        world.resource_mut::<ClientChat>().take_heard(&mut heard);
        assert_eq!(heard.len(), 64);
    }
}
