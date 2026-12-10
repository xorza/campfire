use std::collections::VecDeque;

use bevy_ecs::entity::Entity;
use bevy_ecs::query::With;
use bevy_ecs::resource::Resource;
use bevy_ecs::system::{Local, Query, Res, ResMut, Single, SystemParam};
use campfire_bots::{BotOrder, BotScript, BotUnits, ClientBotView, OrderScratch, ScriptedInput};
use campfire_capabilities::{Order, OrderPayloads};
use campfire_common::Tick;
use campfire_host::{
    BotOrderUnsent, InputAck, InputMessage, JoinState, KnownCommanded, OrdersSent, PlayerSigner,
    SentInputs,
};
use campfire_log::LogEvent;
use campfire_net_connection::Client;
use campfire_net_messages::{MessageReceiver, MessageSender};
use campfire_net_prediction::PredictionSetup;
use campfire_net_sync::{InputTimelineSetup, RemoteTimeline};
use campfire_net_timeline::LocalTimeline;
use campfire_protocol::InputSeq;
use campfire_sim::MatchRate;

use crate::events::orders_dropped::OrdersDropped;
use crate::net_protocol::InputChannel;

/// Orders the player gave, and mode inputs a bot script gives, sent in the next fixed tick: at
/// most `max` of them, what the client's server takes in a second, the max inputs a tick times
/// the ticks a second, while the client plays, and none while it does not, as one that watches or
/// waits to join again sends none, so an order given then is not sent minutes later. A push past
/// the most drops the oldest, which is logged once until the queue is cleared.
#[derive(Resource, Debug, Default)]
pub struct PendingOrders {
    queue: VecDeque<Pending>,
    max: usize,
    dropped: bool,
}

/// What the send of a frame's orders reads beside the orders: the clocks that stamp them, the
/// key that signs them, the client's place in its match, and the inputs it sent.
#[derive(SystemParam)]
pub(crate) struct OrderSend<'w> {
    timeline: Res<'w, LocalTimeline>,
    prediction: Res<'w, PredictionSetup>,
    timeline_config: Res<'w, InputTimelineSetup>,
    signer: Res<'w, PlayerSigner>,
    state: ResMut<'w, JoinState>,
    sent: ResMut<'w, SentInputs>,
    known: ResMut<'w, KnownCommanded>,
}

/// What the send of a frame's orders keeps between its runs: a bot's scratch and orders, and the
/// buffer an order's payloads are written in.
type SendScratch<'s> = (
    Local<'s, OrderScratch>,
    Local<'s, Vec<Order>>,
    Local<'s, OrderPayloads>,
);

/// One pending input: an order, a mode input, or a part of an order's select past the inputs one
/// tick takes, which waits for the next.
#[derive(Debug)]
enum Pending {
    Order(Order),
    Input(ScriptedInput),
    Part(Vec<u8>),
}

/// What `PendingOrders::stamp` stamps its inputs into: the tick of their stamp, the seq of the
/// first, the most inputs it may stamp, the session's max payload length, the inputs sent, what
/// their acks tell of the units the server commands, and the buffer an order's payloads are
/// written in.
#[derive(Debug)]
struct Stamping<'a> {
    stamp: Tick,
    next_seq: InputSeq,
    room: u32,
    max_len: u32,
    sent: &'a mut SentInputs,
    known: &'a mut KnownCommanded,
    payloads: &'a mut OrderPayloads,
}

impl PendingOrders {
    /// Holds `order` to be sent, while the client plays.
    pub fn push(&mut self, order: Order) {
        self.hold(Pending::Order(order));
    }

    fn push_input(&mut self, input: ScriptedInput) {
        self.hold(Pending::Input(input));
    }

    /// Holds `pending` last, the oldest dropped to make its room; nothing while it holds none.
    fn hold(&mut self, pending: Pending) {
        if self.max == 0 {
            return;
        }
        if self.queue.len() >= self.max {
            self.queue.pop_front();
            if !self.dropped {
                self.dropped = true;
                OrdersDropped { max: self.max }.log();
            }
        }
        self.queue.push_back(pending);
    }

    pub(super) fn clear(&mut self) {
        self.queue.clear();
        self.dropped = false;
    }

    /// Holds at most `max` from now on, the oldest past them dropped; none, and nothing, at 0.
    fn bound(&mut self, max: usize) {
        self.max = max;
        let past = self.queue.len().saturating_sub(max);
        self.queue.drain(..past);
        if max == 0 {
            self.dropped = false;
        }
    }

