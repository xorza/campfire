use std::collections::BTreeMap;
use std::num::NonZeroUsize;

use bevy::ecs::lifecycle::Add;
use bevy::ecs::observer::On;
use bevy::ecs::query::{Allow, With};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Query, ResMut};
use campfire_client_files::{AnnounceWhen, Announcer, Whose};
use campfire_combat::Demise;
use campfire_common::{DeclaredName, Tick};
use campfire_names::MatchNames;
use campfire_sim::{MatchRate, Unpredicted};
use campfire_units::{Dead, Owner};
use campfire_values::{ActionId, PackageIndex, Tag, TagSet, UnitTags};
use tracing::error;

use crate::own_player::OwnPlayer;
use crate::view::drawing::Drawing;
use crate::view::effects::effect_book::{EffectBook, SoundId};
use crate::view::sounds::announcer_queue::{AnnounceTimes, AnnouncerQueue, QueueStep};
use crate::view::sounds::timer_watch::{MomentKind, PlayerTimers, TimerWatch};
use crate::view::view_dice::ViewDice;

/// The match's announcer, resolved once at the load (02-engine-core.md, An announcer tells the
/// player's events): its choice, each announcement's test, times and voices, each voice by the
/// value of the choice it is of; the value the player holds, once known; the queue and the watch
/// of the public cooldowns; what was due, attacked and lost since the queue last stepped, and the
/// tick it stepped at; and the sound the announcer asks to play, which the play takes.
#[derive(Resource, Debug)]
pub(super) struct MatchAnnouncer {
    choice: DeclaredName,
    tests: Vec<AnnounceTest>,
    times: Vec<AnnounceTimes>,
    voices: Vec<BTreeMap<DeclaredName, Vec<SoundId>>>,
    value: Option<DeclaredName>,
    queue: AnnouncerQueue,
    watch: TimerWatch,
    due: u64,
    attacked: TagSet,
    lost: TagSet,
    stepped: Option<Tick>,
    asked: Option<SoundId>,
}

/// What a frame tells the announcer: its tick, the match's rate, whether the player's power is
/// short, whether an announcement speaks still, and every player's public cooldowns.
#[derive(Debug)]
pub(super) struct AnnounceFrame<I> {
    pub(super) now: Tick,
    pub(super) rate: MatchRate,
    pub(super) short: bool,
    pub(super) speaking: bool,
    pub(super) timers: I,
}

/// An announcement's event, its names resolved: an attack or a death of a unit of any of its tags,
/// the player's power short, or a public cooldown's moment of any of its actions, of whose it is.
#[derive(Debug, Clone, PartialEq, Eq)]
enum AnnounceTest {
    Attacked(TagSet),
    Lost(TagSet),
    PowerShort,
    Timer {
        kind: MomentKind,
        actions: Vec<ActionId>,
        whose: Whose,
    },
}

