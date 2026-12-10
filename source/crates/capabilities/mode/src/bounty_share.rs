use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_math::Num;
use campfire_players::Player;
use campfire_sim::SimComponent;
use campfire_states::{NotSent, Replication};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

/// A player's share of the cost of each unit its units kill that a death pays, 0 or more, which
/// starts at the mode's and a script raises, as a power does (04-capabilities/games.md, A kill's
/// bounty). State, on the player's entity, of a mode of a `[bounty]`.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BountyShare(pub(crate) Num);

impl BountyShare {
    /// The share of `cost`, rounded up, and `i64::MAX` at most, so a share above 0 of a cost
    /// above 0 never pays nothing (04-capabilities/games.md, A bounty's share of a cost
    /// saturates).
    pub(crate) fn of_cost(self, cost: u32) -> i64 {
        i64::try_from(self.0.mul_int_ceil(i64::from(cost))).unwrap_or(i64::MAX)
    }
}

impl SimComponent for BountyShare {
    const NAME: &'static str = "mode.bounty_share";
    type Host = Player;

    // A share below 0 would take a resource from a killer.
    fn check(&self, _: &World, _: Entity) -> bool {
        self.0 >= Num::ZERO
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
    fn a_share_of_a_cost_rounds_up_and_stops_at_the_most_an_amount_holds() {
        let of_cost = |share: Num, cost| BountyShare(share).of_cost(cost);
        // 0.5 · 3 = 1.5, up to 2; 0.5 · 4 is 2 itself.
        assert_eq!(of_cost(Num::HALF, 3), 2);
        assert_eq!(of_cost(Num::HALF, 4), 2);
        // 600 · 10⁹ is past what a `Num` holds, 2³⁹, and within an amount.
        assert_eq!(of_cost(Num::int(600), 1_000_000_000), 600_000_000_000);
        // 2³⁹ · 2³² is past an amount, and stops at its most.
        assert_eq!(of_cost(Num::MAX, u32::MAX), i64::MAX);
        assert_eq!(of_cost(Num::ZERO, u32::MAX), 0);
        assert_eq!(of_cost(Num::int(600), 0), 0);
    }
}
