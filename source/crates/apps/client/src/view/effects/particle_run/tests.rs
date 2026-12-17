use std::collections::BTreeMap;
use std::f32::consts::FRAC_PI_2;

use bevy::math::Quat;
use campfire_client_files::{EffectList, EffectsFields, EffectsFile, ListedSystem, SlaveSystem};

use super::*;
use crate::view::effects::particle_run::internals::{book, name, system};

/// Starts the system `text` of `book` at `at`.
fn start(run: &mut ParticleRun, book: &EffectBook, text: &str, at: Vec3) -> SystemKey {
    run.start(
        book,
        book.id(&name(text)).unwrap(),
        Affine3A::from_translation(at),
    )
}

fn level(_: f32, _: f32) -> f32 {
    0.0
}

#[test]
fn a_burst_comes_after_the_system_s_delay_then_every_burst_delay_and_a_step() {
    // A delay of 2 steps, then a burst of 2 particles, then 3 steps of the burst's delay before
    // the next: bursts at the 3rd and the 7th steps.
    let smoke = book(
        100,
        [(
            "smoke",
            ParticleSystem {
                initial_delay: Spread::of(2.0),
                burst_delay: Spread::of(3.0),
                burst_count: Spread::of(2.0),
                ..system()
            },
        )],
    );
    let mut run = ParticleRun::new(1);
    start(&mut run, &smoke, "smoke", Vec3::ZERO);
    let alive: Vec<u32> = (0..8)
        .map(|_| {
            run.step(&smoke, level);
            run.alive
        })
        .collect();
    assert_eq!(alive, [0, 0, 2, 2, 2, 2, 4, 4]);

    // A system of a life of 2 steps bursts twice, then goes once its particles went: each lives
    // 3 steps, the step it is made in its first, so the first goes at the 3rd, the second at the
    // 4th.
    let flash = book(
        100,
        [(
            "flash",
            ParticleSystem {
                system_lifetime: 2,
                lifetime: Spread::of(3.0),
                ..system()
            },
        )],
    );
    let mut run = ParticleRun::new(1);
    start(&mut run, &flash, "flash", Vec3::ZERO);
    let alive: Vec<u32> = (0..6)
        .map(|_| {
            run.step(&flash, level);
            run.alive
        })
        .collect();
    assert_eq!(alive, [1, 2, 1, 0, 0, 0]);
    assert!(run.order.is_empty());

    // A stopped system emits none until it resumes; scaled, a burst of 4 by 0.5 makes 2, each of
    // the velocity (1, 2, 4) by (0.5, 0.25, 0.5), (0.5, 0.5, 2); by 0.3, 1.2, truncated to 1.
    let dust = book(
        100,
        [(
            "dust",
            ParticleSystem {
                burst_count: Spread::of(4.0),
                velocity: EmissionVelocity::Ortho {
                    x: Spread::of(1.0),
                    y: Spread::of(2.0),
                    z: Spread::of(4.0),
                },
                ..system()
            },
        )],
    );
    let mut run = ParticleRun::new(1);
    let key = start(&mut run, &dust, "dust", Vec3::ZERO);
    run.stop(key);
    run.step(&dust, level);
    assert_eq!(run.alive, 0);
    run.resume(key);
    run.scale(key, Vec3::new(0.5, 0.25, 0.5), 0.5);
    run.step(&dust, level);
    assert_eq!(run.alive, 2);
    let scaled = Vec3::new(0.5, 0.5, 2.0);
    assert!(run.particles().all(|particle| particle.velocity == scaled));
    run.scale(key, Vec3::ONE, 0.3);
    run.step(&dust, level);
    assert_eq!(run.alive, 3);
}

