use bevy_ecs::query::QueryState;
use bevy_ecs::system::Local;
use bevy_ecs::world::World;
use campfire_host::{JournalCommand, JournalCommands, JournalRefused, JournalTaken};
use campfire_log::LogEvent;
use campfire_net_messages::MessageReceiver;

use crate::sim_server::seat::Seat;
use crate::sim_server::server_session::live_match::LiveMatch;

/// The journal commands' links, each with its seat.
type SaveLinks = QueryState<(&'static Seat, &'static mut MessageReceiver<JournalCommand>)>;

/// The players' journal commands of a frame, which a live match takes after its receipts.
#[derive(Debug)]
pub(super) struct JournalIntake;

impl JournalIntake {
    /// Takes the journal commands of the seated players, as `JournalCommands::take` does, and runs
    /// the match on from the save a load went back to, as `LiveMatch::follow_load` does; each
    /// refused one is logged. A load ends the run the commands after it were given in, so the frame
    /// takes none of them.
    pub(super) fn take(
        world: &mut World,
        (mut links, mut taken): (Local<'_, SaveLinks>, Local<'_, Vec<JournalCommand>>),
    ) {
        for (seat, mut receiver) in links.iter_mut(world) {
            if seat.player_slot().is_some() {
                taken.extend(receiver.receive());
            }
        }
        for command in taken.drain(..) {
            match JournalCommands::take(world, command) {
                Ok(JournalTaken::Planned | JournalTaken::Failed) => {}
                Ok(JournalTaken::Loaded) => {
                    LiveMatch::follow_load(world);
                    break;
                }
                Err(refusal) => JournalRefused { refusal }.log(),
            }
        }
    }
}
