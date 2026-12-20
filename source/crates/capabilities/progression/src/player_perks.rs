use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_players::Player;
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentOnChange};
use campfire_values::PerkId;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::barred_perk::{BarredPerk, PerkBar};
use crate::perk_book::PerkBook;

/// The perks a player has, each once, in order (04-capabilities/progression.md, A science is a perk
/// of a player), and those it may not learn (04-capabilities/progression.md, A perk may be barred).
/// State, sent to its owner.
#[derive(Component, Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerPerks {
    held: Vec<PerkId>,
    /// The perks it may not learn, each once, in order.
    barred: Vec<BarredPerk>,
}

impl PlayerPerks {
    /// Whether it has `perk`.
    pub fn holds(&self, perk: PerkId) -> bool {
        self.held.binary_search(&perk).is_ok()
    }

    /// The perks it has, in order.
    pub fn get(&self) -> &[PerkId] {
        &self.held
    }

    /// The perks it may not learn, in order.
    pub fn barred(&self) -> &[BarredPerk] {
        &self.barred
    }

    /// Bars it from learning `perk` from now, its panel showing it as `bar` says, or allows it
    /// again with none; one it holds it keeps.
    pub(crate) fn set_bar(&mut self, perk: PerkId, bar: Option<PerkBar>) {
        let at = self
            .barred
            .binary_search_by_key(&perk, |barred| barred.perk);
        match (at, bar) {
            (Ok(at), Some(shown)) => self.barred[at].shown = shown,
            (Ok(at), None) => {
                self.barred.remove(at);
            }
            (Err(at), Some(shown)) => self.barred.insert(at, BarredPerk { perk, shown }),
            (Err(_), None) => {}
        }
    }

    /// Gives it `perk`, whose modifier its player then holds (04-capabilities/progression.md, A
    /// perk's modifier is a player modifier): whether it lacked the perk.
    pub(crate) fn add(&mut self, perk: PerkId) -> bool {
        let at = self.held.binary_search(&perk);
        if let Err(at) = at {
            self.held.insert(at, perk);
        }
        at.is_err()
    }
}

impl SimComponent for PlayerPerks {
    const NAME: &'static str = "progression.player_perks";
    type Host = Player;

    // Each a perk of the mode, once, in order, as `holds` finds them.
    fn check(&self, world: &World, _: Entity) -> bool {
        let book = world.resource::<PerkBook>();
        self.held.is_sorted_by(|a, b| a < b)
            && self.held.iter().all(|&perk| book.names().has(perk))
            && self.barred.is_sorted_by(|a, b| a.perk < b.perk)
            && (self.barred.iter()).all(|barred| book.names().has(barred.perk))
    }
}

impl Replication for PlayerPerks {
    const KIND: DataKind = DataKind::Progression;
    type Sending = SentOnChange;
}
