use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_common::{PlayerSlot, Ticks};
use campfire_sim::{EntityIndex, SimComponent, StableId};
use campfire_states::{NotSent, Replication};
use campfire_units::UnitEntity;
use campfire_visibility::DataKind;
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};

use crate::recent_attack::RecentAttack;

/// Who struck a unit, and the last tick each did, by stable id, and the player whose side dealt
/// the last damage it took. An attacker that no longer exists, and a strike older than the mode
/// remembers one, is forgotten as a new attacker comes, so the list never holds more than the
/// units that lived, or that struck within that time, since then (04-capabilities/combat.md, A
/// mode may bound how long a strike is remembered); each reader skips those gone. The last damage's
/// player is kept once its source is gone (04-capabilities/combat.md, A unit keeps whose damage
/// was last).
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct RecentAttackers {
    attacks: Vec<RecentAttack>,
    last: Option<PlayerSlot>,
}

/// `RecentAttackers` as a snapshot holds it, before its order is checked.
#[derive(Debug, Deserialize)]
struct Decoded {
    attacks: Vec<RecentAttack>,
    last: Option<PlayerSlot>,
}

impl RecentAttackers {
    pub fn iter(&self) -> impl Iterator<Item = RecentAttack> + '_ {
        self.attacks.iter().copied()
    }

    /// The player whose side dealt the last damage the unit took, none before any or when that
    /// damage was of no player's side.
    pub const fn last(&self) -> Option<PlayerSlot> {
        self.last
    }

    /// Records that the unit took damage dealt for the side of `owner`, none for a side of no
    /// player or no side.
    pub const fn take_damage(&mut self, owner: Option<PlayerSlot>) {
        self.last = owner;
    }

    /// Records `strike`, of a source `index` holds. A new attacker first makes it forget each
    /// attacker `index` no longer holds, and each whose strike is older than `kept`, with one,
    /// so only a growing list pays for the search. A projectile can strike after its source is
    /// gone, so the caller records only a source that exists.
    pub fn record(&mut self, strike: RecentAttack, index: &EntityIndex, kept: Option<Ticks>) {
        let RecentAttack { source, tick } = strike;
        debug_assert!(index.get(source).is_some(), "a source that exists");
        if let Ok(at) = self.at(source) {
            self.attacks[at].tick = tick;
            return;
        }
        // A strike later than `tick`, as a rollback can leave, is no older.
        let remembered = |attack: &RecentAttack| {
            let age = kept.zip(tick.since(attack.tick));
            age.is_none_or(|(kept, age)| age <= kept)
        };
        self.attacks
            .retain(|attack| index.get(attack.source).is_some() && remembered(attack));
        let at = self
            .attacks
            .partition_point(|attack| attack.source < source);
        self.attacks.insert(at, strike);
    }

    /// Where `source` is in the list, or where it would go.
    fn at(&self, source: StableId) -> Result<usize, usize> {
        self.attacks
            .binary_search_by_key(&source, |attack| attack.source)
    }

    /// Forgets every attacker and the last damage's player, as the unit comes back, and keeps the
    /// buffer.
    pub fn clear(&mut self) {
        self.attacks.clear();
        self.last = None;
    }
}

/// A snapshot is untrusted, so attackers out of the order of their stable ids, or one twice, which
/// `record`'s search relies on, fail to decode.
impl<'de> Deserialize<'de> for RecentAttackers {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let Decoded { attacks, last } = Decoded::deserialize(deserializer)?;
        if !attacks.is_sorted_by(|a, b| a.source < b.source) {
            return Err(D::Error::custom("attackers in order, each once"));
        }
        Ok(Self { attacks, last })
    }
}

impl SimComponent for RecentAttackers {
    const NAME: &'static str = "combat.recent_attackers";
    type Host = UnitEntity;

    // Each attacker may be gone, which every reader allows, and its decode keeps each tick
    // within the limit.
    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl Replication for RecentAttackers {
    const KIND: DataKind = DataKind::Server;
    type Sending = NotSent;
}

#[cfg(test)]
mod tests;
