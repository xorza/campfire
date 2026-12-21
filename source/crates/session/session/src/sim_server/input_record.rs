use bevy_ecs::entity::Entity;
use bevy_ecs::system::{Commands, Local, Query, ResMut};
use campfire_common::{PlayerSlot, Tick};
use campfire_host::{
    InputLogged, InputMessage, InputMessageRefused, InputMessageUnfit, ServerFrame,
};
use campfire_log::LogEvent;
use campfire_net_connection::Disconnect;
use campfire_net_messages::MessageReceiver;
use campfire_protocol::{Controller, InputError, PlayerPacket};
use campfire_runner::Session;

use crate::close_code::CloseCode;
use crate::sim_server::ack_sender::AckSender;
use crate::sim_server::input_vitals::InputVitals;
use crate::sim_server::seat::Seat;
use crate::sim_server::server_session::ServerSession;

/// The players' packets of a frame, which the server logs before its ticks.
#[derive(Debug)]
pub(super) struct InputRecord;

impl InputRecord {
    /// Logs each packet received in this frame, before the next tick runs, and tells its player where
    /// each of its inputs takes effect. A refused packet ends its link, which holds its seat no more
    /// once it ends: a client that follows the rules sends none, and its chain no longer matches the
    /// log's. The links go in the order of their player slots, as the log's order of one frame's
    /// inputs must not follow the query's. Each input's slack and lateness join the server's
    /// vitals.
    pub(super) fn record(
        mut commands: Commands<'_, '_>,
        mut links: Query<'_, '_, (Entity, &Seat, &mut MessageReceiver<InputMessage>)>,
        mut acks: AckSender<'_, '_>,
        (mut session, mut server): (ResMut<'_, Session>, ResMut<'_, ServerSession>),
        mut applied: Local<'_, Vec<Tick>>,
        mut order: Local<'_, Vec<(PlayerSlot, Entity)>>,
        mut vitals: ResMut<'_, InputVitals>,
    ) {
        let tick = session.log().next_tick();
        server.live_mut().start_frame(tick);
        ServerFrame { tick }.log();
        order.extend(
            links
                .iter()
                .filter_map(|(entity, seat, _)| Some((seat.player_slot()?, entity))),
        );
        order.sort_unstable();
        for (player_slot, entity) in order.drain(..) {
            let (.., mut receiver) = links.get_mut(entity).expect("a link the query just gave");
            let mut refused = false;
            for message in receiver.receive() {
                if refused {
                    continue;
                }
                let next_tick = session.log().next_tick();
                let Some(inputs) = message.inputs() else {
                    InputMessageUnfit { player_slot }.log();
                    refused = true;
                    continue;
                };
                let packet = PlayerPacket {
                    player_slot,
                    inputs: inputs.clone(),
                    signature: message.signature(),
                };
                if let Err(error) = session.record(packet, &mut applied) {
                    InputMessageRefused {
                        player_slot,
                        next_tick,
                        error,
                    }
                    .log();
                    // A full log is not the client's doing: the session ends at the next boundary.
                    refused = error != InputError::LogFull;
                    continue;
                }
                let Some(Controller::Player { chain, .. }) = session.log().controller(player_slot)
                else {
                    unreachable!("a packet the log took is of a player slot a player controls");
                };
                let first_seq = chain
                    .next_seq()
                    .back(u64::try_from(applied.len()).expect("a count fits"))
                    .expect("the chain holds the packet's inputs");
                acks.send(entity, first_seq, &applied);
                for (((stamp, _), &tick), after) in inputs.zip(applied.iter()).zip(0..) {
                    vitals.logged(stamp, tick, next_tick);
                    InputLogged {
                        player_slot,
                        seq: first_seq.plus(after),
                        stamp,
                        tick,
                        next_tick,
                    }
                    .log();
                }
            }
            if refused {
                commands.trigger(Disconnect {
                    entity,
                    reason: CloseCode::InputRefused.app(),
                });
            }
        }
    }
}
