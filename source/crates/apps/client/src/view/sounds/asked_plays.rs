use bevy::ecs::component::Component;
use bevy::math::Vec3;

use crate::view::effects::effect_book::SoundId;

/// The plays the mode's scripts and the announcer ask, each until its files load, as a speech's
/// load at its first play (02-engine-core.md, The effects load as the match starts, a speech and a
/// track at their first play): the oldest first, at most `MOST`, past which the oldest goes.
#[derive(Debug, Default)]
pub(super) struct AskedPlays(Vec<AskedPlay>);

/// A play asked: its sound, its place, none for one flat, and who asked it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct AskedPlay {
    pub(super) sound: SoundId,
    pub(super) at: Option<Vec3>,
    pub(super) by: AskedBy,
}

/// Who asked a play, which its entity keeps: the mode's scripts; their speech that plays alone,
/// while which no other speech is asked; or the announcer, who speaks while it plays
/// (02-engine-core.md, An announcement waits its turn).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AskedBy {
    Mode,
    ModeAlone,
    Announcer,
}

impl AskedPlays {
    const MOST: usize = 64;

    pub(super) fn ask(&mut self, ask: AskedPlay) {
        if self.0.len() == Self::MOST {
            self.0.remove(0);
        }
        self.0.push(ask);
    }

    pub(super) const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether `by` waits for one.
    pub(super) fn holds(&self, by: AskedBy) -> bool {
        self.0.iter().any(|ask| ask.by == by)
    }

    /// The sound of the speech alone that waits, none for none.
    pub(super) fn alone(&self) -> Option<SoundId> {
        let alone = self.0.iter().find(|ask| ask.by == AskedBy::ModeAlone);
        alone.map(|ask| ask.sound)
    }

    /// Lets go of each whose sound `goes`.
    pub(super) fn drop_where(&mut self, goes: impl Fn(SoundId) -> bool) {
        self.0.retain(|ask| !goes(ask.sound));
    }

    /// Moves each that does not wait, as `waits` tells, to `ready`, in their order.
    pub(super) fn take_ready(
        &mut self,
        ready: &mut Vec<AskedPlay>,
        mut waits: impl FnMut(SoundId) -> bool,
    ) {
        self.0.retain(|ask| {
            let waits = waits(ask.sound);
            if !waits {
                ready.push(*ask);
            }
            waits
        });
    }
}

#[cfg(test)]
pub(super) mod reach_in {
    use super::*;

    impl AskedPlays {
        pub(in crate::view::sounds) fn asks(&self) -> &[AskedPlay] {
            &self.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plays_asked_keep_the_newest_and_give_those_that_wait_for_nothing_in_order() {
        let ask = |at: usize, by| AskedPlay {
            sound: SoundId::at(at),
            at: None,
            by,
        };
        let mut asked = AskedPlays::default();
        assert!(asked.is_empty());
        assert_eq!(asked.alone(), None);
        asked.ask(ask(0, AskedBy::ModeAlone));
        assert_eq!(asked.alone(), Some(SoundId::at(0)));
        assert!(asked.holds(AskedBy::ModeAlone));
        assert!(!asked.holds(AskedBy::Announcer));
        // 64 past it: the first is gone.
        for at in 1..=AskedPlays::MOST {
            asked.ask(ask(at, AskedBy::Mode));
        }
        assert_eq!(asked.asks().len(), 64);
        assert_eq!(asked.alone(), None);
        // Those of an id past 4 stopped, the even ones of the rest wait.
        asked.drop_where(|sound| sound.index() > 4);
        let mut ready = Vec::new();
        asked.take_ready(&mut ready, |sound| sound.index() % 2 == 0);
        let of = |asks: &[AskedPlay]| asks.iter().map(|ask| ask.sound.index()).collect::<Vec<_>>();
        assert_eq!(of(&ready), [1, 3]);
        assert_eq!(of(asked.asks()), [2, 4]);
    }
}
