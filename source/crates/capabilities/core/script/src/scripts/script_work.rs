use bevy_ecs::resource::Resource;
use campfire_vitals::{Counter, SampleWindow};
use serde::{Deserialize, Serialize};

use crate::scripts::script_role::ScriptRole;

/// The operations the match's script calls ran, by the role of each call's hook, as their
/// budgets count them: deterministic, so a play counts the same on every machine. Not state: the
/// sim only adds to it (02-engine-core.md, Work is counted where it is done).
#[derive(Resource, Debug, Default)]
pub struct ScriptWork {
    operations: [Counter; ScriptRole::ALL.len()],
}

/// The operations of each role's calls in a window.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScriptOperations {
    pub action: u64,
    pub modifier: u64,
    pub mode: u64,
    pub ai: u64,
    pub bot: u64,
}

impl ScriptWork {
    /// Counts `operations` a call of a hook of `role` ran.
    pub(crate) const fn ran(&mut self, role: ScriptRole, operations: u64) {
        self.operations[role as usize].add(operations);
    }

    /// The operations since the last take of `window`.
    pub fn take(&mut self, window: SampleWindow) -> ScriptOperations {
        let [action, modifier, mode, ai, bot] =
            self.operations.each_mut().map(|role| role.take(window));
        ScriptOperations {
            action,
            modifier,
            mode,
            ai,
            bot,
        }
    }

    /// The operations since the match began.
    pub fn total(&self) -> ScriptOperations {
        let [action, modifier, mode, ai, bot] = self.operations.each_ref().map(Counter::total);
        ScriptOperations {
            action,
            modifier,
            mode,
            ai,
            bot,
        }
    }
}
