use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::entity::Entity;
use bevy_ecs::lifecycle::Insert;
use bevy_ecs::observer::On;
use bevy_ecs::query::{Has, With};
use bevy_ecs::resource::Resource;
use bevy_ecs::system::{Commands, Local, Query, Res, ResMut, Single, SystemParam};
use campfire_common::ErrorReport;
use campfire_host::{
    Dismissed, Hosting, InputsDiscarded, JoinState, JournalCommand, KnownCommanded, LeaveMatch,
    LinkLoss, MatchLoaded, MatchStart, MatchStarted, Os, PlayerSigner, ReceiptRefused,
    ReceiptWriter, Retry, SentInputs, SessionOffer, SessionRefused, StartEffect, WatchStart,
    WatchTeams,
};
use campfire_log::LogEvent;
use campfire_net_connection::{Client, Connect, Disconnect};
use campfire_net_endpoint::LinkBinding;
use campfire_net_link::Unlinked;
use campfire_net_messages::{MessageReceiver, MessageSender};
use campfire_net_sync::SyncedLocalTimeline;
use campfire_net_timeline::Clock;
use campfire_protocol::{SignedReceipt, Verifier};
use tracing::info;

use crate::close_code::CloseCode;
use crate::events::link_lost::{LinkLossCause, LinkLost};
use crate::net_protocol::JoinChannel;
use crate::sim_client::pending_orders::PendingOrders;

/// A client's link to its server through its life: the offer it answers, the match's start,
/// what the server sends of it after, its leave, and the retry of a link that failed.
#[derive(Debug)]
pub(super) struct JoinLink;

/// The player's wish to leave the match: the client tells the server once, and then tries its
/// link no more. The server logs the leave at once, and ends the link.
#[derive(Resource, Debug)]
pub struct LeaveRequest;

/// The player's journal commands, which a local server takes, sent while the client plays.
#[derive(Resource, Debug, Default)]
pub struct PendingJournalCommands(Vec<JournalCommand>);

impl PendingJournalCommands {
    pub fn push(&mut self, command: JournalCommand) {
        self.0.push(command);
    }
}

/// The inputs the client holds: those it sent, what their acks tell of the units the server
/// commands, and those that wait to be sent, which a client that joins again drops together.
#[derive(SystemParam, Debug)]
pub(super) struct HeldInputs<'w> {
    sent: ResMut<'w, SentInputs>,
    known: ResMut<'w, KnownCommanded>,
    pending: ResMut<'w, PendingOrders>,
}

impl HeldInputs<'_> {
    fn clear(&mut self) {
        self.sent.clear();
        self.known.clear();
        self.pending.clear();
    }
}