/// What a death reads of its unit: its owner, its tags and how it died.
type LostParts = (&'static Owner, &'static UnitTags, Option<&'static Demise>);

impl MatchAnnouncer {
    /// The announcer of `announcer`, its sounds by their ids in `book`, its tags and actions by
    /// their names in `names`; a sound, a tag or an action of no name is logged and left out.
    pub(super) fn of(announcer: &Announcer, book: &EffectBook, names: &MatchNames) -> Self {
        let count = announcer.announcements.len();
        let mut tests = Vec::with_capacity(count);
        let mut times = Vec::with_capacity(count);
        let mut voices = Vec::with_capacity(count);
        let tags = |tags: &[DeclaredName]| -> TagSet {
            let tag = |name: &DeclaredName| {
                let tag = names.named::<Tag>(name.as_str());
                if tag.is_none() {
                    error!(
                        tag = name.as_str(),
                        "an announcement names a tag of no name"
                    );
                }
                tag
            };
            tags.iter().filter_map(tag).collect()
        };
        let timer = |kind, actions: &[DeclaredName], whose| {
            let action = |name: &DeclaredName| {
                let action = names.named::<ActionId>((PackageIndex::MODE, name.as_str()));
                if action.is_none() {
                    let action = name.as_str();
                    error!(action, "an announcement names an action of no name");
                }
                action
            };
            let actions = actions.iter().filter_map(action).collect();
            AnnounceTest::Timer {
                kind,
                actions,
                whose,
            }
        };
        for announcement in &announcer.announcements {
            tests.push(match &announcement.when {
                AnnounceWhen::Attacked { tags: named } => AnnounceTest::Attacked(tags(named)),
                AnnounceWhen::Lost { tags: named } => AnnounceTest::Lost(tags(named)),
                AnnounceWhen::PowerShort => AnnounceTest::PowerShort,
                AnnounceWhen::TimerCame { actions, whose } => {
                    timer(MomentKind::Came, actions, *whose)
                }
                AnnounceWhen::TimerUsed { actions, whose } => {
                    timer(MomentKind::Used, actions, *whose)
                }
                AnnounceWhen::TimerReady { actions, whose } => {
                    timer(MomentKind::Ready, actions, *whose)
                }
            });
            times.push(AnnounceTimes {
                priority: announcement.priority,
                pause_ms: announcement.pause_ms,
                expiry_ms: announcement.expiry_ms,
            });
            let sound = |name: &DeclaredName| {
                let id = book.sound_id(name);
                if id.is_none() {
                    let sound = name.as_str();
                    error!(
                        sound,
                        "an announcement's voice names no sound of the effects file"
                    );
                }
                id
            };
            voices.push(
                (announcement.voices.iter())
                    .map(|(value, sounds)| {
                        (value.clone(), sounds.iter().filter_map(sound).collect())
                    })
                    .collect(),
            );
        }
        Self {
            choice: announcer.choice.clone(),
            tests,
            times,
            voices,
            value: None,
            queue: AnnouncerQueue::new(count),
            watch: TimerWatch::new(),
            due: 0,
            attacked: TagSet::NONE,
            lost: TagSet::NONE,
            stepped: None,
            asked: None,
        }
    }

    /// The mode's choice whose value names the voice.
    pub(super) const fn choice(&self) -> &DeclaredName {
        &self.choice
    }

    /// Whether it knows the value of the player's voice.
    pub(super) const fn is_voiced(&self) -> bool {
        self.value.is_some()
    }

    /// Takes `value` as the value the player holds of its choice.
    pub(super) fn voice(&mut self, value: DeclaredName) {
        self.value = Some(value);
    }

    /// Takes an attack the minimap marked on a unit of the player's of `tags`.
    pub(super) const fn attacked(&mut self, tags: TagSet) {
        self.attacked = self.attacked.union(tags);
    }

    /// Takes the death of the unit that `Dead` reached, of the player's and drawn before, as one
    /// that reaches the client dead died unseen, but one its own damage killed, as
    /// `Object::onDie` tells no death of its own source (02-engine-core.md, An announcement tells
    /// what its player's client sees).
    pub(super) fn lose(
        added: On<'_, '_, Add<Dead>>,
        own: OwnPlayer<'_, '_>,
        units: Query<'_, '_, LostParts, (With<Drawing>, Allow<Unpredicted>)>,
        announcer: Option<ResMut<'_, Self>>,
    ) {
        let (Some(mut announcer), Ok((owner, tags, demise))) = (announcer, units.get(added.entity))
        else {
            return;
        };
        let by_itself = demise.is_some_and(|demise| demise.by_itself);
        if Some(owner.player_slot()) == own.player_slot() && !by_itself {
            announcer.lost = announcer.lost.union(tags.tags);
        }
    }

    /// Takes `frame`: watches the cooldowns, and marks due each announcement its events meet since
    /// the last step; once the tick moved on, steps the queue of what was due, and asks a sound of
    /// the voice of the one told, drawn by `dice`, of none for a value of no voice.
    pub(super) fn hear<'a>(
        &mut self,
        frame: AnnounceFrame<impl IntoIterator<Item = PlayerTimers<'a>>>,
        dice: &mut ViewDice,
    ) {
        self.watch.step(frame.now, frame.timers);
        let moments = self.watch.moments();
        for (at, test) in self.tests.iter().enumerate() {
            let met = match test {
                AnnounceTest::Attacked(tags) => self.attacked.meets(*tags),
                AnnounceTest::Lost(tags) => self.lost.meets(*tags),
                AnnounceTest::PowerShort => frame.short,
                AnnounceTest::Timer {
                    kind,
                    actions,
                    whose,
                } => moments.iter().any(|moment| {
                    moment.kind == *kind
                        && moment.whose == *whose
                        && actions.contains(&moment.action)
                }),
            };
            if met {
                self.due |= 1 << at;
            }
        }
        self.attacked = TagSet::NONE;
        self.lost = TagSet::NONE;
        if self.stepped == Some(frame.now) {
            return;
        }
        self.stepped = Some(frame.now);
        let step = QueueStep {
            now: frame.now,
            rate: frame.rate,
            due: std::mem::take(&mut self.due),
            speaking: frame.speaking,
        };
        let Some(told) = self.queue.step(&self.times, step) else {
            return;
        };
        let Some(voice) = (self.value.as_ref()).and_then(|value| self.voices[told].get(value))
        else {
            return;
        };
        let Some(count) = NonZeroUsize::new(voice.len()) else {
            return;
        };
        self.asked = Some(voice[dice.below(count)]);
    }

    /// The sound the announcer asks to play, which the take empties.
    pub(super) const fn take_asked(&mut self) -> Option<SoundId> {
        self.asked.take()
    }
}

#[cfg(test)]
mod tests;