#[test]
fn a_particle_starts_on_a_hollow_cylinder_and_its_velocity_is_damped_and_pulled() {
    // A hollow cylinder of radius 2 and length 4 about (10, 0, 0), a velocity of 1 along `x`,
    // damped by half and pulled by −0.1 along `y` each step: (1, −0.1) · 0.5 = (0.5, −0.05) at
    // the first step, then (0.5, −0.15) · 0.5 = (0.25, −0.075).
    let book = book(
        100,
        [(
            "dust",
            ParticleSystem {
                volume: EmissionVolume::Cylinder {
                    radius: 2.0,
                    length: 4.0,
                },
                hollow: true,
                velocity: EmissionVelocity::Ortho {
                    x: Spread::of(1.0),
                    y: Spread::ZERO,
                    z: Spread::ZERO,
                },
                velocity_damping: Spread::of(0.5),
                gravity: -0.1,
                system_lifetime: 1,
                ..system()
            },
        )],
    );
    let mut run = ParticleRun::new(7);
    start(&mut run, &book, "dust", Vec3::new(10.0, 0.0, 0.0));
    run.step(&book, level);
    let first = run.particles().next().unwrap().position;
    let start = first - Vec3::new(0.5, -0.05, 0.0);
    let out = start - Vec3::new(10.0, start.y, 0.0);
    assert!((out.length() - 2.0).abs() < 1e-5, "{start}");
    assert!((-2.0..=2.0).contains(&start.y));
    run.step(&book, level);
    let second = run.particles().next().unwrap().position;
    assert!(
        (second - first).abs_diff_eq(Vec3::new(0.25, -0.075, 0.0), 1e-6),
        "{second}"
    );
}

#[test]
fn a_particle_s_size_grows_by_its_damped_rate_and_its_alpha_and_color_run_between_keys() {
    // Size 2, growing by 1 a step, its rate halved each step past its first: 3, 3.5, 3.75.
    // Alpha from 0 at step 0 to 1 at 4, then to 0.5 at 8: 0.25 a step, landed on 1 at its key's
    // step, then −0.125 a step. Color from red at 0 to blue at 2: half a step, each share held
    // between 0 and 1.
    let book = book(
        100,
        [(
            "glow",
            ParticleSystem {
                size: Spread::of(2.0),
                size_rate: Spread::of(1.0),
                size_rate_damping: Spread::of(0.5),
                alpha: vec![
                    AlphaKey {
                        alpha: Spread::ZERO,
                        at: 0,
                    },
                    AlphaKey {
                        alpha: Spread::of(1.0),
                        at: 4,
                    },
                    AlphaKey {
                        alpha: Spread::of(0.5),
                        at: 8,
                    },
                ],
                color: vec![
                    ColorKey {
                        color: [1.0, 0.0, 0.0],
                        at: 0,
                    },
                    ColorKey {
                        color: [0.0, 0.0, 1.0],
                        at: 2,
                    },
                ],
                system_lifetime: 1,
                ..system()
            },
        )],
    );
    let mut run = ParticleRun::new(3);
    start(&mut run, &book, "glow", Vec3::ZERO);
    let mut seen = Vec::new();
    for _ in 0..7 {
        run.step(&book, level);
        let particle = run.particles().next().unwrap();
        seen.push((particle.size, particle.alpha, particle.color.to_array()));
    }
    assert_eq!(
        seen,
        [
            (3.0, 0.25, [0.5, 0.0, 0.5]),
            (3.5, 0.5, [0.0, 0.0, 1.0]),
            (3.75, 0.75, [0.0, 0.0, 1.0]),
            (3.875, 1.0, [0.0, 0.0, 1.0]),
            (3.9375, 1.0, [0.0, 0.0, 1.0]),
            (3.96875, 0.875, [0.0, 0.0, 1.0]),
            (3.984375, 0.75, [0.0, 0.0, 1.0]),
        ]
    );
}

/// A run of one system of `book`, and its slot, whose particles a test makes of any rank.
fn ranked_run(book: &EffectBook) -> (ParticleRun, u32) {
    let mut run = ParticleRun::new(5);
    let slot = start(&mut run, book, "plain", Vec3::ZERO).slot;
    (run, slot)
}

/// The slots of the particles alive, in their order.
fn alive(run: &ParticleRun) -> Vec<u32> {
    let slots = (0..).zip(&run.particles);
    slots
        .filter(|(_, particle)| particle.alive)
        .map(|(slot, _)| slot)
        .collect()
}

