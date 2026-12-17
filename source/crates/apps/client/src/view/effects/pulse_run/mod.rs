use std::f32::consts::PI;

use bevy::color::{Color, LinearRgba, Srgba};
use bevy::ecs::entity::Entity;
use bevy::ecs::resource::Resource;
use bevy::math::Vec3;
use campfire_client_files::LightPulse;

use crate::view::scene_lights::EXPOSURE;

/// The light pulses the effects play (02-engine-core.md, A light pulse is a Bevy point light): a
/// light of the pool for each pulse alive, at most the effects file's most, each stepping its
/// share as `W3DDynamicLight::On_Frame_Update` does. A pulse past the most lights nothing.
#[derive(Resource, Debug)]
pub(crate) struct PulseRun {
    slots: Vec<PulseSlot>,
}

/// A light of the pool, and the pulse it shows, none while it is idle.
#[derive(Debug)]
struct PulseSlot {
    light: Entity,
    pulse: Option<Pulse>,
}

/// A pulse alive: its file's, its place, the steps of its rise and its fall left, and the share
/// of its full color and range its last step gave.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pulse {
    spec: LightPulse,
    at: Vec3,
    rise_left: u32,
    fall_left: u32,
    share: f32,
}

/// A light of the pool as a frame draws it: the pulse it shows, none while it is idle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PulseDraw {
    pub(crate) light: Entity,
    pub(crate) shown: Option<PulseLight>,
}

/// A pulse as Bevy draws it: its place, and its point light's color, strength in lumens and
/// range, its light casting no shadow, as the original's casts none.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PulseLight {
    pub(crate) at: Vec3,
    pub(crate) color: Color,
    pub(crate) intensity: f32,
    pub(crate) range: f32,
}

impl PulseRun {
    /// Half: of its range from it, a pulse gives half its full light, as the original's linear
    /// falloff from its inner radius gives there.
    const HALF: f32 = 0.5;

    /// A run of no pulse alive, of the pool `lights`, one a pulse alive at once.
    pub(crate) fn new(lights: impl IntoIterator<Item = Entity>) -> Self {
        let slots = lights
            .into_iter()
            .map(|light| PulseSlot { light, pulse: None });
        Self {
            slots: slots.collect(),
        }
    }

    /// Starts `pulse` at `at` in an idle light, at its full share until its first step; past the
    /// most alive, it lights nothing.
    pub(crate) fn start(&mut self, pulse: LightPulse, at: Vec3) {
        if let Some(slot) = self.slots.iter_mut().find(|slot| slot.pulse.is_none()) {
            slot.pulse = Some(Pulse {
                spec: pulse,
                at,
                rise_left: pulse.rise,
                fall_left: pulse.fall.get(),
                share: 1.0,
            });
        }
    }

    /// Steps each pulse alive (`W3DDynamicLight::On_Frame_Update`): through its rise its share
    /// is the part of it run, reaching 1 at its end; then through its fall the part of it left,
    /// the pulse gone as none is.
    pub(crate) fn step(&mut self) {
        for slot in &mut self.slots {
            let Some(pulse) = &mut slot.pulse else {
                continue;
            };
            let LightPulse { rise, fall, .. } = pulse.spec;
            if pulse.rise_left > 0 {
                pulse.rise_left -= 1;
                pulse.share = Self::part(rise - pulse.rise_left, rise);
            } else {
                pulse.fall_left -= 1;
                if pulse.fall_left == 0 {
                    slot.pulse = None;
                    continue;
                }
                pulse.share = Self::part(pulse.fall_left, fall.get());
            }
        }
    }

    /// Each light of the pool as the frame draws it: a pulse's at its place, of its color and its
    /// range each at its share, its range at least 1, its inner radius, as `W3DDynamicLight` keeps
    /// its end past its start; its strength such that half its full range from it the light
    /// gives half the full, which Bevy's lights, falling off by the inverse square inside the
    /// window `(1 − (d / r)⁴)²`, give at a strength of `π² r² / 2 / (15 / 16)²` over the
    /// exposure, as a surface of full light takes π of a light's illuminance.
    pub(crate) fn draws(&self) -> impl Iterator<Item = PulseDraw> + '_ {
        let full = 1.0 / EXPOSURE.exposure();
        self.slots.iter().map(move |slot| PulseDraw {
            light: slot.light,
            shown: slot.pulse.map(|pulse| {
                let [red, green, blue] = pulse.spec.color;
                let srgb = Srgba::new(red, green, blue, 1.0);
                let range = 1.0 + pulse.spec.radius;
                let window = (1.0 - Self::HALF.powi(4)).powi(2);
                let strength = PI * PI * range * range * Self::HALF / window * full;
                PulseLight {
                    at: pulse.at,
                    color: Color::LinearRgba(LinearRgba::from(srgb)),
                    intensity: strength * pulse.share,
                    range: (range * pulse.share).max(1.0),
                }
            }),
        })
    }

    /// `part` of `whole` steps, as a share.
    #[expect(
        clippy::cast_precision_loss,
        reason = "a pulse's steps are far below 2²⁴, which an f32 holds whole"
    )]
    fn part(part: u32, whole: u32) -> f32 {
        part as f32 / whole as f32
    }
}

#[cfg(test)]
mod tests;
