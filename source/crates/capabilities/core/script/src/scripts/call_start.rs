use campfire_common::{PlayerSlot, Tick};
use campfire_sim::StableId;
use campfire_values::{
    ActionId, ActionStart, Allegiance, DashDelivery, Hit, ModifierId, PackageIndex, PlayerView,
    Rank,
};

use crate::scripts::mode_scripts::ListPlace;
use crate::scripts::script_role::ScriptRole;

/// What a call starts with: the tick it runs in, which its effects apply in, and what it is, by
/// its role, each role's facts and no other's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CallStart {
    pub now: Tick,
    pub call: RoleCall,
}

/// What a call is, by its role.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoleCall {
    /// An action's call: a cast's, a delivery's hook's or a channel's tick's.
    Cast(CastCall),
    /// A modifier's hook.
    Modifier(ModifierCall),
    /// A call of the mode's script, which writes.
    Mode(ModeScriptCall),
    /// The pure hook of the mode's script at `place` in its list, whose `ctx` only reads.
    Pure { place: ListPlace },
    /// `on_think` of `unit`, whose type is of `package`.
    Think {
        unit: StableId,
        package: PackageIndex,
    },
    /// The think of the bot that plays as `player` views the match, outside the sim: a call that
    /// reads, whose payer is the bot's player slot, as it orders the player slot's units, and that
    /// sees what the player slot's client receives (03-game-scripting.md, A bot decides from what
    /// it sees, each think).
    Bot { player: PlayerView },
}

/// An action's call: its cast; the depth of the chain of combat events it runs in, 0 outside
/// one; the hit a delivery's hook runs for, which the damage it deals carries; how its action
/// started; the delivery a dash it starts carries, an instant action's own in its `on_resolve`;
/// and the player whose budget pays for it, the caster's controller, none when no player does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CastCall {
    pub cast: ActionCast,
    pub depth: u8,
    pub hit: Option<Hit>,
    pub start: Option<ActionStart>,
    pub dash_delivers: Option<DashDelivery>,
    pub payer: Option<PlayerSlot>,
}

/// A modifier's hook: the modifier, of `package`; the depth of its chain of combat events; the
/// instance's source, its acting unit, and the action that applied it, at `rank`; and the player
/// whose budget pays for it, the source's controller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModifierCall {
    pub modifier: ModifierId,
    pub package: PackageIndex,
    pub depth: u8,
    pub source: Option<StableId>,
    pub action: Option<ActionId>,
    pub rank: Rank,
    pub payer: Option<PlayerSlot>,
}

/// A call of the mode's script: its place in the mode's list, none for the engine's own call of
/// the mode's role; the player whose input it answers; and whether it draws from its budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModeScriptCall {
    /// Only the mode's own script holds the mode's state and choices, and ends the match.
    pub place: Option<ListPlace>,
    pub payer: Option<PlayerSlot>,
    pub draws_from: DrawsFrom,
}

/// Whether a call draws from the budget its role picks, or from none, as a mode's event past its
/// queue's bound does, so no queue waits past its bound (03-game-scripting.md, An event waits in
/// the scripts that did not answer it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawsFrom {
    Budget,
    Nothing,
}

/// A cast of `action` of `package` at `rank` by `caster`, of `allegiance` as it began.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionCast {
    pub action: ActionId,
    pub rank: Rank,
    pub caster: StableId,
    pub allegiance: Allegiance,
    pub package: PackageIndex,
}

/// What a call does when it finds its budget spent: it fails, as a call a player causes does, or
/// it waits for a later tick, as the engine's own calls do (02-engine-core.md, Operation budgets).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spent {
    Fails,
    Waits,
}

/// What a call may do with the match: queue effects and write state, or, as a pure hook's,
/// only read. A pure call draws from no budget, and applies nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purity {
    Writes,
    Reads,
}

impl CastCall {
    /// The call of `cast`, outside a chain, for no hit, of no start or dash, that no player pays.
    pub const fn of(cast: ActionCast) -> Self {
        Self {
            cast,
            depth: 0,
            hit: None,
            start: None,
            dash_delivers: None,
            payer: None,
        }
    }
}