#[test]
fn past_the_cap_a_particle_removes_the_oldest_of_the_lowest_rank_below_it_or_is_not_made() {
    // A cap of 6, and two particles of each of the ranks 0, 1 and 2, in the slots 0 to 5.
    let book = book(6, [("plain", system())]);
    let (mut run, slot) = ranked_run(&book);
    let make = |run: &mut ParticleRun, rank: Option<u8>| {
        let start = run.particle_start(&book, slot, 1, 1);
        run.make_particle(&book, slot, &start, rank)
    };
    for rank in [0, 0, 1, 1, 2, 2] {
        make(&mut run, Some(rank));
    }
    assert_eq!(alive(&run), [0, 1, 2, 3, 4, 5]);
    // The seventh passes the cap, as the game removes only past it.
    assert_eq!(make(&mut run, Some(2)), Some(6));
    assert_eq!(alive(&run), [0, 1, 2, 3, 4, 5, 6]);
    // The next of rank 2 removes the oldest of rank 0 and takes its slot, the next the second
    // of rank 0, and the next, rank 0 holding none, the oldest of rank 1.
    assert_eq!(make(&mut run, Some(2)), Some(0));
    assert_eq!(make(&mut run, Some(2)), Some(1));
    assert_eq!(make(&mut run, Some(2)), Some(2));
    assert_eq!(alive(&run), [0, 1, 2, 3, 4, 5, 6]);
    assert_eq!(run.particles[3].rank, Some(1));
    // A particle of rank 1 finds none lower to remove, and is not made; nor is one of rank 0;
    // one of no rank passes the cap.
    assert_eq!(make(&mut run, Some(1)), None);
    assert_eq!(make(&mut run, Some(0)), None);
    assert_eq!(make(&mut run, None), Some(7));
    assert_eq!(run.alive, 8);
    // Two past the cap, a particle of rank 2 removes two: the last of rank 1, then none more of
    // a rank below it, so it is not made.
    assert_eq!(make(&mut run, Some(2)), None);
    assert_eq!(alive(&run), [0, 1, 2, 4, 5, 6, 7]);
}

#[test]
fn the_ranks_lists_remove_the_particles_a_scan_of_every_particle_would() {
    // 1,000 draws at a cap of 8: three in four make a particle of no rank or of a rank from 0
    // to 4, and the rest end one alive. Beside the run, the particles alive with their ranks
    // and the order they were made in, which the scan the lists replaced orders them by: past
    // the cap, the oldest of the lowest rank below the new one, as many as the excess, and no
    // new particle once none is left.
    let book = book(8, [("plain", system())]);
    let (mut run, slot) = ranked_run(&book);
    let mut dice = ViewDice::new(9);
    let mut held: Vec<(u32, Option<u8>, u32)> = Vec::new();
    let mut removed = 0;
    for made in 0..1_000 {
        if dice.below(NonZeroUsize::new(4).unwrap()) == 3 {
            if let Some(&(index, ..)) = dice.pick(&held) {
                run.kill(index);
                held.retain(|&(other, ..)| other != index);
            }
        } else {
            let rank = u8::try_from(dice.below(NonZeroUsize::new(6).unwrap())).unwrap();
            let rank = rank.checked_sub(1);
            let mut makes = true;
            if let Some(rank) = rank {
                for _ in 0..held.len().saturating_sub(8) {
                    let below = held
                        .iter()
                        .filter(|(_, own, _)| own.is_some_and(|own| own < rank));
                    let Some(&(oldest, ..)) = below.min_by_key(|&&(_, own, made)| (own, made))
                    else {
                        makes = false;
                        break;
                    };
                    held.retain(|&(other, ..)| other != oldest);
                    removed += 1;
                }
            }
            let start = run.particle_start(&book, slot, 1, 1);
            let index = run.make_particle(&book, slot, &start, rank);
            assert_eq!(index.is_some(), makes, "the particle {made}");
            held.extend(index.map(|index| (index, rank, made)));
        }
        // The system's own list holds them in the order they were made, each made after the
        // one before it.
        let first = run.system(slot).oldest;
        let listed = std::iter::successors(first, |&index| {
            run.particles[usize::try_from(index).unwrap()].system_newer
        });
        let listed: Vec<u32> = listed.collect();
        let made_order: Vec<u32> = held.iter().map(|&(index, ..)| index).collect();
        assert_eq!(listed, made_order, "after the draw {made}");
        let ordinals = listed
            .iter()
            .map(|&index| run.particles[usize::try_from(index).unwrap()].ordinal);
        assert!(ordinals.is_sorted_by(|a, b| a < b), "after the draw {made}");
        let mut slots = made_order;
        slots.sort_unstable();
        assert_eq!(alive(&run), slots, "after the draw {made}");
    }
    // The draws passed the cap and removed particles, so the lists were read.
    assert!(removed > 100, "{removed}");
}

