use std::collections::BTreeMap;
use std::num::NonZeroU32;

use campfire_common::DeclaredName;
use serde::{Deserialize, Serialize};

use crate::error::SoundFileError;

/// What tells the player of its match's events, as Zero Hour's EVA speaks (02-engine-core.md, An
/// announcer tells the player's events): the mode's choice whose pick of the player's own names
/// its voice, and its announcements, at most `MOST`, in the order each frame checks them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Announcer {
    pub choice: DeclaredName,
    pub announcements: Vec<Announcement>,
}

/// An announcement: the event it tells; its priority, the one of the highest playing first, the
/// first of them in order of equals; how long after it played it is not told again, in
/// milliseconds; how long it waits to be told while another speaks before it is dropped, none
/// for as long as it takes; and the sounds of each value of the announcer's choice, one drawn as
/// it plays, a value of none saying nothing (02-engine-core.md, An announcement waits its turn).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Announcement {
    pub when: AnnounceWhen,
    pub priority: NonZeroU32,
    pub pause_ms: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expiry_ms: Option<u32>,
    pub voices: BTreeMap<DeclaredName, Vec<DeclaredName>>,
}

/// The event an announcement tells (02-engine-core.md, An announcement tells what its player's
/// client sees): an attack on a unit of the player's of any of `tags` that the minimap marks;
/// the death of a unit of the player's of any of `tags`, but one its own damage killed; the
/// player's power short; or, of a public cooldown of one of `actions` of a player `whose`, its
/// coming to the player, its start, or its end.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum AnnounceWhen {
    Attacked {
        tags: Vec<DeclaredName>,
    },
    Lost {
        tags: Vec<DeclaredName>,
    },
    PowerShort,
    TimerCame {
        actions: Vec<DeclaredName>,
        whose: Whose,
    },
    TimerUsed {
        actions: Vec<DeclaredName>,
        whose: Whose,
    },
    TimerReady {
        actions: Vec<DeclaredName>,
        whose: Whose,
    },
}

/// Whose a public cooldown is, as the player regards its holder: the player's own, an ally's, a
/// neutral player's counted as an ally's as Zero Hour counts them, or an enemy's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Whose {
    Own,
    Ally,
    Enemy,
}

impl Announcer {
    /// The most announcements an announcer holds.
    pub const MOST: usize = 64;

    /// Whether it holds: at most `MOST` announcements, each of a test of a tag or an action at
    /// least, and each voice of a sound at least.
    pub fn check(&self) -> Result<(), SoundFileError> {
        if self.announcements.len() > Self::MOST {
            return Err(SoundFileError::Announcements(self.announcements.len()));
        }
        for (at, announcement) in self.announcements.iter().enumerate() {
            let names = match &announcement.when {
                AnnounceWhen::Attacked { tags } | AnnounceWhen::Lost { tags } => Some(tags),
                AnnounceWhen::PowerShort => None,
                AnnounceWhen::TimerCame { actions, .. }
                | AnnounceWhen::TimerUsed { actions, .. }
                | AnnounceWhen::TimerReady { actions, .. } => Some(actions),
            };
            if names.is_some_and(Vec::is_empty) {
                return Err(SoundFileError::Untested(at));
            }
            if announcement.voices.values().any(Vec::is_empty) {
                return Err(SoundFileError::Voiceless(at));
            }
        }
        Ok(())
    }
}
