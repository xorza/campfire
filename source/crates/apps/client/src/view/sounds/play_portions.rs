use std::num::NonZeroUsize;
use std::time::Duration;

use campfire_client_files::{SoundEvent, SoundLoops, SoundPick};

use crate::view::sounds::file_pick::FilePick;
use crate::view::view_dice::ViewDice;

/// What a play plays, one portion after another, as `MilesAudioManager::notifyOfAudioCompletion`
/// steps a play (02-engine-core.md, A play is its portions): a wait of its delay, its attack drawn,
/// its files, each after a wait of its delay but the first, while its loops last and no stop came,
/// and its decay drawn. A stop as it waits before its first portion ends it; one after ends its
/// loops once a file played, its decay still to play.
#[derive(Debug, Clone)]
pub(super) struct PlayPortions {
    stage: Stage,
    counts: PortionCounts,
    first: usize,
    pick: FilePick,
    order: SoundPick,
    /// The files left to play, none for as long as no stop comes.
    left: Option<u16>,
    delay_ms: [u32; 2],
    dice: ViewDice,
}

/// How many files a play's event holds: its own, at least one, its attack's and its decay's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PortionCounts {
    files: NonZeroUsize,
    attack: usize,
    decay: usize,
}

/// What a play drew as it started: its first file, its loops, which a play no holder holds plays
/// once for a loop that lasts while held, and the dice of its later draws.
#[derive(Debug, Clone)]
pub(super) struct PlayDraw {
    pub(super) first: usize,
    pub(super) loops: SoundLoops,
    pub(super) dice: ViewDice,
}

/// A play's next portion: a silence, or a file of its attack, its own or its decay, by its place
/// among them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Portion {
    Wait(Duration),
    Attack(usize),
    File(usize),
    Decay(usize),
}

/// Where a play stands: before its first portion, before its attack, among its files, waiting or
/// not, and how many it played, before its decay, or done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Start,
    Attack,
    Files { played: u32, waited: bool },
    Decay,
    Done,
}

impl PlayPortions {
    /// The portions of a play of `event` as `draw` drew it: its next files drawn after its first
    /// by its pick, its waits of its delay.
    pub(super) fn new(event: &SoundEvent, draw: PlayDraw) -> Self {
        let files = NonZeroUsize::new(event.files.len()).expect("an event of a file at least");
        debug_assert!(draw.first < files.get(), "a first file among the files");
        let [soonest, latest] = event.delay_ms;
        debug_assert!(soonest <= latest, "a delay's range in order");
        Self {
            stage: Stage::Start,
            counts: PortionCounts {
                files,
                attack: event.attack.len(),
                decay: event.decay.len(),
            },
            first: draw.first,
            pick: FilePick {
                last: Some(draw.first),
            },
            order: event.pick,
            left: match draw.loops {
                SoundLoops::Times(times) => Some(times.get()),
                SoundLoops::Held => None,
            },
            delay_ms: event.delay_ms,
            dice: draw.dice,
        }
    }

    /// The portion after the one that ended, none once the play is done; `stopped` whether a stop
    /// came.
    pub(super) fn next(&mut self, stopped: bool) -> Option<Portion> {
        loop {
            match self.stage {
                Stage::Start => {
                    self.stage = Stage::Attack;
                    if let Some(wait) = self.wait() {
                        return Some(Portion::Wait(wait));
                    }
                }
                Stage::Attack if stopped => self.stage = Stage::Done,
                Stage::Attack => {
                    self.stage = Stage::Files {
                        played: 0,
                        waited: false,
                    };
                    if let Some(at) = self.draw(self.counts.attack) {
                        return Some(Portion::Attack(at));
                    }
                }
                Stage::Files { played, waited } => {
                    let ended = self.left == Some(0) || stopped;
                    if played > 0 && ended {
                        self.stage = Stage::Decay;
                    } else if played > 0 && !waited {
                        self.stage = Stage::Files {
                            played,
                            waited: true,
                        };
                        if let Some(wait) = self.wait() {
                            return Some(Portion::Wait(wait));
                        }
                    } else {
                        self.stage = Stage::Files {
                            played: played.saturating_add(1),
                            waited: false,
                        };
                        if let Some(left) = &mut self.left {
                            *left -= 1;
                        }
                        let at = if played == 0 {
                            self.first
                        } else {
                            let count = self.counts.files;
                            let drawn = self.dice.below(count);
                            self.pick.next(self.order, count.get(), drawn)
                        };
                        return Some(Portion::File(at));
                    }
                }
                Stage::Decay => {
                    self.stage = Stage::Done;
                    if let Some(at) = self.draw(self.counts.decay) {
                        return Some(Portion::Decay(at));
                    }
                }
                Stage::Done => return None,
            }
        }
    }

    /// A wait of the delay drawn, none for none.
    fn wait(&mut self) -> Option<Duration> {
        let [soonest, latest] = self.delay_ms;
        let span = usize::try_from(latest - soonest).expect("a u32 fits usize") + 1;
        let span = NonZeroUsize::new(span).expect("a span of a delay at least");
        let drawn = u32::try_from(self.dice.below(span)).expect("a draw below a u32's span");
        let ms = soonest + drawn;
        (ms > 0).then(|| Duration::from_millis(u64::from(ms)))
    }

    /// A place drawn among `count`, none of none.
    fn draw(&mut self, count: usize) -> Option<usize> {
        NonZeroUsize::new(count).map(|count| self.dice.below(count))
    }
}