#[test]
fn a_system_s_slave_takes_a_particle_of_each_beside_it_and_a_particle_carries_its_system() {
    // The spark's slave, the ember, takes a particle 1 above each spark's, of its own life of 5
    // steps; each spark carries a trail, which rides it.
    let book = book(
        100,
        [
            (
                "spark",
                ParticleSystem {
                    slave: Some(SlaveSystem {
                        system: name("ember"),
                        offset: Vec3::Y,
                    }),
                    attached: Some(name("trail")),
                    velocity: EmissionVelocity::Ortho {
                        x: Spread::of(1.0),
                        y: Spread::ZERO,
                        z: Spread::ZERO,
                    },
                    system_lifetime: 1,
                    ..system()
                },
            ),
            (
                "ember",
                ParticleSystem {
                    lifetime: Spread::of(5.0),
                    ..system()
                },
            ),
            (
                "trail",
                ParticleSystem {
                    rank: Some(2),
                    ..system()
                },
            ),
        ],
    );
    let mut run = ParticleRun::new(9);
    start(&mut run, &book, "spark", Vec3::ZERO);
    run.step(&book, level);
    let ember = book.id(&name("ember")).unwrap();
    let trail = book.id(&name("trail")).unwrap();
    let of = |run: &ParticleRun, id| {
        run.particles()
            .filter(|particle| run.system(particle.system).id == id)
            .map(|particle| particle.position)
            .collect::<Vec<_>>()
    };
    // The spark moved 1 along `x`; the ember, of the spark's velocity, too, from 1 above.
    assert_eq!(of(&run, ember), [Vec3::new(1.0, 1.0, 0.0)]);
    assert_eq!(
        run.particles()
            .find(|particle| particle.life_left == 4)
            .map(|particle| particle.position),
        Some(Vec3::new(1.0, 1.0, 0.0))
    );
    // The trail started at the spark's start and emitted there, then rides the spark. A
    // burst's first particle starts where its system stood a step before, as the game spreads a
    // burst along a moving system's move: the 2nd at the spark's start, the 3rd at its first
    // step's place.
    assert_eq!(of(&run, trail), [Vec3::ZERO]);
    run.step(&book, level);
    run.step(&book, level);
    let mut trails = of(&run, trail);
    trails.sort_by(|a, b| a.x.total_cmp(&b.x));
    assert_eq!(trails, [Vec3::ZERO, Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0)]);
}

