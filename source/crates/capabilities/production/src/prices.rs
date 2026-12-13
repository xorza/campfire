use bevy_ecs::system::{Res, SystemParam};
use campfire_actions::Price;
use campfire_stats::PlayerTypeStats;
use campfire_units::{Owner, TagBook};
use campfire_values::{EngineStat, UnitType};

/// What a player pays of the cost of a unit it trains or builds: the cost times one plus the
/// `cost_scale` its modifiers give a unit of the type's tags, as `calcCostToBuild` multiplies by
/// the player's changes of the type's kinds (04-capabilities/production.md, A player's modifiers
/// may change its prices).
#[derive(SystemParam, Debug)]
pub struct Prices<'w, 's> {
    stats: PlayerTypeStats<'w, 's>,
    tags: Res<'w, TagBook>,
}

impl Prices<'_, '_> {
    /// The price the player of `owner` pays of a unit of `unit_type`; the whole cost for a unit
    /// of no player, and in a match whose mode declares no `cost_scale`.
    pub fn of(&self, owner: Option<&Owner>, unit_type: UnitType) -> Price {
        let tags = self.tags.own(unit_type);
        let share = self.stats.engine(owner, EngineStat::CostScale, tags);
        share.map_or(Price::FULL, Price::of_share)
    }
}
