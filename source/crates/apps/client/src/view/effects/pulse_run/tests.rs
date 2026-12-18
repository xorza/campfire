use std::num::NonZeroU32;

use super::*;

/// A pulse of a yellow light of radius 30 that rises over `rise` steps and falls over `fall`.
fn pulse(rise: u32, fall: u32) -> LightPulse {
    LightPulse {
        color: [1.0, 1.0, 0.5],
        radius: 30.0,
        rise,
        fall: NonZeroU32::new(fall).unwrap(),
    }
}

/// The share of each light of `run`'s pool, none of an idle one.
fn shares(run: &PulseRun) -> Vec<Option<f32>> {
    let slots = run.slots.iter();
    slots
        .map(|slot| slot.pulse.map(|pulse| pulse.share))
        .collect()
}

#[test]
fn a_pulse_rises_then_falls_and_goes_and_one_past_the_pool_lights_nothing() {
    let lights = [
        Entity::from_raw_u32(1).unwrap(),
        Entity::from_raw_u32(2).unwrap(),
    ];
    let mut run = PulseRun::new(lights);
    // A rise of 2 and a fall of 3: 1/2, 1, then 2/3, 1/3, then gone as the fall's last runs out.
    run.start(pulse(2, 3), Vec3::new(1.0, 2.0, 3.0));
    // A rise of none and a fall of 15, 500 ms at 30 a second: 14/15 at its first step.
    run.start(pulse(0, 15), Vec3::ZERO);
    // A third, past the pool of 2, lights nothing.
    run.start(pulse(0, 1), Vec3::ZERO);
    assert_eq!(shares(&run), [Some(1.0), Some(1.0)]);
    let mut first = Vec::new();
    for _ in 0..5 {
        run.step();
        first.push(shares(&run)[0]);
    }
    assert_eq!(
        first,
        [Some(0.5), Some(1.0), Some(2.0 / 3.0), Some(1.0 / 3.0), None]
    );
    assert_eq!(shares(&run)[1], Some(10.0 / 15.0));
    // The light it left takes the next pulse; a fall of 1 goes at its first step.
    run.start(pulse(0, 1), Vec3::ZERO);
    assert_eq!(shares(&run)[0], Some(1.0));
    run.step();
    assert_eq!(shares(&run)[0], None);
}

#[test]
fn a_pulse_draws_half_the_full_light_half_its_range_away() {
    let lights = [
        Entity::from_raw_u32(1).unwrap(),
        Entity::from_raw_u32(2).unwrap(),
    ];
    let mut run = PulseRun::new(lights);
    run.start(pulse(0, 15), Vec3::new(1.0, 2.0, 3.0));
    let draws: Vec<PulseDraw> = run.draws().collect();
    assert_eq!(
        draws[1],
        PulseDraw {
            light: lights[1],
            shown: None
        }
    );
    let shown = draws[0].shown.unwrap();
    assert_eq!(draws[0].light, lights[0]);
    assert_eq!(shown.at, Vec3::new(1.0, 2.0, 3.0));
    // Its range is 1 + 30; its strength π² × 31² × (1/2) / (15/16)² over the exposure.
    let full = 1.0 / EXPOSURE.exposure();
    let strength = PI * PI * 961.0 * 0.5 / (225.0 / 256.0) * full;
    assert_eq!(shown.range, 31.0);
    assert!((shown.intensity - strength).abs() <= strength * 1e-6);
    // Bevy's light at 15.5 of 31: a candela of strength / 4π, the window (1 − (1/2)⁴)², over
    // 15.5², and a surface's 1/π, is half the full light.
    let window = (1.0 - 0.5_f32.powi(4)).powi(2);
    let lit = shown.intensity / (4.0 * PI) * window / (15.5 * 15.5) / PI;
    assert!((lit - 0.5 * full).abs() <= full * 1e-6);
    // Its color is the sRGB code's linear light.
    let linear = LinearRgba::from(Srgba::new(1.0, 1.0, 0.5, 1.0));
    assert_eq!(shown.color, Color::LinearRgba(linear));
    // At a share of 1/31 its range would be 1, and below, at 1/62, it stays 1.
    run.slots[0].pulse.as_mut().unwrap().share = 1.0 / 62.0;
    let shown = run.draws().next().unwrap().shown.unwrap();
    assert_eq!(shown.range, 1.0);
    assert!((shown.intensity - strength / 62.0).abs() <= strength * 1e-6);
}