#[test]
fn a_list_starts_its_systems_turned_and_offset_as_its_source_and_delayed_as_it_says() {
    // A list of the smoke twice, 1 ahead of its source along `x` and 2 above it, turned with its
    // source, after 2.5 steps, 3 rounded up, and on its object; and of the flash on the ground.
    let smoke = ListedSystem {
        system: name("smoke"),
        count: 2,
        offset: Vec3::X,
        radius: Spread::ZERO,
        height: Spread::of(2.0),
        delay: Some(Spread::of(2.5)),
        rotation: Quat::IDENTITY,
        orient_to_object: true,
        attach_to_object: true,
        at_ground: false,
        callers_radius: false,
        ricochet: false,
    };
    let flash = ListedSystem {
        system: name("flash"),
        count: 1,
        offset: Vec3::ZERO,
        delay: None,
        orient_to_object: false,
        attach_to_object: false,
        at_ground: true,
        ..smoke
    };
    let systems = BTreeMap::from([(name("smoke"), system()), (name("flash"), system())]);
    // The hit shakes the view; a quiet list of the flash alone shakes and pulses nothing.
    let quiet = EffectList {
        systems: vec![flash.clone()],
        sounds: Vec::new(),
        shake: None,
        pulses: Vec::new(),
        scorches: Vec::new(),
        tracers: Vec::new(),
    };
    let hit = EffectList {
        systems: vec![smoke, flash],
        shake: Some(2.5),
        ..quiet.clone()
    };
    let lists = BTreeMap::from([(name("hit"), hit), (name("quiet"), quiet)]);
    let fields = EffectsFields {
        systems,
        lists,
        ..EffectsFields::new(1.0 / 30.0, 100)
    };
    let book = EffectBook::new(&EffectsFile::new(fields).unwrap());
    let mut run = ParticleRun::new(2);
    // The source at (10, 0, 0), turned a right angle about `y`: its `x` the world's `−z`.
    let source = Affine3A::from_rotation_translation(
        Quat::from_rotation_y(FRAC_PI_2),
        Vec3::new(10.0, 0.0, 0.0),
    );
    let hit = book.list_id(&name("hit")).unwrap();
    run.play(&book, hit, source, |_, _| 5.0);
    // The hit is felt at its source's place, once; the quiet list is not.
    let felt: Vec<FeltAt> = run.take_felt().collect();
    assert_eq!(
        felt,
        [FeltAt {
            list: hit,
            at: Vec3::new(10.0, 0.0, 0.0),
        }]
    );
    let mut other = ParticleRun::new(2);
    other.play(
        &book,
        book.list_id(&name("quiet")).unwrap(),
        source,
        |_, _| 5.0,
    );
    assert_eq!(other.take_felt().count(), 0);
    let started: Vec<(SystemId, Vec3, u32)> = run
        .order
        .iter()
        .map(|&slot| {
            let system = run.system(slot);
            (
                system.id,
                Vec3::from(system.placement.translation),
                system.delay_left,
            )
        })
        .collect();
    let [smoke, flash] = [name("smoke"), name("flash")].map(|of| book.id(&of).unwrap());
    let ahead = Vec3::new(10.0, 2.0, -1.0);
    assert_eq!(started.len(), 3);
    for (at, expected) in started.iter().zip([
        (smoke, ahead, 3),
        (smoke, ahead, 3),
        (flash, Vec3::new(10.0, 5.0, 0.0), 0),
    ]) {
        assert_eq!(at.0, expected.0);
        assert!(at.1.abs_diff_eq(expected.1, 1e-5), "{:?}", at.1);
        assert_eq!(at.2, expected.2);
    }
    // The smoke turns with its source, the flash does not; the smokes follow their object.
    let turned = run
        .system(run.order[0])
        .placement
        .transform_vector3(Vec3::X);
    assert!(turned.abs_diff_eq(Vec3::NEG_Z, 1e-6), "{turned}");
    assert_eq!(
        run.system(run.order[2])
            .placement
            .transform_vector3(Vec3::X),
        Vec3::X
    );
    assert_eq!(run.attached().len(), 2);
    // Of no list, one plays nothing; of one, it plays that list: its 3 systems again.
    let hit = book.list_id(&name("hit")).unwrap();
    run.play_one(&book, &[], source, |_, _| 5.0);
    assert_eq!(run.order.len(), 3);
    run.play_one(&book, &[hit], source, |_, _| 5.0);
    assert_eq!(run.order.len(), 6);
}

#[test]
fn a_moved_system_s_burst_spreads_along_its_move_since_its_last_step() {
    // Two particles a burst; the system moves from the origin to (2, 0, 0) between steps: the
    // second burst's first starts where it stood, the second halfway, (1, 0, 0).
    let book = book(
        100,
        [(
            "puff",
            ParticleSystem {
                burst_count: Spread::of(2.0),
                ..system()
            },
        )],
    );
    let mut run = ParticleRun::new(4);
    let key = start(&mut run, &book, "puff", Vec3::ZERO);
    run.step(&book, level);
    run.place(key, Affine3A::from_translation(Vec3::new(2.0, 0.0, 0.0)));
    run.step(&book, level);
    let mut xs: Vec<f32> = run
        .particles()
        .map(|particle| particle.position.x)
        .collect();
    xs.sort_by(f32::total_cmp);
    assert_eq!(xs, [0.0, 0.0, 0.0, 1.0]);
}

