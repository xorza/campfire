use std::num::{NonZeroU16, NonZeroU32};

use campfire_codec::Toml;

use super::*;
use crate::light_pulse::LightPulse;
use crate::list_scorch::ListScorch;
use crate::list_tracer::ListTracer;
use crate::material_extras::Blend;
use crate::particle_draw::ParticleDraw;
use crate::particle_shape::{ParticleFacing, ParticleShape};
use crate::particle_wind::WindTurn;
use crate::scorch_marks::ScorchCell;
use crate::sound_event::{
    Hearers, SoundClass, SoundCull, SoundLimit, SoundLoops, SoundPick, SoundRange,
};
use crate::spread::Spread;
use crate::tread_dust::SpeedScale;

/// A file of a smoke system with a spark slave and a list that starts it twice.
const SMOKE: &str = r#"
    step_s = 0.033333335
    cap = 2500

    [systems.smoke]
    rank = 3
    draw = { kind = "painted", texture = "client/textures/art/textures/exsmoke.ktx2", blend = { mode = "alpha" }, shape = { kind = "square", facing = "camera", layers = 1 } }
    up_towards_emitter = false
    above_ground_only = false
    angle = [0.0, 6.2831855]
    angular_rate = [-0.01, 0.01]
    angular_damping = [1.0, 1.0]
    velocity_damping = [0.95, 0.95]
    gravity = -0.01
    drift = [0.0, 0.1, 0.0]
    lifetime = [30.0, 45.0]
    system_lifetime = 0
    size = [1.0, 2.0]
    start_size_rate = [0.0, 0.0]
    size_rate = [0.5, 0.5]
    size_rate_damping = [0.98, 0.98]
    alpha = [{ alpha = [0.0, 0.0], at = 0 }, { alpha = [0.5, 0.75], at = 5 }, { alpha = [0.0, 0.0], at = 30 }]
    color = [{ color = [1.0, 1.0, 1.0], at = 0 }]
    color_scale = [0.0, 0.0]
    burst_delay = [1.0, 1.0]
    burst_count = [1.0, 2.0]
    initial_delay = [0.0, 0.0]
    velocity = { kind = "ortho", x = [0.0, 0.0], y = [0.5, 1.0], z = [0.0, 0.0] }
    volume = { kind = "cylinder", radius = 2.0, length = 0.0 }
    hollow = true
    wind = { turn = { kind = "ping_pong", change = 0.15, changes = [0.15, 0.45], least = 0.005 }, start = [0.0, 0.5], end = [5.5, 6.0], push = [1.4, 2.6], full = 75.0, reach = 200.0 }
    slave = { system = "spark", offset = [0.0, 1.0, 0.0] }

    [systems.spark]
    draw = { kind = "painted", texture = "client/textures/art/textures/exspark.ktx2", blend = { mode = "add" }, shape = { kind = "streak", facing = "camera" } }
    up_towards_emitter = false
    above_ground_only = false
    angle = [0.0, 0.0]
    angular_rate = [0.0, 0.0]
    angular_damping = [0.0, 0.0]
    velocity_damping = [1.0, 1.0]
    gravity = 0.0
    drift = [0.0, 0.0, 0.0]
    lifetime = [10.0, 10.0]
    system_lifetime = 1
    size = [1.0, 1.0]
    start_size_rate = [0.0, 0.0]
    size_rate = [0.0, 0.0]
    size_rate_damping = [1.0, 1.0]
    alpha = [{ alpha = [1.0, 1.0], at = 0 }]
    color = [{ color = [1.0, 0.5, 0.0], at = 0 }, { color = [0.0, 0.0, 0.0], at = 10 }]
    color_scale = [0.0, 0.0]
    burst_delay = [0.0, 0.0]
    burst_count = [8.0, 8.0]
    initial_delay = [0.0, 0.0]
    velocity = { kind = "spherical", speed = [1.0, 2.0] }
    volume = { kind = "point" }
    hollow = false

    [[lists.tank_hit.systems]]
    system = "smoke"
    count = 2
    offset = [0.0, 0.0, 0.0]
    radius = [0.0, 3.0]
    height = [0.0, 0.0]
    delay = [3.0, 6.0]
    rotation = [0.0, 0.0, 0.0, 1.0]
    orient_to_object = false
    attach_to_object = false
    at_ground = true
    callers_radius = false
    ricochet = false
