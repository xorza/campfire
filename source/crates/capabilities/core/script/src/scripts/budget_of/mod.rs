use campfire_common::PlayerSlot;

use crate::scripts::call_start::{
    CallStart, CastCall, DrawsFrom, ModeScriptCall, ModifierCall, RoleCall,
};

/// The budget a script call draws from, as scripting gives them (02-engine-core.md, Operation
/// budgets); its `systems` budget, of `on_system`, is planned, and `calc_damage`, `calc_heal` and
/// `on_generate` draw from none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BudgetOf {
    /// The calls a player causes: their units' actions, with those actions' deliveries and
    /// modifiers, and their mode inputs.
    Player(PlayerSlot),
    /// AI `on_think` calls, and an action's or a modifier's hooks whose source no player
    /// controls, or is gone.
    Think,
    /// The mode's own hooks: the match start, timers, players' joins and leaves, deaths and
    /// `on_level_up`; and a modifier's hooks when it has no source.
    Mode,
}

impl BudgetOf {
    /// The budget the call `start` draws from, none for a pure call: an AI's think, the think
    /// budget; a call of the mode, the mode's, or its payer's when it answers a player's input; an
    /// action's or a modifier's, its payer's, the player that controls its acting unit, the think
    /// budget when none does or the unit is gone, and the mode's when it has no acting unit, as a
    /// modifier from no source; none for a call that draws from none.
    pub const fn of_call(start: &CallStart) -> Option<Self> {
        Some(match start.call {
            // A bot's call reads, from the bot driver's own budget.
            RoleCall::Pure { .. }
            | RoleCall::Bot { .. }
            | RoleCall::Mode(ModeScriptCall {
                draws_from: DrawsFrom::Nothing,
                ..
            }) => return None,
            RoleCall::Think { .. } => Self::Think,
            RoleCall::Cast(CastCall {
                payer: Some(slot), ..
            })
            | RoleCall::Modifier(ModifierCall {
                payer: Some(slot), ..
            })
            | RoleCall::Mode(ModeScriptCall {
                payer: Some(slot), ..
            }) => Self::Player(slot),
            RoleCall::Mode(ModeScriptCall { payer: None, .. })
            | RoleCall::Modifier(ModifierCall {
                payer: None,
                source: None,
                ..
            }) => Self::Mode,
            RoleCall::Cast(CastCall { payer: None, .. })
            | RoleCall::Modifier(ModifierCall {
                payer: None,
                source: Some(_),
                ..
            }) => Self::Think,
        })
    }
}

#[cfg(test)]
mod tests;
