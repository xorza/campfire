use campfire_values::ActionId;

use crate::cooldown_holder::CooldownHolder;

/// Who keeps an action's cooldown, as a match runs it: its unit, in its slot, as the slot's
/// cooling says, or its unit's player, as the player's cooling says
/// (04-capabilities/actions.md, A power's producers share one cooldown).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionCooldown {
    Unit(SlotCooling),
    Player(PlayerCooling),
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

/// How a player keeps an action's cooldown: under the action `kept`, its own or the one it shares,
/// and whether every player sees it (04-capabilities/actions.md, A cooldown may be public).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerCooling {
    pub kept: ActionId,
    pub public: bool,
}

impl ActionCooldown {
    /// Who keeps it, as data names the holder.
    pub const fn holder(self) -> CooldownHolder {
        match self {
            Self::Unit(_) => CooldownHolder::Unit,
            Self::Player(_) => CooldownHolder::Player,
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

    /// The action its player keeps it under, when its player keeps it.
    pub const fn kept(self) -> Option<ActionId> {
        match self {
            Self::Unit(_) => None,
            Self::Player(PlayerCooling { kept, .. }) => Some(kept),
        }
    }

    /// Whether every player sees its slot's time, or its player's.
    pub const fn public(self) -> bool {
        matches!(
            self,
            Self::Unit(SlotCooling { public: true, .. })
                | Self::Player(PlayerCooling { public: true, .. })
        )
    }
}