    /// Bounds the orders that wait to what the server of a client that plays takes in a second,
    /// and to none for a client that does not play.
    pub(super) fn follow(
        state: Res<'_, JoinState>,
        rate: Res<'_, MatchRate>,
        mut pending: ResMut<'_, Self>,
    ) {
        let max = state.playing().map_or(0, |playing| {
            let a_second =
                u64::from(playing.member.session.inputs.max_per_tick) * u64::from(rate.hz().get());
            usize::try_from(a_second).expect("a second's inputs fit usize")
        });
        if pending.max != max {
            pending.bound(max);
        }
    }

    /// Stamps its inputs into `stamping.sent`, in order, up to `stamping.room`:
    /// an order to the units the server is known to command with no select, any other with its
    /// select, split past one payload, whose parts past the tick's inputs wait at its front for
    /// the next (04-capabilities/control.md, A select goes with each order until its sender knows
    /// the server commands those units). Every input fits a payload, as the terms the client
    /// joined hold every input the engine makes (05-protocol-spec.md, A session's terms hold every
    /// input).
    fn stamp(&mut self, stamping: Stamping<'_>) {
        let Stamping {
            stamp,
            next_seq,
            room,
            max_len,
            sent,
            known,
            payloads,
        } = stamping;
        let first = sent.len();
        let seq = |sent: &SentInputs| {
            next_seq.plus(u64::try_from(sent.len() - first).expect("a count fits"))
        };
        let mut left = usize::try_from(room).expect("a u32 fits usize");
        let mut done = 0;
        let mut carried = Vec::new();
        while left > 0 && done < self.queue.len() {
            match &self.queue[done] {
                // An order of no units goes with no select, and leaves what the server commands.
                Pending::Order(order)
                    if order.units.get().is_empty() || known.commands(order.units.get()) =>
                {
                    let seq = seq(sent);
                    sent.push(seq, stamp, max_len, |body, out| {
                        order.write_commanded_payload(body, out);
                    });
                    left -= 1;
                }
                Pending::Order(order) => {
                    let fits = order.write_payloads(max_len, payloads);
                    assert!(
                        fits,
                        "an order fits payloads, as the joined terms hold every input"
                    );
                    let parts = payloads.iter().len();
                    for (at, part) in payloads.iter().enumerate() {
                        if at >= left {
                            carried.push(part.to_vec());
                            continue;
                        }
                        let seq = seq(sent);
                        sent.push(seq, stamp, max_len, |_, out| out.extend_from_slice(part));
                        if parts == 1 {
                            known.sent(seq, order.units.get());
                        } else {
                            known.sent_part(seq);
                        }
                    }
                    left -= parts.min(left);
                }
                Pending::Part(part) => {
                    let seq = seq(sent);
                    sent.push(seq, stamp, max_len, |_, out| out.extend_from_slice(part));
                    known.sent_part(seq);
                    left -= 1;
                }
                Pending::Input(input) => {
                    let seq = seq(sent);
                    sent.push(seq, stamp, max_len, |body, out| {
                        input.write_payload(body, out);
                    });
                    left -= 1;
                }
            }
            done += 1;
            if !carried.is_empty() {
                break;
            }
        }
        self.queue.drain(..done);
        for part in carried.into_iter().rev() {
            self.queue.push_front(Pending::Part(part));
        }
    }

