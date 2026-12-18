use bevy::ecs::query::Allow;
use bevy::ecs::system::{Query, Res, ResMut};
use bevy::math::Vec3;
use bevy::time::{Fixed, Time};
use bevy::transform::components::GlobalTransform;
use campfire_combat::{Pulses, Swell, SwellShare, Swelling};
use campfire_common::{Tick, Ticks};
use campfire_declarations::ById;
use campfire_sim::{SimTick, Unpredicted};
use campfire_values::UnitType;

use crate::view::drawing::Drawing;
use crate::view::effects::EffectsPlugin;
use crate::view::effects::beam_run::{BeamRun, StandingBeam};
use crate::view::effects::effect_plays::EffectPlays;
use crate::view::view_clock::ViewClock;

impl EffectsPlugin {
    /// Stands the beam of each unit whose type falls one from orbit, as its swell gives it
    /// (02-engine-core.md, A beam may fall from orbit): from its height above its drawing down to
    /// it, its strips scaled across by its swell's share at the frame's share of the tick, as
    /// `W3DLaserDraw` scales its lines by `LaserUpdate::getWidthScale`, and scrolled since the
    /// swell's start; none before it starts.
    pub(super) fn stand_orbits(
        (plays, pulses): (
            Res<'_, EffectPlays>,
            Option<Res<'_, ById<UnitType, Pulses>>>,
        ),
        (tick, clock, fixed): (
            Res<'_, SimTick>,
            Res<'_, Time<ViewClock>>,
            Res<'_, Time<Fixed>>,
        ),
        mut beams: ResMut<'_, BeamRun>,
        units: Query<'_, '_, (&UnitType, &Swelling, &Drawing), Allow<Unpredicted>>,
        roots: Query<'_, '_, &GlobalTransform>,
    ) {
        let standing = beams.standing_mut();
        let Some(pulses) = pulses else {
            return;
        };
        let now = tick.start();
        let fraction = fixed.overstep_fraction();
        for (&unit_type, &swelling, drawing) in &units {
            let orbit = plays.of_type(unit_type).and_then(|plays| plays.orbit);
            let swell = pulses.get(unit_type).and_then(Pulses::swelling);
            let (Some(orbit), Some(swell), Ok(root)) = (
                orbit,
                swell.and_then(|pulse| pulse.swell),
                roots.get(drawing.root()),
            ) else {
                continue;
            };
            let Some(since) = now.since(swelling.starts()) else {
                continue;
            };
            let bottom = root.translation();
            standing.push(StandingBeam {
                strips: orbit.strips,
                top: bottom + Vec3::Y * orbit.height,
                bottom,
                scale: swell_scale(swelling, swell, now, fraction),
                since: clock
                    .context()
                    .timestep()
                    .mul_f64(ticks_f64(since) + f64::from(fraction)),
            });
        }
    }
}

/// The share of its whole width a swell draws at `fraction` of the way through the tick `now`:
/// the share the server's pulses reach at `now`, moved towards the next tick's by `fraction`, as
/// the share runs straight between two ticks but where its growth and its shrink meet
/// (04-capabilities/combat.md, A pulse may swell).
#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "a share's ticks are far below 2⁵³, and their ratio of 0 to 1 is an f32's to draw"
)]
fn swell_scale(swelling: Swelling, swell: Swell, now: Tick, fraction: f32) -> f32 {
    let ratio = |share: SwellShare| (share.part() as f64 / share.whole() as f64) as f32;
    let here = ratio(swelling.share(swell, now));
    let next = ratio(swelling.share(swell, now.after(Ticks::new(1))));
    here + (next - here) * fraction
}

/// `ticks` as a real count, exact below 2⁵³.
#[expect(
    clippy::cast_precision_loss,
    reason = "a match's ticks are far below 2⁵³, exact in f64"
)]
const fn ticks_f64(ticks: Ticks) -> f64 {
    ticks.get() as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_swell_scales_its_beam_between_its_ticks() {
        // A beam born at tick 75 and ending at 435 grows and shrinks over 64 ticks, so each share
        // is exact in binary: none at its birth, 9/64 at tick 84, 9.5/64 halfway through it, all
        // of it from tick 139 on, 59.5/64 halfway through tick 375, 9/64 at tick 426 and none
        // past its end. Of no end, it never shrinks; of no grow, it starts whole.
        let swell = Swell {
            grow: Ticks::new(64),
            shrink: Ticks::new(64),
        };
        let born = Swelling::start(Tick::new(75));
        let beam = born.ended(Tick::new(435));
        let at = |tick, fraction| swell_scale(beam, swell, Tick::new(tick), fraction);
        assert_eq!(at(75, 0.0), 0.0);
        assert_eq!(at(84, 0.0), 9.0 / 64.0);
        assert_eq!(at(84, 0.5), 9.5 / 64.0);
        assert_eq!(at(139, 0.0), 1.0);
        assert_eq!(at(371, 0.0), 1.0);
        assert_eq!(at(375, 0.5), 59.5 / 64.0);
        assert_eq!(at(426, 0.0), 9.0 / 64.0);
        assert_eq!(at(440, 0.0), 0.0);
        assert_eq!(swell_scale(born, swell, Tick::new(1000), 0.0), 1.0);
        let sudden = Swell {
            grow: Ticks::ZERO,
            ..swell
        };
        assert_eq!(swell_scale(beam, sudden, Tick::new(75), 0.0), 1.0);
    }
}
