use campfire_common::DeclaredName;
use serde::{Deserialize, Serialize};

use crate::condition_test::LifeShare;

/// A sound a unit of a type plays by what it does, by its name in the effects file
/// (02-engine-core.md, A unit's sound follows what it does): while `when` holds of its unit, and
/// its life lies within `life`, of any life for none; a sound that loops while held is held as
/// long, and any other plays once as it starts to hold, following its unit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnitSound {
    pub sound: DeclaredName,
    pub when: SoundWhen,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub life: Option<LifeShare>,
}

/// When a unit's sound holds: while it lives; while it is dead and kept; while it lives and walks
/// to a destination, from each walk's start, of a life its share tested as the walk started
/// (02-engine-core.md, A walk's sound is picked as it starts); while it lives and its place moved
/// within the last `still_ms` milliseconds, or it holds one of `tags`; while it lives and its
/// turret turned within the last two ticks (02-engine-core.md, A turret turns for two ticks); or
/// while it lives and holds one of `tags`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum SoundWhen {
    Lives,
    Dead,
    Walks,
    Moves {
        still_ms: u32,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        tags: Vec<DeclaredName>,
    },
    Turns,
    Tags {
        tags: Vec<DeclaredName>,
    },
}
