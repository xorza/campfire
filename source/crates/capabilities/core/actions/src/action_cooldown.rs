use crate::cooldown_holder::CooldownHolder;

/// Who keeps an action's cooldown, as a match runs it: its unit, in its slot, as the slot's
/// cooling says, or its unit's player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionCooldown {
    Unit(SlotCooling),
    Player,
}

/// How a unit's slot keeps its action's cooldown: whether it starts cooling as its unit comes
/// (04-capabilities/actions.md, An action may start cooling), whether it stands still while the
/// unit's tags block the action (04-capabilities/actions.md, A cooldown may wait while its action
/// is blocked), and whether every player sees it (04-capabilities/actions.md, A cooldown may be
/// public).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SlotCooling {
    pub starts: bool,
    pub waits: bool,
    pub public: bool,
}

impl ActionCooldown {
    /// Who keeps it, as data names the holder.
    pub const fn holder(self) -> CooldownHolder {
        match self {
            Self::Unit(_) => CooldownHolder::Unit,
            Self::Player => CooldownHolder::Player,
        }
    }

    /// Whether its slot starts cooling as its unit comes.
    pub const fn starts(self) -> bool {
        matches!(self, Self::Unit(SlotCooling { starts: true, .. }))
    }

    /// Whether its slot stands still while its action is blocked.
    pub const fn waits(self) -> bool {
        matches!(self, Self::Unit(SlotCooling { waits: true, .. }))
    }

    /// Whether every player sees its slot's time.
    pub const fn public(self) -> bool {
        matches!(self, Self::Unit(SlotCooling { public: true, .. }))
    }
}