"#;

fn declared(text: &str) -> DeclaredName {
    DeclaredName::new(text).unwrap()
}

#[test]
fn effects_write_and_read_back_and_a_name_of_no_system_is_refused() {
    let file = EffectsFile::decode(SMOKE.as_bytes()).unwrap();
    assert_eq!(file.cap(), 2500);
    assert_eq!(file.step_s(), 1.0 / 30.0);
    let name = |text: &str| DeclaredName::new(text).unwrap();
    let smoke = &file.systems()[&name("smoke")];
    assert_eq!(smoke.rank, Some(3));
    assert_eq!(
        smoke.alpha[1].alpha,
        Spread {
            low: 0.5,
            high: 0.75
        }
    );
    assert_eq!(
        smoke.slave.as_ref().map(|slave| &slave.system),
        Some(&name("spark"))
    );
    assert_eq!(
        smoke.wind.map(|wind| wind.turn),
        Some(WindTurn::PingPong {
            change: 0.15,
            changes: Spread {
                low: 0.15,
                high: 0.45
            },
            least: 0.005
        })
    );
    let spark = &file.systems()[&name("spark")];
    assert_eq!(spark.rank, None);
    let streak = ParticleShape::Streak {
        facing: ParticleFacing::Camera,
    };
    let ParticleDraw::Painted { blend, shape, .. } = spark.draw else {
        panic!("the spark is painted")
    };
    assert_eq!((blend, shape, spark.wind), (Blend::Add, streak, None));
    let entry = &file.lists()[&name("tank_hit")].systems[0];
    assert_eq!(
        (entry.count, entry.delay.map(|delay| delay.high)),
        (2, Some(6.0))
    );
    assert_eq!(EffectsFile::decode(&file.encode()).unwrap(), file);

    // Each name of no system is refused: a list's, a slave's, a particle's system.
    let refused = |from: &str, to: &str| {
        let text = SMOKE.replacen(from, to, 1);
        Toml::parse::<EffectsFile>(&text).unwrap_err().to_string()
    };
    assert!(refused("system = \"smoke\"", "system = \"fire\"").contains("`fire`"));
    assert!(refused("system = \"spark\"", "system = \"flash\"").contains("`flash`"));
    let attached = refused("hollow = true", "hollow = true\n    attached = \"ember\"");
    assert!(attached.contains("`ember`"));
    // Keys out of order, or of one step twice, a key list empty, a number not finite and a step
    // of no length are refused.
    assert!(refused("at = 5", "at = 0").contains("`smoke`"));
    assert!(refused("at = 30", "at = 5").contains("`smoke`"));
    let empty = refused("alpha = [{ alpha = [1.0, 1.0], at = 0 }]", "alpha = []");
    assert!(empty.contains("`spark`"));
    assert!(refused("gravity = -0.01", "gravity = nan").contains("`smoke`"));
    assert!(refused("radius = [0.0, 3.0]", "radius = [0.0, inf]").contains("`tank_hit`"));
    assert!(refused("step_s = 0.033333335", "step_s = 0.0").contains("step"));
    // A square of more layers than 16, a smudge whose middle moves past its side's end or by
    // a jitter below 0, and a wind to and fro that may end before it starts, are refused; of 16,
    // a smudge moved to its side's end and round, they hold.
    let layers = |count: u8| {
        format!("shape = {{ kind = \"square\", facing = \"camera\", layers = {count} }}")
    };
    let square = layers(1);
    assert!(refused(&square, &layers(17)).contains("`smoke`"));
    assert!(EffectsFile::decode(SMOKE.replacen(&square, &layers(16), 1).as_bytes()).is_ok());
    let painted = SMOKE.lines().find(|line| line.contains("exsmoke")).unwrap();
    let smudge = |jitter: f32| format!("    draw = {{ kind = \"smudge\", jitter = {jitter:?} }}");
    assert!(refused(painted, &smudge(0.51)).contains("`smoke`"));
    assert!(refused(painted, &smudge(-0.01)).contains("`smoke`"));
    let smudged = EffectsFile::decode(SMOKE.replacen(painted, &smudge(0.5), 1).as_bytes());
    let smudged = smudged.unwrap();
    let draw = &smudged.systems()[&name("smoke")].draw;
    assert_eq!(
        (draw, draw.blend()),
        (&ParticleDraw::Smudge { jitter: 0.5 }, None)
    );
    assert_eq!(EffectsFile::decode(&smudged.encode()).unwrap(), smudged);
    assert!(refused("end = [5.5, 6.0]", "end = [0.5, 6.0]").contains("`smoke`"));
    let round =
        "turn = { kind = \"circular\", change = 0.15 }, start = [0.0, 0.5], end = [0.5, 6.0]";
    let pong = "turn = { kind = \"ping_pong\", change = 0.15, changes = [0.15, 0.45], least = 0.005 }, start = [0.0, 0.5], end = [5.5, 6.0]";
    assert!(EffectsFile::decode(SMOKE.replacen(pong, round, 1).as_bytes()).is_ok());
    // A file names how its wrecks meet the ground, none when it does not; one whose gravity
    // pulls up, or whose share passes 1, is refused.
    assert_eq!(file.wrecks(), WreckGround::default());
    let ground = "step_s = 0.033333335\nwrecks = { gravity_mps2 = -64.0, stiffness = 0.8, friction = 0.15, rest_mps = 15.0 }";
    let falls = SMOKE.replacen("step_s = 0.033333335", ground, 1);
    let falls = EffectsFile::decode(falls.as_bytes()).unwrap();
    assert_eq!(
        falls.wrecks(),
        WreckGround {
            gravity_mps2: -64.0,
            stiffness: 0.8,
            friction: 0.15,
            rest_mps: 15.0,
        }
    );
    assert_eq!(EffectsFile::decode(&falls.encode()).unwrap(), falls);
    let up = refused("step_s = 0.033333335", &ground.replace("-64.0", "1.0"));
    assert!(up.contains("ground"), "{up}");
    let past = refused("step_s = 0.033333335", &ground.replace("0.8", "1.5"));
    assert!(past.contains("ground"), "{past}");
    // A file names how its chassis ride, none when it does not; one whose share passes 1, or
    // whose lift falls up, is refused.
    assert_eq!(file.rides(), RidePhysics::default());
    let rides = "step_s = 0.033333335\nrides = { overlap_share = 0.8, rough = 5.0, rough_most = 0.5, ramp_end = 0.5, ramp_rise = 0.2, leave_kick = 0.025, lift_fall = 0.2, still_climb = 0.001, wheel_spring = 0.9, wheel_steer = 0.1 }";
    let ridden = SMOKE.replacen("step_s = 0.033333335", rides, 1);
    let ridden = EffectsFile::decode(ridden.as_bytes()).unwrap();
    assert_eq!(
        ridden.rides(),
        RidePhysics {
            overlap_share: 0.8,
            rough: 5.0,
            rough_most: 0.5,
            ramp_end: 0.5,
            ramp_rise: 0.2,
            leave_kick: 0.025,
            lift_fall: 0.2,
            still_climb: 0.001,
            wheel_spring: 0.9,
            wheel_steer: 0.1,
        }
    );
    assert_eq!(EffectsFile::decode(&ridden.encode()).unwrap(), ridden);
    let wide = refused("step_s = 0.033333335", &rides.replace("= 0.8", "= 1.5"));
    assert!(wide.contains("ride"), "{wide}");
    let up = refused(
        "step_s = 0.033333335",
        &rides.replace("lift_fall = 0.2", "lift_fall = -0.2"),
    );
    assert!(up.contains("ride"), "{up}");
    // A file names how its treads throw their dust and lay their tracks, none when it does not;
    // a scale below 0, a track of one edge or more opaque edges than all are refused.
    assert_eq!(file.treads(), TreadDust::default());
    assert_eq!(file.tracks(), None);
    let treads = "step_s = 0.033333335\n\
                  treads = { moving = 0.1, across = { base = 0.1, per_speed = 0.0167, most = 1.0 }, \
                  rise = { base = 0.1, per_speed = 0.0333, most = 1.0 }, \
                  count = { base = 0.1, per_speed = 0.0333, most = 1.0 } }\n\
                  tracks = { spacing = 10.0, lift = 2.0, edges = 100, opaque = 25, fade = 300.0, tracks = 100 }";
    let driven = SMOKE.replacen("step_s = 0.033333335", treads, 1);
    let driven = EffectsFile::decode(driven.as_bytes()).unwrap();
    let scale = |per_speed| SpeedScale {
        base: 0.1,
        per_speed,
        most: 1.0,
    };
    assert_eq!(
        driven.treads(),
        TreadDust {
            moving: 0.1,
            across: scale(0.0167),
            rise: scale(0.0333),
            count: scale(0.0333),
        }
    );
    assert_eq!(
        driven.tracks(),
        Some(TrackMarks {
            spacing: 10.0,
            lift: 2.0,
            edges: 100,
            opaque: 25,
            fade: 300.0,
            tracks: 100,
        })
    );
    assert_eq!(EffectsFile::decode(&driven.encode()).unwrap(), driven);
    // At 16 m a second, 0.125 + 16/32 = 0.625; at 64, 2.125, past its most of 1.
    let exact = SpeedScale {
        base: 0.125,
        per_speed: 1.0 / 32.0,
        most: 1.0,
    };
    assert_eq!([exact.at(16.0), exact.at(64.0)], [0.625, 1.0]);
    let below = refused("step_s = 0.033333335", &treads.replacen("0.1", "-0.1", 1));
    assert!(below.contains("dust"), "{below}");
    let single = refused(
        "step_s = 0.033333335",
        &treads.replace("edges = 100", "edges = 1"),
    );
    assert!(single.contains("tracks"), "{single}");
    let opaque = refused(
        "step_s = 0.033333335",
        &treads.replace("opaque = 25", "opaque = 101"),
    );
    assert!(opaque.contains("tracks"), "{opaque}");
}

