use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_players::Player;
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentOnChange};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::player_experience::PlayerExperience;
use crate::tracks::track_book::TrackBook;

/// The points a player has to spend on perks: those the levels of its tracks gave, less the costs
/// of the perks it learned (04-capabilities/progression.md, A track of players). State, sent to its
/// owner.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PlayerPoints(u32);

impl PlayerPoints {
    /// The points of a player as the match starts: those level 1 of each of `book`'s player
    /// tracks gives; none in a mode whose player tracks give no point.
    pub fn at_start(book: &TrackBook) -> Option<Self> {
        book.player_start_points().map(Self)
    }

    pub const fn get(self) -> u32 {
        self.0
    }

    /// Adds `points`, which levels reached on its tracks gave.
    pub const fn gain(&mut self, points: u32) {
        self.0 = self
            .0
            .checked_add(points)
            .expect("a player has no more points than its levels gave");
    }
}

impl PlayerPoints {
    /// Spends `cost`, at most what it has, on a perk.
    pub(crate) const fn spend(&mut self, cost: u32) {
        self.0 = self
            .0
            .checked_sub(cost)
            .expect("a player spends what it has");
    }
}

impl SimComponent for PlayerPoints {
    const NAME: &'static str = "progression.player_points";
    type Host = Player;

    // Held in a mode whose player tracks give points, at most what the levels of its tracks
    // gave. Its experience keeps its own rules, so the levels are ones the tracks have and their
    // points come to no more than the book's players' tracks give in all.
    fn check(&self, world: &World, entity: Entity) -> bool {
        let book = world.resource::<TrackBook>();
        let experience = world.get::<PlayerExperience>(entity);
        book.player_start_points().is_some()
            && experience.is_some_and(|experience| {
                let tracks = experience.get().iter();
                let given = tracks.map(|held| book.points_to(held.track, held.level));
                experience.check(world, entity) && self.0 <= given.sum()
            })
    }
}

impl Replication for PlayerPoints {
    const KIND: DataKind = DataKind::Progression;
    type Sending = SentOnChange;
}