    /// Adds the bot script's mode inputs due by the tick about to run, and its orders, each for the
    /// player's units it names: one for the player's own avatar once the client predicts it, as a link
    /// that came back replicates it a little later, so an order due before waits with those after it,
    /// and goes out late; one whose units the player lacks is dropped. Then stamps the pending orders
    /// with that tick, up to the session's max inputs per tick, chains each and keeps it, and sends
    /// them in one message signed over the chain head after the last, as `PendingOrders::stamp` stamps
    /// them. The inputs past the max wait for the next tick, so the log never refuses the message. The
    /// inputs older than the deepest rollback the network stack takes are dropped first.
    pub(super) fn send(
        send: OrderSend<'_>,
        (bot, view): (Option<ResMut<'_, BotScript>>, ClientBotView<'_, '_>),
        (mut scratch, mut orders, mut order_payloads): SendScratch<'_>,
        mut pending: ResMut<'_, Self>,
        (client, mut sender): (
            Single<'_, '_, (Entity, &RemoteTimeline), With<Client>>,
            MessageSender<'_, '_>,
        ),
    ) {
        let OrderSend {
            timeline,
            prediction,
            timeline_config,
            signer,
            mut state,
            mut sent,
            mut known,
        } = send;
        let (client, remote) = *client;
        let Some(playing) = state.playing_mut() else {
            return;
        };
        let Some(now) = playing.clock.sim_tick(timeline.tick()) else {
            return;
        };
        let stamp = playing.stamp(now);
        // The server refuses the packet of an input stamped past the max input lead beyond its next
        // tick, and ends the link, as after a server stall that let the client run ahead: the orders
        // wait for the server instead. The last tick the server sent is at most its next, so an input
        // within the lead of it is within the lead of the next as it arrives.
        let server = remote
            .last_received_tick()
            .and_then(|tick| playing.clock.sim_tick(tick));
        let lead = playing.member.session.inputs.max_lead;
        if server.is_some_and(|server| stamp.since(server).is_some_and(|ahead| ahead > lead)) {
            return;
        }
        let reach = prediction.max_rollback_ticks(&timeline_config);
        sent.prune(Tick::new(now.get().saturating_sub(u64::from(reach))));
        if let Some(mut bot) = bot {
            for input in bot.due_inputs(stamp) {
                pending.push_input(input.clone());
            }
            let player_slot = playing.chain.player_slot();
            let avatar = view.avatar(player_slot).is_some();
            let ready = |order: &BotOrder| avatar || order.units != BotUnits::Avatar;
            for scripted in bot.due_orders_while(stamp, ready) {
                orders.clear();
                let unsent = scripted.orders(player_slot, &view, &mut scratch, &mut orders);
                for order in orders.drain(..) {
                    pending.push(order);
                }
                if let Some(cause) = unsent {
                    BotOrderUnsent {
                        player_slot,
                        cause,
                        directive: scripted.named.clone(),
                    }
                    .log();
                }
            }
        }
        let session = playing.member.session;
        // The server refuses a packet whose inputs would apply past the max lead, as the inputs
        // before them fill each tick up to it, and ends the link: the inputs wait here while the
        // server may hold that many (05-protocol-spec.md, A late input applies at the next tick).
        let window = session.inputs.window();
        let held = u64::try_from(sent.pending(server.unwrap_or(Tick::ZERO))).expect("a count fits");
        let room = window
            .saturating_sub(held)
            .min(u64::from(session.inputs.max_per_tick));
        let first = sent.len();
        pending.stamp(Stamping {
            stamp,
            next_seq: playing.chain.next_seq(),
            room: u32::try_from(room).expect("at most the max inputs a tick"),
            max_len: session.inputs.max_payload_len,
            sent: &mut sent,
            known: &mut known,
            payloads: &mut order_payloads,
        });
        let payloads = sent.since(first);
        // The message keeps the terms, as the server refuses one that does not and ends the link, so
        // a client's own fault crashes here rather than there.
        debug_assert!(
            u32::try_from(payloads.len()).is_ok_and(|count| count <= session.inputs.max_per_tick),
            "a stamp holds the max inputs a tick at most"
        );
        if payloads.len() == 0 {
            return;
        }
        OrdersSent {
            player_slot: playing.chain.player_slot(),
            seq: playing.chain.next_seq(),
            stamp,
            orders: payloads.len(),
        }
        .log();
        for payload in payloads.clone() {
            playing.extend(stamp, payload);
        }
        let inputs = payloads.map(|payload| (stamp, payload));
        let signature = signer.0.sign(&playing.chain.signed_head(session.id));
        let message = InputMessage::new(inputs, signature);
        sender.send::<_, InputChannel>(&message, [client]);
    }

    /// Takes the server's word on where each of the player's inputs takes effect, so a rollback
    /// replays it there.
    pub(super) fn receive_acks(
        mut receivers: Query<'_, '_, &mut MessageReceiver<InputAck>, With<Client>>,
        mut sent: ResMut<'_, SentInputs>,
        mut known: ResMut<'_, KnownCommanded>,
    ) {
        for mut receiver in &mut receivers {
            for ack in receiver.receive() {
                match sent.acknowledge(ack.first, &ack.applied) {
                    Ok(()) => known.acknowledge(ack.first, ack.applied.len()),
                    Err(refused) => refused.log(),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
