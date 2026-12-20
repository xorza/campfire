use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_names::MatchNames;
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentOnChange};
use campfire_values::{NameId, ResourceId};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::gain_kind::GainKind;
use crate::player::Player;
use crate::resource_amount::ResourceAmount;

/// A player's resources, such as gold, on its entity: an amount for each resource the mode
/// declares, by its place in the mode's `resources`, and for each the total each kind of gain gave
/// it, as OpenRA's `PlayerResources` keeps what was earned beside its cash (04-capabilities/games.md, A gain
/// names its kind).
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerResources {
    amounts: Vec<i64>,
    /// By resource, then by kind, `GainKind::ALL.len()` a resource; each stops at the most an
    /// `i64` holds.
    gained: Vec<i64>,
}

impl PlayerResources {
    /// None of each of `resources` resources, and nothing gained.
    pub fn new(resources: usize) -> Self {
        Self {
            amounts: vec![0; resources],
            gained: vec![0; resources * GainKind::ALL.len()],
        }
    }

    /// Whether adding each of `amounts` keeps every amount within an `i64`.
    pub fn takes(&self, amounts: &[ResourceAmount]) -> bool {
        amounts
            .iter()
            .all(|add| self.amount(add.resource).checked_add(add.amount).is_some())
    }

    /// Gives back each of `amounts`, a refund, unless one would carry its amount past an `i64`:
    /// then none, and `false`, so no part of a refund is lost.
    pub fn refund(&mut self, amounts: &[ResourceAmount]) -> bool {
        if !self.takes(amounts) {
            return false;
        }
        for refund in amounts {
            self.try_gain(refund.resource, refund.amount, GainKind::Refund)
                .expect("a refund the player's amounts take");
        }
        true
    }

    /// The amount of `resource` it holds.
    pub fn amount(&self, resource: ResourceId) -> i64 {
        self.amounts[self.at(resource)]
    }

    /// The total that gains of `kind` gave of `resource`.
    pub fn gained(&self, resource: ResourceId, kind: GainKind) -> i64 {
        self.gained[self.gained_at(resource, kind)]
    }

    /// Adds `gain`, which is none or more, of `kind`, up to the most an amount holds and no
    /// further, so no gain is lost (04-capabilities/games.md, A gain stops at the most an amount
    /// holds).
    pub fn gain(&mut self, resource: ResourceId, gain: i64, kind: GainKind) {
        assert!(gain >= 0, "a gain is none or more");
        let at = self.at(resource);
        self.amounts[at] = self.amounts[at].saturating_add(gain);
        self.count(resource, gain, kind);
    }

    /// Adds `gain`, which is none or more, of `kind`; `None` when the sum overflows, which leaves
    /// it unchanged.
    pub fn try_gain(&mut self, resource: ResourceId, gain: i64, kind: GainKind) -> Option<()> {
        assert!(gain >= 0, "a gain is none or more");
        let at = self.at(resource);
        self.amounts[at] = self.amounts[at].checked_add(gain)?;
        self.count(resource, gain, kind);
        Some(())
    }

    /// Sets the amount of `resource` to `amount`, none or more, which counts no gain.
    pub fn set(&mut self, resource: ResourceId, amount: i64) {
        assert!(amount >= 0, "a player holds none or more");
        let at = self.at(resource);
        self.amounts[at] = amount;
    }

    /// Whether it holds each of `costs`.
    pub fn affords(&self, costs: &[ResourceAmount]) -> bool {
        costs
            .iter()
            .all(|cost| self.amount(cost.resource) >= cost.amount)
    }

    /// Takes `costs`, which it affords.
    pub fn pay(&mut self, costs: &[ResourceAmount]) {
        assert!(self.affords(costs), "the player affords the cost");
        for cost in costs {
            let at = self.at(cost.resource);
            self.amounts[at] -= cost.amount;
        }
    }

    /// Counts `gain` of `resource` to `kind`'s total.
    fn count(&mut self, resource: ResourceId, gain: i64, kind: GainKind) {
        let at = self.gained_at(resource, kind);
        self.gained[at] = self.gained[at].saturating_add(gain);
    }

    fn at(&self, resource: ResourceId) -> usize {
        debug_assert!(
            resource.index() < self.amounts.len(),
            "a resource the mode declares"
        );
        resource.index()
    }

    fn gained_at(&self, resource: ResourceId, kind: GainKind) -> usize {
        self.at(resource) * GainKind::ALL.len() + kind.index()
    }
}

impl SimComponent for PlayerResources {
    const NAME: &'static str = "players.resources";
    type Host = Player;