fn tank_hit(fields: &mut EffectsFields) -> &mut EffectList {
    fields.lists.get_mut(&declared("tank_hit")).unwrap()
}

fn tracer(fields: &mut EffectsFields) -> &mut ListTracer {
    &mut tank_hit(fields).tracers[0]
}

#[test]
fn a_list_shakes_pulses_scorches_and_shoots_tracers_and_one_that_does_not_hold_is_refused() {
    // Shakes reach 150 units, at most 10 strong, keep 3/4 a step and still at 0.01; at most 20
    // pulses at once; up to 500 scorches of two cells, over 32768 vertices 0.0625 above the
    // ground. The tank's hit shakes by 2.5, pulses a yellow light of 30 that rises over 2 steps
    // and falls over 15, scorches 15 round of either cell, and shoots, half the time, a red
    // tracer 10 long and 0.3 wide at 600 units a second, fading out by its target.
    let shakes = r#"
    shakes = { range = 150.0, most = 10.0, keep = 0.75, still = 0.01 }
    pulses = 20
    scorches = { texture = "client/textures/art/textures/exscorch01.ktx2", cells = [{ low = [0.0, 0.25], high = [0.25, 0.0] }, { low = [0.375, 0.25], high = [0.625, 0.0] }], most = 500, vertices = 32768, lift = 0.0625 }
"#;
    let list = "
    [lists.tank_hit]
    shake = 2.5
    pulses = [{ color = [1.0, 1.0, 0.5], radius = 30.0, rise = 2, fall = 15 }]
    scorches = [{ radius = 15.0, first = 0, last = 1 }]
    tracers = [{ length = 10.0, width = 0.3, color = [1.0, 0.0, 0.0], speed = 600.0, decay = 1.0, chance = 0.5 }]
";
    let text = format!("{shakes}{SMOKE}{list}");
    let file = EffectsFile::decode(text.as_bytes()).unwrap();
    assert_eq!(
        file.shakes(),
        Some(ShakeCarry {
            range: 150.0,
            most: 10.0,
            keep: 0.75,
            still: 0.01,
        })
    );
    assert_eq!(file.pulses(), 20);
    let hit = &file.lists()[&declared("tank_hit")];
    assert_eq!(hit.shake, Some(2.5));
    assert_eq!(
        hit.pulses,
        [LightPulse {
            color: [1.0, 1.0, 0.5],
            radius: 30.0,
            rise: 2,
            fall: NonZeroU32::new(15).unwrap(),
        }]
    );
    assert_eq!(
        hit.scorches,
        [ListScorch {
            radius: 15.0,
            first: 0,
            last: 1,
        }]
    );
    assert_eq!(
        hit.tracers,
        [ListTracer {
            length: 10.0,
            width: 0.3,
            color: [1.0, 0.0, 0.0],
            speed: 600.0,
            decay: 1.0,
            chance: 0.5,
        }]
    );
    let marks = file.scorches().unwrap();
    assert_eq!(
        (
            marks.texture.as_str(),
            marks.most,
            marks.vertices,
            marks.lift
        ),
        (
            "client/textures/art/textures/exscorch01.ktx2",
            500,
            32768,
            0.0625
        )
    );
    assert_eq!(
        marks.cells[1],
        ScorchCell {
            low: [0.375, 0.25],
            high: [0.625, 0.0],
        }
    );
    assert_eq!(EffectsFile::decode(&file.encode()).unwrap(), file);
    // A file of none leaves them out as it writes, and reads back as none.
    let plain = EffectsFile::decode(SMOKE.as_bytes()).unwrap();
    assert_eq!(plain.shakes(), None);
    assert_eq!(plain.pulses(), 0);
    assert_eq!(plain.scorches(), None);
    let written = String::from_utf8(plain.encode()).unwrap();
    assert!(!written.contains("shakes"));
    assert!(!written.contains("pulses"));
    assert!(!written.contains("scorches"));

    let fields = || Toml::parse::<EffectsFields>(&text).unwrap();
    let refused = |change: fn(&mut EffectsFields)| {
        let mut fields = fields();
        change(&mut fields);
        EffectsFile::new(fields).unwrap_err()
    };
    // A carry of no range, of a share kept of 1 or of a still at its most.
    assert_eq!(
        refused(|fields| fields.shakes.as_mut().unwrap().range = 0.0),
        EffectsError::Shakes
    );
    assert_eq!(
        refused(|fields| fields.shakes.as_mut().unwrap().keep = 1.0),
        EffectsError::Shakes
    );
    assert_eq!(
        refused(|fields| fields.shakes.as_mut().unwrap().still = 10.0),
        EffectsError::Shakes
    );
    // A shake of none or of no finite strength, a pulse of no radius or of a channel past 1.
    let list = EffectsError::List(declared("tank_hit"));
    assert_eq!(refused(|fields| tank_hit(fields).shake = Some(0.0)), list);
    assert_eq!(
        refused(|fields| tank_hit(fields).shake = Some(f32::INFINITY)),
        list
    );
    assert_eq!(
        refused(|fields| tank_hit(fields).pulses[0].radius = 0.0),
        list
    );
    assert_eq!(
        refused(|fields| tank_hit(fields).pulses[0].color[2] = 1.5),
        list
    );
    // A scorch of no radius, of its cells backwards, of a cell past the marks', or of a file of
    // no marks.
    assert_eq!(
        refused(|fields| tank_hit(fields).scorches[0].radius = 0.0),
        list
    );
    assert_eq!(
        refused(|fields| tank_hit(fields).scorches[0].first = 2),
        list
    );
    assert_eq!(
        refused(|fields| tank_hit(fields).scorches[0].last = 2),
        list
    );
    assert_eq!(refused(|fields| fields.scorches = None), list);
    // A tracer of no speed, of no width, of a chance of none or past 1, or of a channel past 1.
    assert_eq!(refused(|fields| tracer(fields).speed = 0.0), list);
    assert_eq!(refused(|fields| tracer(fields).width = 0.0), list);
    assert_eq!(refused(|fields| tracer(fields).chance = 0.0), list);
    assert_eq!(refused(|fields| tracer(fields).chance = 1.5), list);
    assert_eq!(refused(|fields| tracer(fields).color[1] = -0.5), list);
    // Marks of no cell, no mark or a lift not finite.
    assert_eq!(
        refused(|fields| fields.scorches.as_mut().unwrap().cells.clear()),
        list
    );
    assert_eq!(
        refused(|fields| fields.scorches.as_mut().unwrap().most = 0),
        EffectsError::Scorches
    );
    assert_eq!(
        refused(|fields| fields.scorches.as_mut().unwrap().lift = f32::NAN),
        EffectsError::Scorches
    );
}

