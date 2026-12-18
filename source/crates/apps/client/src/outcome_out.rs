use std::io::{self, Write as _};

use bevy::app::{App, Plugin};
use bevy::ecs::lifecycle::Add;
use bevy::ecs::observer::On;
use bevy::ecs::query::Allow;
use bevy::ecs::system::{Query, Res};
use campfire_host::JoinState;
use campfire_mode::MatchEnd;
use campfire_sim::Unpredicted;

use crate::own_result::OwnResult;

/// Writes the match's outcome to the standard output as its end reaches the client, a line the
/// program that started the client reads, as the shell reads a campaign mission's (campaign.md, A
/// mission's end reaches the shell); a client of no team writes none.
#[derive(Debug)]
pub(crate) struct OutcomeOutPlugin;

impl Plugin for OutcomeOutPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(Self::write);
    }
}

impl OutcomeOutPlugin {
    /// Writes the outcome of the end that reached the client.
    fn write(
        added: On<'_, '_, Add<MatchEnd>>,
        ends: Query<'_, '_, &MatchEnd, Allow<Unpredicted>>,
        join: Res<'_, JoinState>,
    ) {
        let end = ends.get(added.entity).expect("the match's end it reached");
        if let Some(outcome) = OwnResult::of(end.result(), join.team()) {
            let mut out = io::stdout().lock();
            out.write_all(outcome.line().as_bytes())
                .and_then(|()| out.flush())
                .ok();
        }
    }
}
