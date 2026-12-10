use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_players::Player;
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentOnChange};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::experience::Experience;
use crate::tracks::track_book::TrackBook;

/// A player's experience and level on each of the mode's player tracks, as a unit's `Experience`
/// holds a unit's (04-capabilities/progression.md, A track of players). State, sent to its owner.
#[derive(Component, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PlayerExperience(pub(crate) Experience);

impl PlayerExperience {
    pub const fn get(&self) -> &Experience {
        &self.0
    }
}

impl SimComponent for PlayerExperience {
    const NAME: &'static str = "progression.player_experience";
    type Host = Player;

    // Its tracks are exactly the mode's player tracks, each at a level the track has: a grant
    // to a player reads the track it names, which is any of them.
    fn check(&self, world: &World, _: Entity) -> bool {
        let book = world.resource::<TrackBook>();
        let tracks = self.0.iter().map(|held| held.track);
        self.0.fits(book) && tracks.eq(book.player_tracks().iter())
    }
}

impl Replication for PlayerExperience {
    const KIND: DataKind = DataKind::Progression;
    type Sending = SentOnChange;
}
