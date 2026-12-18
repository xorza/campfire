use std::sync::Mutex;
use std::sync::mpsc::SyncSender;

use crate::build_event::BuildEvent;
use crate::game_event::GameEvent;

/// A tool call's cancel, which MCP's `notifications/cancelled` fires: it ends the wait the call
/// holds, and keeps the call's answer from being written, as MCP's cancel asks that no message
/// follow it (08-sessions.md, A cancel pauses the run).
#[derive(Debug, Default)]
pub(crate) struct CallCancel {
    state: Mutex<CancelState>,
}

/// Where a call stands.
#[derive(Debug, Default)]
enum CancelState {
    /// It runs, and holds no wait.
    #[default]
    Running,
    /// It waits on what its cancel ends.
    Holding(CancelHold),
    /// Its cancel fired: what it waits for ends, and it answers nothing.
    Fired,
    /// It ended, answered or fired.
    Done,
}

/// A wait a cancel ends.
#[derive(Debug)]
pub(crate) enum CancelHold {
    /// A game's wait, which `event` sent to its thread ends: a run's cancel, or a stop of a game
    /// that has not opened.
    Game {
        events: SyncSender<GameEvent>,
        event: GameEvent,
    },
    /// A build's wait.
    Build(SyncSender<BuildEvent>),
}

impl CancelHold {
    fn end(self) {
        match self {
            Self::Game { events, event } => {
                events.send(event).ok();
            }
            Self::Build(events) => {
                events.send(BuildEvent::Cancelled).ok();
            }
        }
    }
}

impl CallCancel {
    const POISONED: &str = "no code panics holding a call's cancel";

    /// Fires the cancel: the wait the call holds ends; a call that ended stays as it was.
    pub(crate) fn fire(&self) {
        let held = {
            let mut state = self.state.lock().expect(Self::POISONED);
            match &*state {
                CancelState::Running | CancelState::Holding(_) => {
                    std::mem::replace(&mut *state, CancelState::Fired)
                }
                CancelState::Fired | CancelState::Done => return,
            }
        };
        if let CancelState::Holding(hold) = held {
            hold.end();
        }
    }

    /// The call waits on `hold` until `release`; a cancel that fired before ends it at once.
    pub(crate) fn hold(&self, hold: CancelHold) {
        {
            let mut state = self.state.lock().expect(Self::POISONED);
            match &*state {
                CancelState::Running => {
                    *state = CancelState::Holding(hold);
                    return;
                }
                CancelState::Fired => {}
                CancelState::Holding(_) | CancelState::Done => {
                    unreachable!("a call holds one wait at a time, before its end")
                }
            }
        }
        hold.end();
    }

    /// The call's wait ended.
    pub(crate) fn release(&self) {
        let mut state = self.state.lock().expect(Self::POISONED);
        if matches!(*state, CancelState::Holding(_)) {
            *state = CancelState::Running;
        }
    }

    /// Ends the call: `answer` writes its answer unless the cancel fired, under the cancel's lock,
    /// so no cancel comes between the check and the write.
    pub(crate) fn finish(&self, answer: impl FnOnce()) {
        let mut state = self.state.lock().expect(Self::POISONED);
        debug_assert!(
            !matches!(*state, CancelState::Holding(_) | CancelState::Done),
            "a call ends once, holding no wait"
        );
        if matches!(*state, CancelState::Running) {
            answer();
        }
        *state = CancelState::Done;
    }

    /// Whether the call ended.
    pub(crate) fn done(&self) -> bool {
        matches!(*self.state.lock().expect(Self::POISONED), CancelState::Done)
    }
}

#[cfg(test)]
impl CallCancel {
    /// Whether the call holds a wait its cancel ends.
    pub(crate) fn holding(&self) -> bool {
        matches!(
            *self.state.lock().expect(Self::POISONED),
            CancelState::Holding(_)
        )
    }
}
