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

use crate::caption_id::CaptionId;

/// The caption the mode's scripts last showed every player, on the match's entity, in place of any
/// before it (03-game-scripting.md, A caption is the match's): its text, since when, and how long
/// it stands. It comes with the first, so a match of none holds none.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchCaption {
    pub caption: CaptionId,
    pub since: Tick,
    pub lasts: Ticks,
}

impl SimComponent for MatchCaption {
    const NAME: &'static str = "mode.caption";
    type Host = MatchEntity;

    // A caption of the mode's.
    fn check(&self, world: &World, _: Entity) -> bool {
        let captions = world.resource::<MatchNames>().count::<CaptionId>();
        self.caption.index() < captions
    }
}

impl Replication for MatchCaption {
    const KIND: DataKind = DataKind::Match;
    type Sending = SentOnChange;
}
