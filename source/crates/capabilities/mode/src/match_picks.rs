use std::collections::BTreeMap;

use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_common::{DeclaredName, PlayerSlot};
use campfire_players::MatchEntity;
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentOnChange};
use campfire_values::NameId;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::choice_data::ChoiceData;
use crate::choice_specs::ChoiceSpecs;
use crate::choices::Choices;
use crate::match_mode::MatchMode;
use crate::player_slot_picks::PlayerSlotPicks;

/// The value each player slot holds of each choice of listed values, its host's pick or what the
/// mode chose for it since, on the match's entity, which every client receives
/// (04-capabilities/control.md, Every client knows the choices of listed values): player slot by
/// player slot, each choice's place in the order of their names, as `PlayerSlotPicks` holds them.
/// Made of `Choices` alone, as the match starts and as a call changes them.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MatchPicks(Vec<u8>);

impl MatchPicks {
    /// What the players of `choices`, of `specs`, hold of each choice of listed values.
    pub(crate) fn of(specs: &ChoiceSpecs, choices: &Choices) -> Self {
        let players = choices.players(specs);
        let mut places = Vec::with_capacity(players * specs.listed().count());
        for row in 0..players {
            let player_slot = PlayerSlot::new(u32::try_from(row).expect("a player slot fits u32"));
            places.extend(specs.listed().map(|choice| {
                let held = choices.chosen(specs, player_slot, choice);
                let held = held.and_then(|mut held| held.next());
                held.map_or(PlayerSlotPicks::NONE, |offer| {
                    u8::try_from(offer.index()).expect("a choice lists fewer values than a byte's")
                })
            }));
        }
        Self(places)
    }

    /// The value of the choice `choice` of `choices`, the mode's, that `player_slot` holds; none
    /// for a choice of no listed values, a player slot past the match's, or no value yet.
    pub fn value<'c>(
        &self,
        choices: &'c BTreeMap<DeclaredName, ChoiceData>,
        player_slot: PlayerSlot,
        choice: &DeclaredName,
    ) -> Option<&'c DeclaredName> {
        let width = PlayerSlotPicks::listed(choices).count();
        let (listed, (_, data)) = PlayerSlotPicks::listed(choices)
            .enumerate()
            .find(|(_, (name, _))| *name == choice)?;
        let place = *self.0.get(player_slot.index() * width + listed)?;
        (place != PlayerSlotPicks::NONE).then(|| &data.values[usize::from(place)])
    }
}

impl SimComponent for MatchPicks {
    const NAME: &'static str = "mode.match_picks";
    type Host = MatchEntity;

    // A place past its choice's values would be read past them.
    fn check(&self, world: &World, _: Entity) -> bool {
        let book = world.resource::<MatchMode>();
        let players = usize::try_from(book.teams.players()).expect("a player count fits usize");
        let counts: Vec<usize> = (book.choices.listed())
            .map(|choice| choice.values.len())
            .collect();
        let columns = (0..players).flat_map(|_| &counts);
        self.0.len() == players * counts.len()
            && (self.0.iter().zip(columns)).all(|(&place, &count)| {
                place == PlayerSlotPicks::NONE || usize::from(place) < count
            })
    }
}

impl Replication for MatchPicks {
    const KIND: DataKind = DataKind::Match;
    type Sending = SentOnChange;
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use crate::match_picks::MatchPicks;

    impl MatchPicks {
        /// The picks of `places`, as a snapshot may hold them.
        pub const fn of_places(places: Vec<u8>) -> Self {
            Self(places)
        }

        /// The places, player slot by player slot.
        pub fn places(&self) -> &[u8] {
            &self.0
        }
    }
}
