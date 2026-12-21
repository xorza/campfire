use bevy_ecs::entity::Entity;
use bevy_ecs::query::With;
use bevy_ecs::system::{Local, Query, Res, ResMut};
use bevy_ecs::world::World;
use campfire_console::{ConsoleAnswer, ConsoleRefusal, Reply, Request};
use campfire_host::{ConsoleStdio, Hosting, MatchConsole, VitalsSampler};
use campfire_net_connection::ClientOf;
use campfire_net_messages::{MessageReceiver, MessageSender};

use crate::net_protocol::MatchChannel;
use crate::sim_server::server_session::ServerSession;
use crate::sim_server::server_vitals::ServerVitals;

/// The transports of a server's console: a dedicated server's standard streams, and a local
/// server's link to its client, whose console forwards its requests (02-engine-core.md, A game's
/// console is its standard streams).
#[derive(Debug)]
pub(crate) struct ServerConsole;

impl ServerConsole {
    /// Queues the requests the standard input brought.
    pub(crate) fn take_stdio(
        (mut stdio, console): (ResMut<'_, ConsoleStdio>, Res<'_, MatchConsole>),
        mut taken: Local<'_, Vec<Request>>,
    ) {
        stdio.take(&mut taken);
        console.push(taken.drain(..));
    }

    /// Writes the console's replies to the standard output.
    pub(crate) fn send_stdio(
        (mut stdio, console): (ResMut<'_, ConsoleStdio>, Res<'_, MatchConsole>),
        mut replies: Local<'_, Vec<Reply>>,
    ) {
        console.take_replies(&mut replies);
        for reply in replies.drain(..) {
            stdio.send(reply);
        }
    }

    /// Queues the requests a local server's client forwarded.
    pub(crate) fn take_links(
        console: Res<'_, MatchConsole>,
        mut links: Query<'_, '_, &mut MessageReceiver<Request>>,
    ) {
        for mut receiver in &mut links {
            console.push(receiver.receive());
        }
    }

    /// Answers the queued requests between the ticks, as `MatchConsole::answer` does, of the
    /// session in its phase.
    pub(crate) fn answer(world: &World) {
        let sampler = world.resource::<VitalsSampler<ServerVitals>>();
        MatchConsole::answer(world, world.resource::<ServerSession>().phase(), &|ask| {
            sampler.table(ask)
        });
    }

    /// Sends the console's replies to a local server's client, the one link it holds.
    pub(crate) fn send_links(
        console: Res<'_, MatchConsole>,
        links: Query<'_, '_, Entity, With<ClientOf>>,
        mut sender: MessageSender<'_, '_>,
        mut replies: Local<'_, Vec<Reply>>,
    ) {
        console.take_replies(&mut replies);
        for reply in replies.drain(..) {
            sender.send::<_, MatchChannel>(&reply, links.iter());
        }
    }

    /// Refuses each request a link brought to a server that is no client's local one, as it
    /// refuses a journal's command, so a remote peer's requests reach no console and no log.
    pub(crate) fn refuse_links(
        mut links: Query<'_, '_, (Entity, &mut MessageReceiver<Request>)>,
        mut sender: MessageSender<'_, '_>,
    ) {
        for (link, mut receiver) in &mut links {
            for request in receiver.receive() {
                let refusal = Reply {
                    id: request.id,
                    tick: None,
                    answer: ConsoleAnswer::Refused(ConsoleRefusal::NotLocal),
                };
                sender.send::<_, MatchChannel>(&refusal, [link]);
            }
        }
    }

    /// Whether the server is a client's local one, which takes its client's console.
    pub(crate) fn is_local(hosting: Res<'_, Hosting>) -> bool {
        *hosting == Hosting::Local
    }
}

#[cfg(test)]
mod tests {
    use bevy_app::App;
    use bevy_ecs::system::RunSystemOnce;
    use campfire_console::{ConsoleAsk, RequestId};
    use campfire_net_connection::{Connected, RemoteId};
    use campfire_net_core::PeerId;
    use campfire_net_messages::{MessagePlugin, MessageRegistry};
    use campfire_net_transport::{Transport, TransportPlugin};

    use super::*;
    use crate::net_protocol::NetProtocolPlugin;

    #[test]
    fn a_server_no_client_hosts_refuses_each_linked_request() {
        // Two requests on one link take two refusals to that link, and leave none unread.
        let mut app = App::new();
        app.add_plugins((TransportPlugin, MessagePlugin));
        NetProtocolPlugin::register_messages(&mut app);
        let world = app.world_mut();
        let link = world
            .spawn((
                ClientOf,
                Transport::default(),
                RemoteId(PeerId::Entity(1)),
                Connected,
            ))
            .id();
        let mut receiver = world.get_mut::<MessageReceiver<Request>>(link).unwrap();
        for id in [1, 2] {
            receiver.bridge_push::<MatchChannel>(Request {
                id: RequestId(id),
                ask: ConsoleAsk::Status,
            });
        }
        world.run_system_once(ServerConsole::refuse_links).unwrap();
        let link = world.entity(link);
        assert!(link.get::<MessageReceiver<Request>>().unwrap().is_empty());
        let transport = link.get::<Transport>().unwrap();
        let refused = world.resource::<MessageRegistry>();
        assert_eq!(refused.staged::<Reply>(transport), 2);
    }
}
