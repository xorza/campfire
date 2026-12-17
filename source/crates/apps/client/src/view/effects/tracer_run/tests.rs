use super::*;

const SEED: u64 = 11;
const STEP: f32 = 1.0 / 32.0;

/// A white tracer 10 long and 0.4 wide at 320 units a second, 10 a step of 1/32 s, that fades out
/// by its target, shot every time.
const WHITE: ListTracer = ListTracer {
    length: 10.0,
    width: 0.4,
    color: [1.0; 3],
    speed: 320.0,
    decay: 1.0,
    chance: 1.0,
};

#[test]
fn a_tracer_lives_its_flight_to_the_target_times_its_decay_and_flies_by_its_chance() {
    // 100 away, its far end reaches the target past 90 of flight, 9 steps of 10; at half its
    // decay, ⌈4.5⌉ = 5; at a target 5 away, nearer than its length, a step.
    let mut run = TracerRun::new(SEED);
    let to = Vec3::new(100.0, 0.0, 0.0);
    let half = ListTracer {
        decay: 0.5,
        ..WHITE
    };
    run.shoot(&[WHITE, half], Vec3::ZERO, to, STEP);
    run.shoot(&[WHITE], Vec3::ZERO, Vec3::new(0.0, 0.0, 5.0), STEP);
    // Shot at its own place, it has no way to fly.
    run.shoot(&[WHITE], to, to, STEP);
    let lives: Vec<u32> = run.tracers.iter().map(|tracer| tracer.life).collect();
    assert_eq!(lives, [9, 5, 1]);
    assert_eq!(run.tracers[0].way, Vec3::X);
    assert_eq!(run.tracers[0].pace, 10.0);
    // Each step runs them, and each goes as its life ends.
    run.step();
    assert_eq!(run.tracers.len(), 2);
    for _ in 0..4 {
        run.step();
    }
    assert_eq!(run.tracers.len(), 1);
    for _ in 0..3 {
        run.step();
    }
    assert_eq!(run.tracers.len(), 1);
    run.step();
    assert_eq!(run.tracers.len(), 0);

    // Of a chance of a half, a play shoots as its draw falls below it, one draw a tracer.
    let mut run = TracerRun::new(SEED);
    let even = ListTracer {
        chance: 0.5,
        ..WHITE
    };
    let mut dice = ViewDice::new(SEED);
    let shots = (0..8).filter(|_| dice.share() < 0.5).count();
    run.shoot(&[even; 8], Vec3::ZERO, to, STEP);
    assert_eq!(run.tracers.len(), shots);
    assert!(shots > 0 && shots < 8, "{shots}");

    // Past the most in flight, a new one ends the oldest.
    let mut run = TracerRun::new(SEED);
    for at in 0..=TracerRun::MOST {
        #[expect(clippy::cast_precision_loss, reason = "a count below 2²⁴")]
        let from = Vec3::new(at as f32, 0.0, 50.0);
        run.shoot(&[WHITE], from, from + to, STEP);
    }
    assert_eq!(run.tracers.len(), TracerRun::MOST);
    assert_eq!(run.tracers[0].from, Vec3::new(1.0, 0.0, 50.0));
}

#[test]
fn a_tracer_draws_a_strip_facing_the_eye_moved_and_faded_by_its_run() {
    // 2.5 steps on, its near end 25 out and its far end 35, seen from above at x 50: across its
    // way and the eye's, along z, 0.2 to each side; its alpha the 6.5 of its 9 steps left.
    let mut run = TracerRun::new(SEED);
    run.shoot(&[WHITE], Vec3::ZERO, Vec3::new(100.0, 0.0, 0.0), STEP);
    run.step();
    run.step();
    run.build(TracerView {
        eye: Vec3::new(50.0, 100.0, 0.0),
        fraction: 0.5,
    });
    let quads = run.quads_mut();
    assert_eq!(
        quads.positions,
        [
            [25.0, 0.0, -0.2],
            [25.0, 0.0, 0.2],
            [35.0, 0.0, -0.2],
            [35.0, 0.0, 0.2]
        ]
    );
    assert_eq!(quads.uvs, [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]]);
    let alpha = (9.0 - 2.5) / 9.0;
    assert_eq!(quads.colors, [[1.0, 1.0, 1.0, alpha]; 4]);
    assert_eq!(quads.indices, [0, 1, 2, 2, 1, 3]);
}
