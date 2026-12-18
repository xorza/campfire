use std::num::NonZeroU8;

use bevy::math::Vec3;
use campfire_client_files::{DamageLook, StagePlace, StagePlay, StageWhen, TagWhen};
use campfire_math::Num;
use campfire_names::MatchNames;
use campfire_values::{Tag, TagSet};
use tracing::error;

use crate::view::effects::effect_book::{EffectBook, ListId};
use crate::view::float_num::FloatNum;
use crate::view::system_id::SystemId;

/// What a type's look plays by its unit's damage, each name resolved once (02-engine-core.md, A
/// look plays effects by its unit's damage): its stages, from the least hurt, and its spreads.
/// A node is named by its place among its look's damage nodes, which each look model places in
/// its scene.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DamagePlay {
    stages: Box<[StagePlays]>,
    spreads: Box<[SpreadPlay]>,
}

/// A stage: the share of its unit's most life above which it holds, none for the last, and its
/// effects.
#[derive(Debug, Clone, PartialEq)]
struct StagePlays {
    above: Option<Num>,
    effects: Box<[EffectPlay]>,
}

/// An effect of a stage: what it plays, where and when.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct EffectPlay {
    pub(crate) play: StagePlayed,
    pub(crate) at: PlayedAt,
    pub(crate) when: StageWhen,
}

/// What a stage's effect plays: a list, or a system that stands on its unit until its stage ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StagePlayed {
    List(ListId),
    System(SystemId),
}

/// Where a stage's effect plays: at an offset in its unit's drawing's frame; at the node of a
/// name; or at one drawn of the nodes of names, each model's in order up to the first it lacks;
/// each name by its place among the look's damage nodes.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum PlayedAt {
    Unit(Vec3),
    Node(usize),
    AnyOf(Box<[usize]>),
}

/// A system spread over the nodes of names, each model's in order up to the first it lacks: at
/// most `most` of it, each at a node drawn once, while its unit's tag passes its test, or always.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SpreadPlay {
    pub(crate) system: SystemId,
    pub(crate) nodes: Box<[usize]>,
    pub(crate) most: NonZeroU8,
    pub(crate) tag: Option<TagTest>,
}

/// A test of a unit's tag: that it holds it, or that it lacks it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TagTest {
    Holds(Tag),
    Lacks(Tag),
}

impl DamagePlay {
    /// The play of `look`, of `book`'s lists and systems and `names`' tags: an effect of a list or
    /// a system the book lacks plays not, nor a spread of either or of a tag of no name, each
    /// logged.
    pub(crate) fn of(look: &DamageLook, book: &EffectBook, names: &MatchNames) -> Self {
        let nodes = look.nodes();
        let node = |name: &String| {
            nodes
                .iter()
                .position(|known| *known == name.as_str())
                .expect("a look's damage nodes hold each name it plays at")
        };
        let stages = look.stages().iter().map(|stage| {
            let effects = stage.effects.iter().filter_map(|effect| {
                let play = match &effect.play {
                    StagePlay::List(name) => book.list_id(name).map(StagePlayed::List),
                    StagePlay::System(name) => book.id(name).map(StagePlayed::System),
                };
                let Some(play) = play else {
                    error!(?effect.play, "a look's damage plays what the effects lack");
                    return None;
                };
                let at = match &effect.at {
                    StagePlace::Unit(offset) => PlayedAt::Unit(Vec3::from(offset.map(Num::float))),
                    StagePlace::Node(name) => PlayedAt::Node(node(name)),
                    StagePlace::AnyOf(names) => PlayedAt::AnyOf(names.iter().map(node).collect()),
                };
                Some(EffectPlay {
                    play,
                    at,
                    when: effect.when,
                })
            });
            StagePlays {
                above: stage.above,
                effects: effects.collect(),
            }
        });
        let spreads = look.spreads().iter().filter_map(|spread| {
            let Some(system) = book.id(&spread.system) else {
                error!(system = %spread.system, "a look's spread is none of the effects'");
                return None;
            };
            let tag = |name: &str| {
                let found = names.named::<Tag>(name);
                if found.is_none() {
                    error!(tag = name, "a look's spread tests a tag of no name");
                }
                found
            };
            let tag = match &spread.tag {
                None => None,
                Some(TagWhen::Holds(name)) => Some(TagTest::Holds(tag(name.as_str())?)),
                Some(TagWhen::Lacks(name)) => Some(TagTest::Lacks(tag(name.as_str())?)),
            };
            Some(SpreadPlay {
                system,
                nodes: spread.nodes.iter().map(node).collect(),
                most: spread.most,
                tag,
            })
        });
        Self {
            stages: stages.collect(),
            spreads: spreads.collect(),
        }
    }

    /// The place of the stage of a unit of `life`, its current and its most: the first whose
    /// share its life is above, of the exact products, or the last below them all; the first
    /// for a unit of no life or no most.
    pub(crate) fn stage(&self, life: Option<[Num; 2]>) -> usize {
        let Some([current, max]) = life.filter(|[_, max]| *max > Num::ZERO) else {
            return 0;
        };
        let current = i128::from(current.to_bits()) << Num::FRAC_BITS;
        let above = |share: Num| current > i128::from(share.to_bits()) * i128::from(max.to_bits());
        let held = self
            .stages
            .iter()
            .position(|stage| stage.above.is_some_and(above));
        held.unwrap_or(self.stages.len() - 1)
    }

    /// The effects of the stage at `stage`.
    pub(crate) fn effects(&self, stage: usize) -> &[EffectPlay] {
        &self.stages[stage].effects
    }

    pub(crate) fn spreads(&self) -> &[SpreadPlay] {
        &self.spreads
    }

    /// The bits, by their places, of its spreads that run on a unit of `tags`.
    pub(crate) fn spreads_held(&self, tags: TagSet) -> u64 {
        let held = self.spreads.iter().map(|spread| match spread.tag {
            None => true,
            Some(TagTest::Holds(tag)) => tags.contains(tag),
            Some(TagTest::Lacks(tag)) => !tags.contains(tag),
        });
        (0..)
            .zip(held)
            .fold(0, |bits, (at, holds)| bits | (u64::from(holds) << at))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_units_stage_is_the_first_whose_share_its_life_is_above() {
        let share = |quarters: i64| Num::from_bits(Num::ONE.to_bits() * quarters / 4);
        let stage = |above| StagePlays {
            above,
            effects: Box::new([]),
        };
        let play = DamagePlay {
            stages: [Some(share(2)), Some(share(1)), Some(Num::ZERO), None]
                .map(stage)
                .into(),
            spreads: Box::new([]),
        };
        let of = |current: i64, max: i64| play.stage(Some([Num::int(current), Num::int(max)]));
        // Above half, whole; at half, damaged, as a share must be passed; at a quarter, really
        // damaged; at 0 and below, rubble.
        assert_eq!([of(8, 8), of(5, 8), of(4, 8), of(3, 8)], [0, 0, 1, 1]);
        assert_eq!([of(2, 8), of(1, 8), of(0, 8), of(-1, 8)], [2, 2, 3, 3]);
        // Of no life, or of a most of none, whole.
        assert_eq!([play.stage(None), of(0, 0)], [0, 0]);
    }
}