impl ModifierCall {
    /// The hook of `modifier` of `package` at chain depth `depth`, of an instance from no source,
    /// by no action, at rank 1, that no player pays.
    pub const fn of(modifier: ModifierId, package: PackageIndex, depth: u8) -> Self {
        Self {
            modifier,
            package,
            depth,
            source: None,
            action: None,
            rank: Rank::FIRST,
            payer: None,
        }
    }
}

impl ModeScriptCall {
    /// The engine's own call of the mode's role, at no place in the list, that no player pays.
    pub const UNLISTED: Self = Self {
        place: None,
        payer: None,
        draws_from: DrawsFrom::Budget,
    };

    /// The call of the mode's script at `place` in its list, that no player pays.
    pub const fn listed(place: ListPlace) -> Self {
        Self {
            place: Some(place),
            ..Self::UNLISTED
        }
    }
}

impl CallStart {
    /// The call `call` of an action, in tick `now`.
    pub const fn cast(call: CastCall, now: Tick) -> Self {
        Self {
            now,
            call: RoleCall::Cast(call),
        }
    }

    /// The modifier's hook `call`, in tick `now`.
    pub const fn hook(call: ModifierCall, now: Tick) -> Self {
        Self {
            now,
            call: RoleCall::Modifier(call),
        }
    }

    /// The call `call` of the mode's script, in tick `now`.
    pub const fn mode(call: ModeScriptCall, now: Tick) -> Self {
        Self {
            now,
            call: RoleCall::Mode(call),
        }
    }

    /// The pure hook of the mode's script at `place` in its list, in tick `now`.
    pub const fn pure(place: ListPlace, now: Tick) -> Self {
        Self {
            now,
            call: RoleCall::Pure { place },
        }
    }

    /// The think of the bot that plays as `player`, before tick `now`.
    pub const fn bot(player: PlayerView, now: Tick) -> Self {
        Self {
            now,
            call: RoleCall::Bot { player },
        }
    }

    /// `on_think` of `unit` in tick `now`, whose type is of `package`.
    pub const fn think(unit: StableId, package: PackageIndex, now: Tick) -> Self {
        Self {
            now,
            call: RoleCall::Think { unit, package },
        }
    }

    /// The role whose names and scope of params the call has.
    pub const fn role(&self) -> ScriptRole {
        match self.call {
            RoleCall::Cast(_) => ScriptRole::Action,
            RoleCall::Modifier(_) => ScriptRole::Modifier,
            RoleCall::Mode(_) | RoleCall::Pure { .. } => ScriptRole::Mode,
            RoleCall::Think { .. } => ScriptRole::Ai,
            RoleCall::Bot { .. } => ScriptRole::Bot,
        }
    }

    /// Whether the call writes, or only reads: a pure hook's and a bot's read.
    pub const fn purity(&self) -> Purity {
        match self.call {
            RoleCall::Pure { .. } | RoleCall::Bot { .. } => Purity::Reads,
            RoleCall::Cast(_)
            | RoleCall::Modifier(_)
            | RoleCall::Mode(_)
            | RoleCall::Think { .. } => Purity::Writes,
        }
    }

    /// Its acting unit: a cast's caster, a modifier's source or the unit that thinks; none for
    /// the mode and a bot.
    pub const fn acting(&self) -> Option<StableId> {
        match self.call {
            RoleCall::Cast(call) => Some(call.cast.caster),
            RoleCall::Modifier(call) => call.source,
            RoleCall::Think { unit, .. } => Some(unit),
            RoleCall::Mode(_) | RoleCall::Pure { .. } | RoleCall::Bot { .. } => None,
        }
    }

    /// A cast's caster's allegiance as its action began, which outlives the caster.
    pub const fn allegiance(&self) -> Option<Allegiance> {
        match self.call {
            RoleCall::Cast(call) => Some(call.cast.allegiance),
            _ => None,
        }
    }