/// The client's entity as it answers an offer, and its link's channel binding, which the answer
/// signs.
type Answering = (Entity, Option<&'static LinkBinding>);

impl JoinLink {
    /// Answers the first offer, unless its terms do not fit: then the client ends its link, as it
    /// cannot play the session.
    pub(super) fn answer_offer(
        mut receivers: Query<'_, '_, &mut MessageReceiver<SessionOffer>, With<Client>>,
        link: Single<'_, '_, Answering, With<Client>>,
        mut sender: MessageSender<'_, '_>,
        mut signer: ResMut<'_, PlayerSigner>,
        os: Res<'_, Os>,
        mut state: ResMut<'_, JoinState>,
        mut commands: Commands<'_, '_>,
    ) {
        let (client, binding) = *link;
        for mut receiver in &mut receivers {
            for offer in receiver.receive() {
                let session = offer.terms.session_id();
                let LinkBinding(binding) =
                    binding.expect("a client that receives an offer holds its link's binding");
                match state.answer(&offer, binding, &mut signer.0, os.clock.unix_now()) {
                    None => {}
                    Some(Ok(join)) => {
                        sender.send::<_, JoinChannel>(&join, [client]);
                        info!(%session, "joined the offered session");
                    }
                    Some(Err(error)) => {
                        SessionRefused {
                            session,
                            mismatch: ErrorReport::of(&error).to_string(),
                        }
                        .log();
                        commands.trigger(Disconnect {
                            entity: client,
                            reason: CloseCode::SessionRefused.app(),
                        });
                    }
                }
            }
        }
    }

    /// Plays the match the server's start names, for a client that answered; see
    /// `JoinState::start`. A client whose chain the server rewrote, or whose start names a player
    /// slot or a team the session does not hold, ends its link.
    pub(super) fn receive_match_start(
        mut receivers: Query<'_, '_, (Entity, &mut MessageReceiver<MatchStart>), With<Client>>,
        hosting: Res<'_, Hosting>,
        mut state: ResMut<'_, JoinState>,
        mut commands: Commands<'_, '_>,
    ) {
        for (client, mut receiver) in &mut receivers {
            for start in receiver.receive() {
                let mut close = |code: CloseCode| {
                    LinkLost {
                        cause: LinkLossCause::ClientClosed(code),
                    }
                    .log();
                    commands.trigger(Disconnect {
                        entity: client,
                        reason: code.app(),
                    });
                };
                match state.start(start, *hosting) {
                    StartEffect::No => {}
                    StartEffect::Playing { discarded } => {
                        MatchStarted {
                            player_slot: start.player_slot,
                            start_tick: start.clock.start().get(),
                        }
                        .log();
                        if discarded > 0 {
                            InputsDiscarded {
                                player_slot: start.player_slot,
                                count: discarded,
                            }
                            .log();
                        }
                    }
                    StartEffect::Rewritten => close(CloseCode::ChainRewritten),
                    StartEffect::Forgotten => close(CloseCode::ChainForgotten),
                    StartEffect::Unfit => close(CloseCode::StartUnfit),
                }
            }
        }
    }

    /// Ends the match of a client whose session went back to a save, its link kept, as
    /// `JoinState::load` says: it drops the inputs it sent and the orders it holds, as the load drops
    /// those past the save, and answers the next offer. The replication despawns the units the load
    /// took back, and sends those it restored.
    pub(super) fn receive_loaded(
        mut receivers: Query<'_, '_, &mut MessageReceiver<MatchLoaded>, With<Client>>,
        hosting: Res<'_, Hosting>,
        mut state: ResMut<'_, JoinState>,
        mut held: HeldInputs<'_>,
    ) {
        for mut receiver in &mut receivers {
            for MatchLoaded { tick } in receiver.receive() {
                if state.load(*hosting) {
                    info!(
                        tick = tick.get(),
                        "the session went back to a save; joining again"
                    );
                    held.clear();
                }
            }
        }
    }

    /// Notes a link that failed: a client that knows the server's times drops the inputs it sent and
    /// the orders it holds, and tries again; one that does not stops, and logs the cause its link's end
    /// gives. The network stack despawns the units the link replicated.
    pub(super) fn lose(
        unlinked: On<'_, '_, Insert<Unlinked>>,
        clients: Query<'_, '_, &Unlinked, With<Client>>,
        clock: Res<'_, Clock>,
        os: Res<'_, Os>,
        mut state: ResMut<'_, JoinState>,
        mut held: HeldInputs<'_>,
    ) {
        let Ok(&Unlinked { reason }) = clients.get(unlinked.entity) else {
            return;
        };
        let cause = LinkLossCause::of(reason);
        match state.lose(clock.now().elapsed(), os.entropy.random()) {
            LinkLoss::Rejoining => {
                info!(?cause, "the link to the server failed; trying again");
                held.clear();
            }
            LinkLoss::Stopped(_) => LinkLost { cause }.log(),
            LinkLoss::Nothing => {}
        }
    }

    /// Keeps each receipt the client accepts, and hands it to the data directory's writer, when the
    /// client keeps one.
    pub(super) fn receive_receipt(
        mut receivers: Query<'_, '_, &mut MessageReceiver<SignedReceipt>, With<Client>>,
        mut state: ResMut<'_, JoinState>,
        writer: Option<Res<'_, ReceiptWriter>>,
        mut verifier: Local<'_, Verifier>,
    ) {
        for mut receiver in &mut receivers {
            for receipt in receiver.receive() {
                if let Err(refusal) = state.take_receipt(&receipt, &mut verifier) {
                    ReceiptRefused { refusal }.log();
                    continue;
                }
                if let Some(writer) = &writer {
                    writer.give(receipt);
                }
            }
        }
    }

    /// Stops a client the server dismissed, and ends its link with the dismissal's code, which tells
    /// the server that the word arrived.
    pub(super) fn receive_dismissed(
        mut receivers: Query<'_, '_, (Entity, &mut MessageReceiver<Dismissed>), With<Client>>,
        mut state: ResMut<'_, JoinState>,
        mut commands: Commands<'_, '_>,
    ) {
        for (client, mut receiver) in &mut receivers {
            let Some(dismissed) = receiver.receive().next() else {
                continue;
            };
            state.dismiss(dismissed);
            let code = CloseCode::from(dismissed);
            LinkLost {
                cause: LinkLossCause::ClientClosed(code),
            }
            .log();
            commands.trigger(Disconnect {
                entity: client,
                reason: code.app(),
            });
        }
    }

    /// Tells the server the teams a spectator chose since its join, once it watches.
    pub(super) fn send_watch_teams(
        client: Single<'_, '_, Entity, With<Client>>,
        mut sender: MessageSender<'_, '_>,
        mut state: ResMut<'_, JoinState>,
    ) {
        // The mark of what the server holds is no change a system reads, and would run this again.
        if let Some(teams) = state.bypass_change_detection().untold_teams() {
            sender.send::<_, JoinChannel>(&WatchTeams(teams), [*client]);
        }
    }

    /// Watches the match the server's start names, for a client that answered to watch; see
    /// `JoinState::watch`.
    pub(super) fn receive_watch_start(
        mut receivers: Query<'_, '_, &mut MessageReceiver<WatchStart>, With<Client>>,
        mut state: ResMut<'_, JoinState>,
    ) {
        for mut receiver in &mut receivers {
            for start in receiver.receive() {
                if state.watch(start) {
                    info!(first = start.clock.first().get(), "watching the match");
                }
            }
        }
    }

    /// Sends the player's journal commands while the client plays or watches: a spectator's report asks
    /// a replay for the log it replays, and a server takes no other command of a spectator.
    pub(super) fn send_saves(
        client: Single<'_, '_, Entity, With<Client>>,
        mut sender: MessageSender<'_, '_>,
        state: Res<'_, JoinState>,
        mut pending: ResMut<'_, PendingJournalCommands>,
    ) {
        if state.session().is_none() {
            return;
        }
        for command in pending.0.drain(..) {
            sender.send::<_, JoinChannel>(&command, [*client]);
        }
    }

    /// Tells the server that the player leaves, once, and stops the client's tries.
    pub(super) fn send_leave(
        client: Single<'_, '_, Entity, With<Client>>,
        mut sender: MessageSender<'_, '_>,
        mut state: ResMut<'_, JoinState>,
    ) {
        if state.is_left() {
            return;
        }
        info!("leaving the match");
        sender.send::<_, JoinChannel>(&LeaveMatch, [*client]);
        state.leave();
    }

    /// Connects again a client that tries its link again, once its wait passed, while its link is
    /// down; stops once the server's grace period and restore window passed.
    pub(super) fn retry(
        client: Single<'_, '_, (Entity, Has<Unlinked>), With<Client>>,
        clock: Res<'_, Clock>,
        os: Res<'_, Os>,
        mut state: ResMut<'_, JoinState>,
        mut commands: Commands<'_, '_>,
    ) {
        let (entity, unlinked) = *client;
        if !state.is_rejoining() || !unlinked {
            return;
        }
        match state.retry(clock.now().elapsed(), os.entropy.random()) {
            Retry::Wait => {}
            Retry::Connect => {
                info!("connecting to the server again");
                commands.trigger(Connect { entity });
            }
            Retry::GiveUp => LinkLost {
                cause: LinkLossCause::RetriesEnded,
            }
            .log(),
        }
    }

    /// The client runs a sim tick in this fixed tick; see `JoinState::sim_tick`. A match start's
    /// clock names the server's network tick, which a server started again counts from 0, while the
    /// client's timeline counts the old link's until its first sync on the new one shifts it.
    pub(super) fn is_playing(
        state: Res<'_, JoinState>,
        timeline: Option<SyncedLocalTimeline<'_, '_>>,
    ) -> bool {
        state
            .sim_tick(timeline.as_ref().map(|timeline| timeline.tick()))
            .is_some()
    }
}
