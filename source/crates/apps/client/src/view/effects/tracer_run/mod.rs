use std::collections::VecDeque;

use bevy::color::{ColorToComponents, LinearRgba, Srgba};
use bevy::ecs::resource::Resource;
use bevy::math::Vec3;
use campfire_client_files::ListTracer;

use crate::view::effects::particle_quads::GroupQuads;
use crate::view::view_dice::ViewDice;

/// The tracers the effects shot toward their targets (effects-left.md, A tracer is a streak
/// toward the target), the oldest first, each moving and fading as `W3DTracerDraw` moves and
/// fades its line, and the quads they draw as.
#[derive(Resource, Debug)]
pub(crate) struct TracerRun {
    tracers: VecDeque<Tracer>,
    dice: ViewDice,
    quads: GroupQuads,
}

/// A tracer in flight: its file's, where it was shot from, the way it flies, its move a step,
/// the steps it ran and the steps it lives.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Tracer {
    spec: ListTracer,
    from: Vec3,
    way: Vec3,
    pace: f32,
    run: u32,
    life: u32,
}

/// Where the tracers draw from: the eye that sees them, and the share of a step past the last
/// that the frame stands at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct TracerView {
    pub(crate) eye: Vec3,
    pub(crate) fraction: f32,
}

impl TracerRun {
    /// The most tracers in flight, past which a new one ends the oldest.
    const MOST: usize = 1024;

    /// No tracer in flight, whose chances are drawn from `seed`.
    pub(crate) fn new(seed: u64) -> Self {
        Self {
            tracers: VecDeque::with_capacity(Self::MOST),
            dice: ViewDice::new(seed),
            quads: GroupQuads::default(),
        }
    }

    /// Shoots each of `tracers` from `from` toward `to`, in steps of `step` seconds, each by its
    /// chance (`TracerFXNugget::doFXPos`): it lives the steps it takes to fly from `from` until
    /// its far end reaches `to`, at least one, times its decay, rounded up; one of no step to
    /// live, or shot at its own place, which has no way to fly, flies none.
    pub(crate) fn shoot(&mut self, tracers: &[ListTracer], from: Vec3, to: Vec3, step: f32) {
        for &spec in tracers {
            if self.dice.share() >= spec.chance {
                continue;
            }
            let Some(way) = (to - from).try_normalize() else {
                continue;
            };
            let pace = spec.speed * step;
            let flight = from.distance(to) - spec.length;
            let steps = if flight >= 0.0 { flight / pace } else { 1.0 };
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a count of steps at least 0, which saturates past u32's, as a tracer of so \
                          long a life lives for ever"
            )]
            let life = (steps * spec.decay).ceil() as u32;
            if life == 0 {
                continue;
            }
            if self.tracers.len() >= Self::MOST {
                self.tracers.pop_front();
            }
            self.tracers.push_back(Tracer {
                spec,
                from,
                way,
                pace,
                run: 0,
                life,
            });
        }
    }

    /// Steps each tracer, ending those that ran their life.
    pub(crate) fn step(&mut self) {
        for tracer in &mut self.tracers {
            tracer.run += 1;
        }
        self.tracers.retain(|tracer| tracer.run < tracer.life);
    }

    /// Writes the quads of its tracers seen from `view`'s eye at its share of a step: each a
    /// strip its length along its way and its width across, facing the eye, its near end its
    /// steps run times its pace from where it was shot, of its color, its alpha the part of its
    /// life left (`W3DTracerDraw::doDrawModule`, which moves its line its pace each draw and
    /// takes the alpha left over the frames left).
    #[expect(
        clippy::cast_precision_loss,
        reason = "a tracer's steps are far below 2²⁴, which an f32 holds whole"
    )]
    pub(crate) fn build(&mut self, view: TracerView) {
        let quads = &mut self.quads;
        quads.positions.clear();
        quads.uvs.clear();
        quads.colors.clear();
        quads.indices.clear();
        for tracer in &self.tracers {
            let run = tracer.run as f32 + view.fraction;
            let near = tracer.from + tracer.way * (tracer.pace * run);
            let far = near + tracer.way * tracer.spec.length;
            let alpha = ((tracer.life as f32 - run) / tracer.life as f32).clamp(0.0, 1.0);
            let [red, green, blue] = tracer.spec.color;
            let color = LinearRgba::from(Srgba::new(red, green, blue, alpha)).to_f32_array();
            let first = u32::try_from(quads.positions.len()).expect("the vertices fit u32");
            for (point, v) in [(near, 0.0), (far, 1.0)] {
                let side = tracer.way.cross(view.eye - point).normalize_or_zero()
                    * (tracer.spec.width * 0.5);
                for (end, u) in [(point - side, 0.0), (point + side, 1.0)] {
                    quads.positions.push(end.to_array());
                    quads.uvs.push([u, v]);
                    quads.colors.push(color);
                }
            }
            let [right, next_left, next_right] = [first + 1, first + 2, first + 3];
            quads
                .indices
                .extend_from_slice(&[first, right, next_left, next_left, right, next_right]);
        }
    }

    /// Its quads, which its mesh takes and gives its last build's for.
    pub(crate) const fn quads_mut(&mut self) -> &mut GroupQuads {
        &mut self.quads
    }
}

#[cfg(test)]
pub(crate) mod reach_in {
    use crate::view::effects::tracer_run::TracerRun;

    impl TracerRun {
        /// The steps each tracer in flight ran and lives, the oldest first.
        pub(crate) fn lives(&self) -> Vec<[u32; 2]> {
            let lives = self.tracers.iter().map(|tracer| [tracer.run, tracer.life]);
            lives.collect()
        }
    }
}

#[cfg(test)]
mod tests;