#[test]
fn a_list_plays_its_sounds_and_a_sound_that_does_not_hold_or_is_not_held_is_refused() {
    // The tank's hit plays its smoke and a sound of three files drawn in turn, its start and its
    // end, 10 to 30 ms apart, looping while held, 60 % loud, losing
    // up to 15 % of it a play, 2 % lower to 2 % higher, at most 3 at once, the fourth stopping the
    // oldest, full to 175 m and silent at 800, for everyone, unheard past its range or where they
    // do not see, muffled to half its frequencies off the screen.
    let sound = r#"
        [sounds.tank_boom]
        files = ["client/sounds/a.wav", "client/sounds/b.wav", "client/sounds/c.wav"]
        attack = ["client/sounds/start.wav"]
        decay = ["client/sounds/end.wav"]
        delay_ms = [10, 30]
        loops = "held"
        pick = "in_turn"
        volume = 0.6
        loss = 0.15
        pitch = [0.98, 1.02]
        limit = { count = 3, interrupt = true }
        range = { full = 175.0, silent = 800.0 }
        heard_by = "everyone"
        cull = "far_or_unseen"
        low_pass = 0.5

        [sounds.click]
        files = ["client/sounds/click.wav"]
        volume = 1.0
        heard_by = "owner"

        [sounds.lowpower]
        files = ["client/speech/eupower.wav"]
        volume = 1.0
        class = "speech"
        heard_by = "everyone"
    "#;
    let text = format!("{SMOKE}\n    [lists.tank_hit]\n    sounds = [\"tank_boom\"]\n{sound}");
    let file = EffectsFile::decode(text.as_bytes()).unwrap();
    let name = |text: &str| DeclaredName::new(text).unwrap();
    assert_eq!(file.lists()[&name("tank_hit")].sounds, [name("tank_boom")]);
    let path = |text: &str| PackagePath::parse(text).unwrap();
    assert_eq!(
        file.sounds()[&name("tank_boom")],
        SoundEvent {
            files: vec![
                path("client/sounds/a.wav"),
                path("client/sounds/b.wav"),
                path("client/sounds/c.wav"),
            ],
            attack: vec![path("client/sounds/start.wav")],
            decay: vec![path("client/sounds/end.wav")],
            delay_ms: [10, 30],
            loops: SoundLoops::Held,
            pick: SoundPick::InTurn,
            volume: 0.6,
            loss: 0.15,
            pitch: [0.98, 1.02],
            limit: Some(SoundLimit {
                count: NonZeroU16::new(3).unwrap(),
                interrupt: true,
            }),
            range: Some(SoundRange {
                full: 175.0,
                silent: 800.0,
            }),
            class: SoundClass::Effect,
            heard_by: Hearers::Everyone,
            cull: SoundCull::FarOrUnseen,
            low_pass: Some(0.5),
        }
    );
    // A sound of no field it may leave out draws at random, loses nothing, plays at its own
    // pitch with no limit, and flat; one of speech plays in its class.
    assert_eq!(
        file.sounds()[&name("click")],
        SoundEvent {
            files: vec![path("client/sounds/click.wav")],
            attack: Vec::new(),
            decay: Vec::new(),
            delay_ms: [0, 0],
            loops: SoundLoops::ONCE,
            pick: SoundPick::Random,
            volume: 1.0,
            loss: 0.0,
            pitch: [1.0, 1.0],
            limit: None,
            range: None,
            class: SoundClass::Effect,
            heard_by: Hearers::Owner,
            cull: SoundCull::Never,
            low_pass: None,
        }
    );
    let speech = &file.sounds()[&name("lowpower")];
    assert_eq!(
        (speech.class, speech.range, speech.heard_by),
        (SoundClass::Speech, None, Hearers::Everyone)
    );
    assert_eq!(EffectsFile::decode(&file.encode()).unwrap(), file);
    // The one way in refuses each part that does not hold, a writer's as a read's: a step of no
    // time, a list of a system or a sound the file lacks, a sound of no file, a wreck that falls
    // up, dust thrown by no speed, tracks of one edge and a shake that never stills.
    let fields = || Toml::parse::<EffectsFields>(&text).unwrap();
    assert_eq!(EffectsFile::new(fields()), Ok(file));
    let refused = |change: fn(&mut EffectsFields)| {
        let mut fields = fields();
        change(&mut fields);
        EffectsFile::new(fields).unwrap_err()
    };
    assert_eq!(refused(|fields| fields.step_s = 0.0), EffectsError::Step);
    assert_eq!(
        refused(|fields| drop(fields.systems.remove(&declared("smoke")))),
        EffectsError::Unknown(declared("smoke"))
    );
    assert_eq!(
        refused(|fields| drop(fields.sounds.remove(&declared("tank_boom")))),
        EffectsError::UnknownSound(declared("tank_boom"))
    );
    assert_eq!(
        refused(|fields| fields
            .sounds
            .get_mut(&declared("click"))
            .unwrap()
            .files
            .clear()),
        EffectsError::Sound(declared("click"))
    );
    assert_eq!(
        refused(|fields| fields.wrecks.gravity_mps2 = 1.0),
        EffectsError::Wrecks
    );
    assert_eq!(
        refused(|fields| fields.rides.wheel_steer = f32::NAN),
        EffectsError::Rides
    );
    assert_eq!(
        refused(|fields| fields.treads.moving = -1.0),
        EffectsError::Treads
    );
    let tracks = |fields: &mut EffectsFields| {
        fields.tracks = Some(TrackMarks {
            spacing: 10.0,
            lift: 2.0,
            edges: 1,
            opaque: 0,
            fade: 300.0,
            tracks: 1,
        });
    };
    assert_eq!(refused(tracks), EffectsError::Tracks);
    // A shake that keeps all its strength never stills.
    let shakes = |fields: &mut EffectsFields| {
        fields.shakes = Some(ShakeCarry {
            range: 150.0,
            most: 10.0,
            keep: 1.0,
            still: 0.01,
        });
    };
    assert_eq!(refused(shakes), EffectsError::Shakes);

    // A list's sound the file lacks, a sound of no file, a delay out of order, a volume past 1, a
    // pitch out of order or of no rate, a range whose silence is not past its full volume, a low
    // pass of nothing or past all, a flat sound's cull, and a speech of a range are refused.
    let refused = |from: &str, to: &str| {
        let text = text.replacen(from, to, 1);
        Toml::parse::<EffectsFile>(&text).unwrap_err().to_string()
    };
    assert!(refused("sounds = [\"tank_boom\"]", "sounds = [\"thud\"]").contains("`thud`"));
    let files = "files = [\"client/sounds/click.wav\"]";
    assert!(refused(files, "files = []").contains("`click`"));
    assert!(refused("[10, 30]", "[30, 10]").contains("`tank_boom`"));
    assert!(refused("volume = 1.0", "volume = 1.5").contains("`click`"));
    assert!(refused("[0.98, 1.02]", "[1.02, 0.98]").contains("`tank_boom`"));
    assert!(refused("[0.98, 1.02]", "[0.0, 1.02]").contains("`tank_boom`"));
    assert!(refused("silent = 800.0", "silent = 175.0").contains("`tank_boom`"));
    assert!(refused("full = 175.0", "full = -1.0").contains("`tank_boom`"));
    assert!(refused("low_pass = 0.5", "low_pass = 0.0").contains("`tank_boom`"));
    assert!(refused("low_pass = 0.5", "low_pass = 1.0").contains("`tank_boom`"));
    let owner = "heard_by = \"owner\"";
    let culled = "heard_by = \"owner\"\n        cull = \"far\"";
    assert!(refused(owner, culled).contains("`click`"));
    let ranged = "class = \"speech\"\n        range = { full = 1.0, silent = 2.0 }";
    assert!(refused("class = \"speech\"", ranged).contains("`lowpower`"));
}