    /// The action whose params the call reads: a cast's, or the one that applied a modifier.
    pub const fn action(&self) -> Option<ActionId> {
        match self.call {
            RoleCall::Cast(call) => Some(call.cast.action),
            RoleCall::Modifier(call) => call.action,
            _ => None,
        }
    }

    /// The rank its action's params are read at: 1 for a call of no action.
    pub const fn rank(&self) -> Rank {
        match self.call {
            RoleCall::Cast(call) => call.cast.rank,
            RoleCall::Modifier(call) => call.rank,
            _ => Rank::FIRST,
        }
    }

    /// The modifier whose hook runs.
    pub const fn modifier(&self) -> Option<ModifierId> {
        match self.call {
            RoleCall::Modifier(call) => Some(call.modifier),
            _ => None,
        }
    }

    /// The package whose names the call means, the mode's for the mode's and a bot's calls.
    pub const fn package(&self) -> PackageIndex {
        match self.call {
            RoleCall::Cast(call) => call.cast.package,
            RoleCall::Modifier(call) => call.package,
            RoleCall::Think { package, .. } => package,
            RoleCall::Mode(_) | RoleCall::Pure { .. } | RoleCall::Bot { .. } => PackageIndex::MODE,
        }
    }

    /// The depth of the chain of combat events the call runs in, 0 outside one.
    pub const fn depth(&self) -> u8 {
        match self.call {
            RoleCall::Cast(call) => call.depth,
            RoleCall::Modifier(call) => call.depth,
            _ => 0,
        }
    }

    /// The hit a delivery's hook runs for.
    pub const fn hit(&self) -> Option<Hit> {
        match self.call {
            RoleCall::Cast(call) => call.hit,
            _ => None,
        }
    }

    /// How a cast's action started.
    pub const fn start(&self) -> Option<ActionStart> {
        match self.call {
            RoleCall::Cast(call) => call.start,
            _ => None,
        }
    }

    /// The delivery a dash the cast starts carries.
    pub const fn dash_delivers(&self) -> Option<DashDelivery> {
        match self.call {
            RoleCall::Cast(call) => call.dash_delivers,
            _ => None,
        }
    }

    /// The player slot whose player pays for the call, or whose bot thinks in it.
    pub const fn payer(&self) -> Option<PlayerSlot> {
        match self.call {
            RoleCall::Cast(CastCall { payer, .. })
            | RoleCall::Modifier(ModifierCall { payer, .. })
            | RoleCall::Mode(ModeScriptCall { payer, .. }) => payer,
            RoleCall::Bot { player } => Some(player.player_slot),
            RoleCall::Pure { .. } | RoleCall::Think { .. } => None,
        }
    }

    /// The place in the mode's list of the mode's script the call runs.
    pub const fn listed(&self) -> Option<ListPlace> {
        match self.call {
            RoleCall::Mode(call) => call.place,
            RoleCall::Pure { place } => Some(place),
            _ => None,
        }
    }

    /// The player whose view the call reads, a bot's player slot's; none for a call of the sim's
    /// roles, which read the match whole.
    pub const fn sight(&self) -> Option<PlayerView> {
        match self.call {
            RoleCall::Bot { player } => Some(player),
            _ => None,
        }
    }

    /// Whether it draws from the budget its role picks, or from none.
    pub const fn draws_from(&self) -> DrawsFrom {
        match self.call {
            RoleCall::Mode(call) => call.draws_from,
            _ => DrawsFrom::Budget,
        }
    }

    /// What the call does when it finds its budget spent: an AI's think, or a mode's event, which
    /// no player causes, waits; an action's, a modifier's and a mode input's call fails.
    pub const fn when_spent(&self) -> Spent {
        match (self.role(), self.payer()) {
            (ScriptRole::Ai | ScriptRole::Bot, _) | (ScriptRole::Mode, None) => Spent::Waits,
            (ScriptRole::Mode, Some(_)) | (ScriptRole::Action | ScriptRole::Modifier, _) => {
                Spent::Fails
            }
        }
    }
}
