use bevy_ecs::system::{Res, SystemParam};
use campfire_common::PlayerSlot;
use campfire_values::ActionId;

use crate::holdings::Holdings;
use crate::limit_check::LimitCheck;

/// Whether a player's limits leave room for a train or a build, as a client's panel dims its
/// button (04-capabilities/production.md, A type may be limited).
#[derive(SystemParam, Debug)]
pub struct PlayerLimits<'w, 's> {
    limits: LimitCheck<'w, 's>,
    holdings: Option<Res<'w, Holdings>>,
}

impl PlayerLimits<'_, '_> {
    /// Whether `owner` may start `action` by its limit, as the holdings last counted its units;
    /// any action before they count, or in a match with no production.
    pub fn admits(&self, owner: PlayerSlot, action: ActionId) -> bool {
        let holdings = self.holdings.as_deref();
        let holdings = holdings.filter(|holdings| holdings.followed());
        holdings.is_none_or(|holdings| self.limits.admits(holdings, Some(owner), action))
    }
}