#[test]
fn a_wind_turns_to_and_fro_or_round_and_pushes_its_particles_less_past_its_full_reach() {
    // A wind of no turn as it starts at 0, round by a quarter turn a step, pushing 2 within 1 of
    // its system and none from 3.
    let wind = ParticleWind {
        turn: WindTurn::Circular { change: FRAC_PI_2 },
        start: Spread::ZERO,
        end: Spread::ZERO,
        push: Spread::of(2.0),
        full: 1.0,
        reach: 3.0,
    };
    // Its push falls from 2 at 1 to none at 3: 2 × (1 − (2 − 1) / (3 − 1)) = 1 at 2.
    let pushes = [0.0, 1.0, 2.0, 3.0, 4.0].map(|at| ParticleRun::wind_push(&wind, 2.0, at));
    assert_eq!(pushes, [2.0, 2.0, 1.0, 0.0, 0.0]);
    // A particle made at the system's place: the wind turns before each burst, so its first step
    // pushes it 2 at a quarter turn, along `−z`; its second 1 at a half, along `−x`, 2 away; its
    // third 3 − √5 at three quarters, along `z`, √5 away.
    let blown = ParticleSystem {
        wind: Some(wind),
        ..system()
    };
    let book = book(100, [("blown", blown)]);
    let mut run = ParticleRun::new(1);
    start(&mut run, &book, "blown", Vec3::ZERO);
    let expected = [
        Vec3::new(0.0, 0.0, -2.0),
        Vec3::new(-1.0, 0.0, -2.0),
        Vec3::new(-1.0, 0.0, -2.0 + 3.0 - 5.0_f32.sqrt()),
    ];
    for expected in expected {
        run.step(&book, level);
        let first = run.particles[0].position;
        assert!(first.abs_diff_eq(expected, 1e-6), "{first} {expected}");
    }

    // Round, the angle keeps within a turn: 3 + 4 − 2π, and 3 − 4 + 2π.
    let slot = 0;
    for (change, angle) in [(4.0, 7.0 - TAU), (-4.0, TAU - 1.0)] {
        run.system_mut(slot).wind = Some(LiveWind {
            angle: 3.0,
            change,
            start: 0.0,
            end: 0.0,
            toward: WindToward::End,
        });
        let round = ParticleWind {
            turn: WindTurn::Circular { change },
            ..wind
        };
        run.turn_wind(slot, &round);
        let turned = run.system(slot).wind.unwrap().angle;
        assert!((turned - angle).abs() < 1e-6, "{turned} {angle}");
    }
    // To and fro between 0 and 1 from the middle, by 0.4 times the share of half the span its
    // distance from the middle leaves, at least 0.05: 0.5 + 0.4 = 0.9, + (1 − 0.4 / 0.5) × 0.4
    // = 0.98, + 0.05 = 1.03, past its end, so it turns back at a change of 0.3, its ends drawn
    // again, and goes back by its least, 1.03 − 0.05 = 0.98.
    let pong = ParticleWind {
        turn: WindTurn::PingPong {
            change: 0.4,
            changes: Spread::of(0.3),
            least: 0.05,
        },
        start: Spread::ZERO,
        end: Spread::of(1.0),
        ..wind
    };
    run.system_mut(slot).wind = Some(LiveWind {
        angle: 0.5,
        change: 0.4,
        start: 0.0,
        end: 1.0,
        toward: WindToward::End,
    });
    for (angle, toward) in [
        (0.9, WindToward::End),
        (0.98, WindToward::End),
        (1.03, WindToward::Start),
        (0.98, WindToward::Start),
    ] {
        run.turn_wind(slot, &pong);
        let live = run.system(slot).wind.unwrap();
        assert!((live.angle - angle).abs() < 1e-6, "{} {angle}", live.angle);
        assert_eq!(live.toward, toward);
    }
    assert_eq!(run.system(slot).wind.unwrap().change, 0.3);
}
