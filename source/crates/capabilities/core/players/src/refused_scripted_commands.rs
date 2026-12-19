use bevy_ecs::resource::Resource;
use campfire_declarations::{Report, Role};

/// The commands and the casts the mode's scripts gave that the match refused since it started, as
/// the queue that holds them, `ScriptedCommands` for a command, held its most
/// (04-capabilities/control.md, A mode orders units as their owner does;
/// 04-capabilities/actions.md, A script may cast at once): a script's fault, which a test or a
/// console reads.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RefusedScriptedCommands(usize);

impl RefusedScriptedCommands {
    pub const fn get(self) -> usize {
        self.0
    }

    pub const fn count(&mut self) {
        self.0 = self.0.saturating_add(1);
    }
}

impl Report for RefusedScriptedCommands {
    fn installed(_: &Role) -> Option<Self> {
        Some(Self::default())
    }
}
