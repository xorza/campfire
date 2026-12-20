use std::time::Duration;

use bevy::ecs::component::Component;
use campfire_math::Num;
use campfire_navigation::RailBook;
use campfire_sim::Position;
use campfire_units::WalkGoal;
use campfire_values::TagSet;

use crate::view::effects::effect_book::SoundId;
use crate::view::sounds::type_sounds::{SoundTest, TypeSound, UnitPlay};

/// On the root of the drawing of a unit of a type of sounds (02-engine-core.md, A unit's sound
/// follows what it does): its type's index; the sounds of its type that held at its last step, by
/// their bits; its walk's goal; its turret's aim, its angle and its pitch, and when it last
/// turned; its place and when it last moved; and a railcar's rail and front; each as its last step
/// saw it.
#[derive(Component, Debug, Clone, PartialEq)]
pub(super) struct UnitSoundState {
    type_at: usize,
    holding: u64,
    goal: Option<WalkGoal>,
    aim: Option<[Num; 2]>,
    turned: Option<Duration>,
    place: Option<Position>,
    moved: Option<Duration>,
    front: Option<RailFront>,
}

/// What a unit holds that its sounds test at a step: the time of the view's clock, and how long a
/// turret turns past its last turn; whether it is dead; its life and its most life, none for a
/// unit of no life; its tags; its walk's goal, none while it stands; its turret's aim, none for a
/// unit of no turret; its place; and a railcar's run, none for a unit on no rail.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct SoundFacts {
    pub(super) now: Duration,
    pub(super) turning: Duration,
    pub(super) dead: bool,
    pub(super) life: Option<[Num; 2]>,
    pub(super) tags: TagSet,
    pub(super) goal: Option<WalkGoal>,
    pub(super) aim: Option<[Num; 2]>,
    pub(super) place: Position,
    pub(super) rail: Option<RailFacts>,
}

/// What a railcar's sounds test of its run: its front on its rail; whether its engine drives it
/// on; and, while its engine waits at a stop, how long of its wait is left, none once it is over.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct RailFacts {
    pub(super) front: RailFront,
    pub(super) hauls: bool,
    pub(super) wait_left: Option<Duration>,
}

/// Where a railcar's front lies: the place of its rail line in the map's list, and how far along
/// it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct RailFront {
    pub(super) rail: u32,
    pub(super) along: Num,
}

/// A play a unit's sound asks at a step: its sound's id, and how it plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct UnitAsk {
    pub(super) sound: SoundId,
    pub(super) play: UnitPlay,
}

impl UnitSoundState {
    /// The state of a unit of the type at `type_at`, before its first step, holding no sound.
    pub(super) const fn new(type_at: usize) -> Self {
        Self {
            type_at,
            holding: 0,
            goal: None,
            aim: None,
            turned: None,
            place: None,
            moved: None,
            front: None,
        }
    }

    pub(super) const fn type_at(&self) -> usize {
        self.type_at
    }

    /// Steps its unit's sounds `sounds`, its type's, by `facts`, pushing to `asks` a held sound
    /// that holds, and a sound played once that starts to hold: one that held not before, or a
    /// walk's that holds of a walk that starts, as its unit takes a goal at its first step, or
    /// one other than its last (02-engine-core.md, A walk's sound is picked as it starts); a
    /// railcar's front passes a point of `rails` from its last step's place on the same rail.
    pub(super) fn step(
        &mut self,
        sounds: &[TypeSound],
        (facts, rails): (SoundFacts, &RailBook),
        asks: &mut Vec<UnitAsk>,
    ) {
        debug_assert!(sounds.len() <= u64::BITS as usize, "a bit for each sound");
        let now = facts.now;
        if self.place.is_some_and(|place| place != facts.place) {
            self.moved = Some(now);
        }
        self.place = Some(facts.place);
        if self.aim.is_some_and(|aim| Some(aim) != facts.aim) {
            self.turned = Some(now);
        }
        self.aim = facts.aim;
        let walk_starts = match (self.goal, facts.goal) {
            (_, None) => false,
            (None, Some(_)) => true,
            (Some(last), Some(goal)) => !Self::same_walk(last, goal),
        };
        self.goal = facts.goal;
        let front = facts.rail.map(|rail| rail.front);
        let passes_point = match (self.front, front) {
            (Some(last), Some(front)) if last.rail == front.rail => (rails.line(front.rail))
                .is_some_and(|line| line.passes_point(last.along, front.along)),
            _ => false,
        };
        self.front = front;
        let alive = !facts.dead;
        let within = |since: Option<Duration>, most: Duration| {
            since.is_some_and(|since| now.saturating_sub(since) <= most)
        };
        let mut holding = 0;
        for (at, sound) in sounds.iter().enumerate() {
            let bit = 1 << at;
            let held = self.holding & bit != 0;
            let in_life = sound.life.is_none_or(|share| {
                facts
                    .life
                    .is_some_and(|[life, most]| share.holds(life, most))
            });
            let tested = match sound.test {
                SoundTest::Lives => alive,
                SoundTest::Dead => facts.dead,
                SoundTest::Walks => alive && facts.goal.is_some(),
                SoundTest::Moves { still, tags } => {
                    alive && (within(self.moved, still) || facts.tags.meets(tags))
                }
                SoundTest::Turns => alive && within(self.turned, facts.turning),
                SoundTest::Tags(tags) => alive && facts.tags.meets(tags),
                SoundTest::Hauls => alive && facts.rail.is_some_and(|rail| rail.hauls),
                SoundTest::Departs { before } => {
                    let left = facts.rail.and_then(|rail| rail.wait_left);
                    alive && left.is_some_and(|left| left <= before)
                }
                SoundTest::PassesPoint => alive && passes_point,
            };
            let walk = sound.test == SoundTest::Walks;
            // A walk's life is the one it started at.
            let holds = tested && if walk && !walk_starts { held } else { in_life };
            let starts = holds && (!held || (walk && walk_starts));
            if holds {
                holding |= bit;
            }
            let asked = match sound.play {
                UnitPlay::Held => holds,
                UnitPlay::Once => starts,
            };
            if asked {
                asks.push(UnitAsk {
                    sound: sound.sound,
                    play: sound.play,
                });
            }
        }
        self.holding = holding;
    }

    /// Whether the goal `goal` is the walk of `last`, as navigation moves a walk into a unit as
    /// the unit moves: to the same point, or into the same unit.
    fn same_walk(last: WalkGoal, goal: WalkGoal) -> bool {
        match (last, goal) {
            (WalkGoal::Point(last), WalkGoal::Point(goal)) => last == goal,
            (WalkGoal::Into { unit: last, .. }, WalkGoal::Into { unit: goal, .. }) => last == goal,
            _ => false,
        }
    }
}
