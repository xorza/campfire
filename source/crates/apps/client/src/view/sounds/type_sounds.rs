use std::time::Duration;

use campfire_client_files::{LifeShare, SoundLoops, SoundWhen, UnitSound};
use campfire_common::DeclaredName;
use campfire_names::MatchNames;
use campfire_values::{Tag, TagSet};
use tracing::error;

use crate::view::effects::effect_book::{EffectBook, SoundId};

/// Each unit type's sounds, as its look names them, resolved once at the load (02-engine-core.md, A
/// unit's sound follows what it does): all of them, each type's after the one before, and where
/// each type's start, by the type's index, with their end past the last.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct TypeSounds {
    sounds: Vec<TypeSound>,
    starts: Vec<u32>,
}

/// A type's sound: its id, when it holds, the life it holds within, any for none, and how it
/// plays.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct TypeSound {
    pub(super) sound: SoundId,
    pub(super) test: SoundTest,
    pub(super) life: Option<LifeShare>,
    pub(super) play: UnitPlay,
}

/// When a type's sound holds, as its `SoundWhen` says, its time and its tags resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SoundTest {
    Lives,
    Dead,
    Walks,
    Moves { still: Duration, tags: TagSet },
    Turns,
    Tags(TagSet),
    Hauls,
    Departs { before: Duration },
    PassesPoint,
}

/// How a unit's sound plays as it holds: held while it holds, of a sound that loops while held, or
/// once as it starts to hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum UnitPlay {
    Held,
    Once,
}

impl TypeSounds {
    /// The most sounds a type has, one for each bit a unit's sounds hold.
    pub(super) const MOST: usize = 64;

    /// The sounds of each type of `types`, in their order, each its look's, none for a type of no
    /// look: each by its id in `book`, its tags by their names in `names`; a sound the book lacks,
    /// a tag of no name, and a sound past the most a type has, are logged and left out.
    pub(super) fn of<'a>(
        types: impl Iterator<Item = (&'a str, Option<&'a [UnitSound]>)>,
        book: &EffectBook,
        names: &MatchNames,
    ) -> Self {
        let mut sounds = Vec::new();
        let mut starts = Vec::new();
        for (look, unit_sounds) in types {
            starts.push(Self::index(sounds.len()));
            let start = sounds.len();
            for unit_sound in unit_sounds.unwrap_or_default() {
                let Some(sound) = book.sound_id(&unit_sound.sound) else {
                    let sound = unit_sound.sound.as_str();
                    error!(
                        look,
                        sound, "a look's sound names no sound of the effects file"
                    );
                    continue;
                };
                if sounds.len() - start == Self::MOST {
                    error!(
                        look,
                        most = Self::MOST,
                        "a look names more sounds than a type has"
                    );
                    break;
                }
                let tags = |tags: &[DeclaredName]| -> TagSet {
                    let tag = |name: &DeclaredName| {
                        let tag = names.named::<Tag>(name.as_str());
                        if tag.is_none() {
                            let tag = name.as_str();
                            error!(look, tag, "a look's sound names a tag of no name");
                        }
                        tag
                    };
                    tags.iter().filter_map(tag).collect()
                };
                let test = match &unit_sound.when {
                    SoundWhen::Lives => SoundTest::Lives,
                    SoundWhen::Dead => SoundTest::Dead,
                    SoundWhen::Walks => SoundTest::Walks,
                    SoundWhen::Moves {
                        still_ms,
                        tags: named,
                    } => SoundTest::Moves {
                        still: Duration::from_millis(u64::from(*still_ms)),
                        tags: tags(named),
                    },
                    SoundWhen::Turns => SoundTest::Turns,
                    SoundWhen::Tags { tags: named } => SoundTest::Tags(tags(named)),
                    SoundWhen::Hauls => SoundTest::Hauls,
                    SoundWhen::Departs { before_ms } => SoundTest::Departs {
                        before: Duration::from_millis(u64::from(*before_ms)),
                    },
                    SoundWhen::PassesPoint => SoundTest::PassesPoint,
                };
                let play = match book.sound(sound).loops {
                    SoundLoops::Held => UnitPlay::Held,
                    SoundLoops::Times(_) => UnitPlay::Once,
                };
                sounds.push(TypeSound {
                    sound,
                    test,
                    life: unit_sound.life,
                    play,
                });
            }
        }
        starts.push(Self::index(sounds.len()));
        Self { sounds, starts }
    }

    /// The sounds of the type at `at`, none past the types it holds.
    pub(super) fn of_type(&self, at: usize) -> &[TypeSound] {
        let run = self.starts.get(at).zip(self.starts.get(at + 1));
        run.map_or(&[], |(&start, &end)| {
            &self.sounds[usize::try_from(start).expect("a start within the sounds")
                ..usize::try_from(end).expect("an end within the sounds")]
        })
    }

    /// The index of a type's start at `count` sounds.
    fn index(count: usize) -> u32 {
        u32::try_from(count).expect("fewer sounds than a u32 counts")
    }
}
