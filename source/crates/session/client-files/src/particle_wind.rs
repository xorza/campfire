use serde::{Deserialize, Serialize};

use crate::spread::Spread;

/// The wind a system's particles move on, as `Particle::doWindMotion` blows them: an angle on
/// the ground, from the `x` axis toward `−z`, counter-clockwise seen from above, drawn as the
/// system starts between a start drawn of `start` and an end drawn of `end`, which turns each
/// step by its `turn`; each particle, its `push` drawn as it is made, moves each step its push
/// along the angle while it stands within `full` of its system's place, a share of it falling to
/// none at `reach`, and none past it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParticleWind {
    pub turn: WindTurn,
    pub start: Spread,
    pub end: Spread,
    pub push: Spread,
    pub full: f32,
    pub reach: f32,
}

/// How a wind's angle turns each step (`ParticleSystem::updateWindMotion`): not at all; to and
/// fro between its start and its end, by `change` times the share of half their span its distance
/// from their middle leaves, at least `least`, its change, its start and its end drawn anew of
/// `changes`, `start` and `end` at each; or round, by `change`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum WindTurn {
    Still,
    PingPong {
        change: f32,
        changes: Spread,
        least: f32,
    },
    Circular {
        change: f32,
    },
}

impl ParticleWind {
    /// Whether each of its numbers is finite, and a wind to and fro starts before it ends, as
    /// its middle stands between them.
    pub(crate) const fn holds(&self) -> bool {
        let turn = match self.turn {
            WindTurn::Still => true,
            WindTurn::PingPong {
                change,
                changes,
                least,
            } => {
                change.is_finite()
                    && changes.is_finite()
                    && least.is_finite()
                    && self.start.high < self.end.low
            }
            WindTurn::Circular { change } => change.is_finite(),
        };
        turn && self.start.is_finite()
            && self.end.is_finite()
            && self.push.is_finite()
            && self.full.is_finite()
            && self.reach.is_finite()
    }
}
