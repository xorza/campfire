use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_common::{Tick, Ticks};
use campfire_names::MatchNames;
use campfire_players::MatchEntity;
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentOnChange};
use campfire_values::NameId;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::mode_music_id::ModeMusicId;

/// The match's music as the mode's scripts last set it, on the match's entity, in place of the
/// playlist each client plays of its own (03-game-scripting.md, A mode's scripts may set the
/// music): the piece that plays again and again, none for silence, since when, over how long it
/// rises, and over how long what played before it falls. It comes with the first the scripts set,
/// so a match of none holds none.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchMusic {
    pub music: Option<ModeMusicId>,
    pub since: Tick,
    pub rise: Ticks,
    pub fall: Ticks,
}

impl SimComponent for MatchMusic {
    const NAME: &'static str = "mode.music";
    type Host = MatchEntity;

    // A piece of the mode's.
    fn check(&self, world: &World, _: Entity) -> bool {
        let count = world.resource::<MatchNames>().count::<ModeMusicId>();
        self.music.is_none_or(|music| music.index() < count)
    }
}

impl Replication for MatchMusic {
    const KIND: DataKind = DataKind::Match;
    type Sending = SentOnChange;
}
