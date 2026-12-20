use bevy::ecs::change_detection::{DetectChanges, Ref};
use bevy::ecs::query::Allow;
use bevy::ecs::system::{Local, Query, Res, SystemParam};
use campfire_common::Tick;
use campfire_mode::{Cue, MatchCues};
use campfire_sim::{MatchRate, SimTick, Unpredicted};

/// A system's read of the cues the match gave since it last ran, each once (03-game-scripting.md,
/// A cue plays once). Of the cues a client first holds, at its join or after a load, it reads
/// those of the last second, as a match starts and its first cues come before its client holds any.
#[derive(SystemParam, Debug)]
pub(crate) struct NewCues<'w, 's> {
    cues: Query<'w, 's, Ref<'static, MatchCues>, Allow<Unpredicted>>,
    tick: Res<'w, SimTick>,
    rate: Res<'w, MatchRate>,
    /// How many cues of the match the system read.
    read: Local<'s, u64>,
}

impl NewCues<'_, '_> {
    /// How far back the cues a client first holds still play: past a join's round trips, and short
    /// enough that a late joiner hears none of what it missed.
    pub(crate) const JOINED_MS: u64 = 1000;

    /// The new cues, the oldest first.
    pub(crate) fn read(&mut self) -> impl Iterator<Item = Cue> + '_ {
        let cues = self.cues.single().ok().filter(DetectChanges::is_changed);
        let read = cues.as_ref().map(|cues| {
            if cues.is_added() {
                let back = self.rate.window(Self::JOINED_MS).get();
                let now = self.tick.start().get();
                *self.read = cues.log().given_before(Tick::new(now.saturating_sub(back)));
            }
            std::mem::replace(&mut *self.read, cues.log().given())
        });
        cues.map(Ref::into_inner)
            .zip(read)
            .into_iter()
            .flat_map(|(cues, read)| cues.log().since(read).map(|given| given.value))
    }
}
