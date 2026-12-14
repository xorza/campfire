use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_math::Rounding;
use campfire_players::Player;
use campfire_sim::SimComponent;
use campfire_states::{NotSent, Replication};
use campfire_values::Share;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

/// A player's share of the cost of each unit its units kill that a death pays, from 0 to 1, which
/// starts at the mode's and a script or an effect raises, as a power does
/// (04-capabilities/games.md, A kill's bounty). State, on the player's entity, of a mode of a
/// `[bounty]`.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BountyShare(pub(crate) Share);

impl BountyShare {
    /// The share of `cost`, rounded up exactly, so a share above 0 of a cost above 0 never pays
    /// nothing (04-capabilities/games.md, A bounty's share is exact).
    pub(crate) fn of_cost(self, cost: u32) -> i64 {
        self.0.of(i64::from(cost), Rounding::Ceiling)
    }
}

impl SimComponent for BountyShare {
    const NAME: &'static str = "mode.bounty_share";
    type Host = Player;

    // Every share, from 0 to 1, keeps its rules, as its read refuses any other.
    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl Replication for BountyShare {
    const KIND: DataKind = DataKind::Server;
    type Sending = NotSent;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_share_of_a_cost_rounds_up_exactly() {
        let of_cost = |share: &str, cost| BountyShare(share.parse().unwrap()).of_cost(cost);
        // 0.05 · 1000 is 50 itself, which a binary share past it would round up to 51; 0.05 ·
        // 1001 = 50.05, up to 51; 0.5 · 3 = 1.5, up to 2.
        assert_eq!(of_cost("0.05", 1000), 50);
        assert_eq!(of_cost("0.05", 1001), 51);
        assert_eq!(of_cost("0.5", 3), 2);
        assert_eq!(of_cost("0.5", 4), 2);
        // All of the most cost, and none of a cost of none or of no share.
        assert_eq!(of_cost("1", u32::MAX), i64::from(u32::MAX));
        assert_eq!(of_cost("0", u32::MAX), 0);
        assert_eq!(of_cost("0.25", 0), 0);
    }
}