    // A row of another width would place an amount under another resource, and totals of
    // another width a gain under another kind. A payment takes only what the player holds and a
    // gain is none or more, so no amount or total is below none.
    fn check(&self, world: &World, _: Entity) -> bool {
        let none_below = self
            .amounts
            .iter()
            .chain(&self.gained)
            .all(|&held| held >= 0);
        self.gained.len() == self.amounts.len() * GainKind::ALL.len()
            && none_below
            && world
                .resource::<MatchNames>()
                .fits_resources(self.amounts.len())
    }
}

impl Replication for PlayerResources {
    const KIND: DataKind = DataKind::Resources;
    type Sending = SentOnChange;
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use crate::player_resources::PlayerResources;

    impl PlayerResources {
        /// Its amounts, then its totals, to change as a flawed snapshot holds them.
        pub fn held_mut(&mut self) -> [&mut [i64]; 2] {
            [&mut self.amounts, &mut self.gained]
        }
    }
}

#[cfg(test)]
mod tests {
    use campfire_values::ResourceId;

    use crate::gain_kind::GainKind;
    use crate::player_resources::PlayerResources;
    use crate::resource_amount::ResourceAmount;

    #[test]
    fn a_player_affords_a_cost_of_each_resource_it_holds_enough_of() {
        let [gold, gems] = [0, 1].map(ResourceId::new);
        let cost = |resource, amount| ResourceAmount { resource, amount };
        let mut held = PlayerResources::new(2);
        held.try_gain(gold, 5, GainKind::Delivery).unwrap();
        // 5 gold and no gems: 5 gold is held, 6 is not, and a gem of the two is not either.
        assert!(held.affords(&[]));
        assert!(held.affords(&[cost(gold, 5)]));
        assert!(!held.affords(&[cost(gold, 6)]));
        assert!(!held.affords(&[cost(gold, 5), cost(gems, 1)]));
        held.pay(&[cost(gold, 5)]);
        assert_eq!([held.amount(gold), held.amount(gems)], [0, 0]);
        // A gain adds as a checked one does, and stops at the most an amount holds: 3 below it,
        // a gain of 5 leaves it at `i64::MAX`, where a checked gain of 1 is refused and changes
        // nothing.
        held.gain(gold, 7, GainKind::Income);
        assert_eq!(held.amount(gold), 7);
        held.try_gain(gold, i64::MAX - 10, GainKind::Income)
            .unwrap();
        held.gain(gold, 5, GainKind::Income);
        assert_eq!(held.amount(gold), i64::MAX);
        assert_eq!(held.try_gain(gold, 1, GainKind::Income), None);
        assert_eq!(held.amount(gold), i64::MAX);
    }

    #[test]
    fn each_kind_of_gain_totals_apart_and_a_payment_lowers_none() {
        let [gold, gems] = [0, 1].map(ResourceId::new);
        let mut held = PlayerResources::new(2);
        held.gain(gold, 7, GainKind::Delivery);
        held.try_gain(gold, 3, GainKind::Delivery).unwrap();
        held.gain(gold, 4, GainKind::Bounty);
        assert!(held.refund(&[ResourceAmount {
            resource: gems,
            amount: 2,
        }]));
        held.pay(&[ResourceAmount {
            resource: gold,
            amount: 10,
        }]);
        // 7 + 3 delivered, 4 of a bounty and 2 gems refunded; the 10 paid lowers the amount, 14
        // - 10 = 4, and no total.
        assert_eq!(held.gained(gold, GainKind::Delivery), 10);
        assert_eq!(held.gained(gold, GainKind::Bounty), 4);
        assert_eq!(held.gained(gold, GainKind::Refund), 0);
        assert_eq!(held.gained(gems, GainKind::Refund), 2);
        assert_eq!(held.gained(gems, GainKind::Delivery), 0);
        assert_eq!([held.amount(gold), held.amount(gems)], [4, 2]);
        // A refused gain counts nothing: past the most, a checked gain of 1 leaves the total.
        held.gain(gold, i64::MAX, GainKind::Income);
        assert_eq!(held.try_gain(gold, 1, GainKind::Income), None);
        assert_eq!(held.gained(gold, GainKind::Income), i64::MAX);
        // A total stops at the most too: a further 5 of income leaves it there.
        held.gain(gold, 5, GainKind::Income);
        assert_eq!(held.gained(gold, GainKind::Income), i64::MAX);
    }

    #[test]
    #[should_panic(expected = "the player affords the cost")]
    fn a_payment_the_player_does_not_afford_is_refused() {
        let gold = ResourceId::new(0);
        let mut held = PlayerResources::new(1);
        held.try_gain(gold, 5, GainKind::Delivery).unwrap();
        held.pay(&[ResourceAmount {
            resource: gold,
            amount: 6,
        }]);
    }

    #[test]
    #[should_panic(expected = "a gain is none or more")]
    fn a_gain_below_none_is_refused() {
        PlayerResources::new(1).gain(ResourceId::new(0), -1, GainKind::Script);
    }
}
