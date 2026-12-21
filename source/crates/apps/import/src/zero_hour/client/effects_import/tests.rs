use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, TAU};
use std::fmt::Write;

use campfire_client_files::{
    DeathFall, DeathLook, DieLook, EffectsFile, FallStage, GroundDeath, StateSystem,
};

use super::*;
use crate::zero_hour::format::ini::audio_ini::AudioIni;
use crate::zero_hour::format::ini::fx_list_ini::samples::FX_LISTS;
use crate::zero_hour::format::ini::game_data_ini::GameDataIni;
use crate::zero_hour::format::ini::object_ini::ObjectFiles;
use crate::zero_hour::format::ini::particle_system_ini::samples::PARTICLE_SYSTEMS;
use crate::zero_hour::format::ini::weapon_ini::samples::WEAPONS;
use crate::zero_hour::format::wav::samples::wav;
use crate::zero_hour::loss::import_loss::ImportLoss;
use crate::zero_hour::loss::sound_drop_cause::SoundDropCause;
use crate::zero_hour::samples::declared;

/// The audio of the sounds the samples name: the quiet list's hush and the cannon's fire, each a
/// file of its own.
const AUDIO: &str = "AudioEvent Hush\n  Sounds = hush\n  Volume = 50\n  PitchShift = 0 0\n  MinRange = 175\n  MaxRange = 800\n  Type = world everyone\nEnd\n\
                     AudioEvent TankCannonFire\n  Sounds = cannon\n  Volume = 100\n  PitchShift = 0 0\n  MinRange = 175\n  MaxRange = 800\n  Type = world everyone\nEnd\n";

/// The archives' files of the sounds of `AUDIO`, each a PCM WAV.
fn sound_file(path: &ArchivePath) -> Option<Vec<u8>> {
    let held = [
        "data\\audio\\sounds\\hush.wav",
        "data\\audio\\sounds\\cannon.wav",
    ];
    let pcm = wav([1, 1, 2, 16], 22_050, None, &[0, 0]);
    held.contains(&path.as_str()).then_some(pcm)
}

/// The effects of the systems of `systems` and the lists of `lists`, of a cap of 2,500, each
/// texture in `Art\Textures\` but those of names starting `Lost`, of no sound, what they drop
/// written to `losses`.
fn effects(systems: &str, lists: &str, losses: &mut LossLog) -> EffectsImport {
    let audio = AudioIni::default();
    let mut sounds = SoundImport::new(
        &audio,
        None,
        |path: &ArchivePath| Ok(sound_file(path)),
        |_: &PackagePath, _: &[u8]| Ok(()),
    );
    carried((systems, lists), &[], &mut sounds, losses)
}

/// The effects of `effects`', the systems of `trails` carried by projectiles, the lists' sounds
/// of `sounds`, of weapons that fire `FX_Blast` at 600 units a second and `FX_Mixed` at 300 and
/// 900.
fn carried<R, W>(
    (systems, lists): (&str, &str),
    trails: &[&str],
    sounds: &mut SoundImport<'_, R, W>,
    losses: &mut LossLog,
) -> EffectsImport
where
    R: FnMut(&ArchivePath) -> Result<Option<Vec<u8>>, ZeroHourError>,
    W: FnMut(&PackagePath, &[u8]) -> Result<(), ZeroHourError>,
{
    let mut particles = ParticleSystemIni::default();
    particles.read(systems.as_bytes()).unwrap();
    let mut effects = FxListIni::default();
    effects.read(lists.as_bytes()).unwrap();
    let mut weapons = WeaponIni::default();
    let fired = "Weapon BlastGun\n  WeaponSpeed = 600\n  FireFX = FX_Blast\nEnd\n\
                 Weapon MixGunA\n  WeaponSpeed = 300\n  FireFX = FX_Mixed\nEnd\n\
                 Weapon MixGunB\n  WeaponSpeed = 900\n  FireFX = FX_Mixed\nEnd\n";
    weapons.read(fired.as_bytes()).unwrap();
    let sources = EffectSources {
        systems: &particles,
        lists: &effects,
        weapons: &weapons,
        trails,
        cap: 2500,
        shakes: GameDataIni::default().shakes,
        texture: |name: &str| {
            (!name.starts_with("Lost")).then(|| ArchivePath::of(&format!("art\\textures\\{name}")))
        },
    };
    EffectsImport::of(sources, sounds, losses).unwrap()
}

fn dropped(name: &str, cause: EffectDropCause) -> ImportLoss {
    ImportLoss::Effect(Dropped::of(name, cause))
}

#[test]
fn a_list_s_systems_convert_on_the_engine_s_axes_and_what_the_slice_leaves_is_counted() {
    let mut losses = LossLog::default();
    let effects = effects(PARTICLE_SYSTEMS, FX_LISTS, &mut losses);
    // The quiet list holds a sound of no event alone, so it goes, its sound written down.
    assert_eq!(
        losses.finish(),
        [ImportLoss::Sound(Dropped::of(
            "Hush",
            SoundDropCause::NoEvent
        ))]
    );
    let textures = effects.textures.clone();
    let file = &EffectsFile::new(effects.finish(BTreeMap::new())).unwrap();
    assert_eq!((file.step_s(), file.cap()), (1.0 / 30.0, 2500));
    // Of lists that scorch nothing, the file holds no marks.
    assert_eq!(file.scorches(), None);
    assert_eq!(
        file.lists().keys().collect::<Vec<_>>(),
        [&declared("fx_tankhit")]
    );
    // Of its event, the quiet list plays its sound alone, which the file holds.
    let mut audio = AudioIni::default();
    audio.read(AUDIO.as_bytes()).unwrap();
    let mut sounds = SoundImport::new(
        &audio,
        None,
        |path: &ArchivePath| Ok(sound_file(path)),
        |_: &PackagePath, _: &[u8]| Ok(()),
    );
    let mut losses = LossLog::default();
    let samples = (PARTICLE_SYSTEMS, FX_LISTS);
    let heard = carried(samples, &[], &mut sounds, &mut losses);
    // Its file is built once, of the sounds the import named: a list's sound the file lacks is
    // refused, as the file holds each name its lists play.
    let heard = EffectsFile::new(heard.finish(sounds.events().clone())).unwrap();
    let quiet = &heard.lists()[&declared("fx_quiet")];
    assert_eq!(
        (quiet.systems.len(), &*quiet.sounds),
        (0, &[declared("hush")][..])
    );
    assert_eq!(heard.sounds()[&declared("hush")].volume, 0.5);
    let unheard = carried(samples, &[], &mut sounds, &mut losses);
    assert!(EffectsFile::new(unheard.finish(BTreeMap::new())).is_err());
    // The hit shakes the view by a subtle shake's 0.5 and pulses nothing.
    let tank_hit = &file.lists()[&declared("fx_tankhit")];
    assert_eq!((tank_hit.shake, tank_hit.pulses.len()), (Some(0.5), 0));
    let hit = &tank_hit.systems;
    assert_eq!(hit.len(), 2);
    assert_eq!(
        (&hit[0].system, hit[0].count, hit[0].delay),
        (&declared("spark"), 1, None)
    );
    assert_eq!(hit[0].rotation, Quat::IDENTITY);
    // The smoke twice, 0 to 3 out, after 100 to 200 ms, 3 to 6 steps of 1/30 s.
    assert_eq!((&hit[1].system, hit[1].count), (&declared("smoketrail"), 2));
    assert_eq!(
        hit[1].radius,
        Spread {
            low: 0.0,
            high: 3.0
        }
    );
    assert_eq!(
        hit[1].delay,
        Some(Spread {
            low: 3.0,
            high: 6.0
        })
    );

    // Both systems play, the smoke as the hit's and as the spark's slave; each texture once.
    assert_eq!(file.systems().len(), 2);
    assert_eq!(
        textures,
        BTreeSet::from(
            ["art\\textures\\exsmoke.tga", "art\\textures\\exspark.tga"].map(ArchivePath::of)
        )
    );
    let smoke = &file.systems()[&declared("smoketrail")];
    // `WEAPON_TRAIL`, the tenth priority from the lowest.
    assert_eq!(
        (smoke.rank, smoke.draw.blend()),
        (Some(9), Some(Blend::Alpha))
    );
    let ParticleDraw::Painted { texture, .. } = &smoke.draw else {
        panic!("a smoke is painted")
    };
    assert_eq!(
        texture.as_str(),
        "client/textures/art/textures/exsmoke.ktx2"
    );
    // The game's drift up, its `z`, is the engine's `y`.
    assert_eq!(smoke.drift, Vec3::new(0.0, 0.1, 0.0));
    // Its alpha's fourth key, of frame 0, ends them, and its color's third.
    let alpha: Vec<(Spread, u32)> = smoke.alpha.iter().map(|key| (key.alpha, key.at)).collect();
    assert_eq!(
        alpha,
        [
            (Spread::ZERO, 0),
            (
                Spread {
                    low: 0.5,
                    high: 0.75
                },
                5
            ),
            (Spread::ZERO, 30)
        ]
    );
    let color: Vec<u32> = smoke.color.iter().map(|key| key.at).collect();
    assert_eq!(color, [0, 20]);
    assert_eq!(
        (smoke.velocity, smoke.volume, smoke.hollow),
        (
            EmissionVelocity::Cylindrical {
                radial: Spread {
                    low: 0.1,
                    high: 0.2
                },
                normal: Spread {
                    low: 1.0,
                    high: 1.5
                },
            },
            EmissionVolume::Cylinder {
                radius: 3.0,
                length: 2.0
            },
            true
        )
    );
    assert_eq!((&smoke.slave, &smoke.attached), (&None, &None));
    let spark = &file.systems()[&declared("spark")];
    assert_eq!((spark.rank, spark.draw.blend()), (None, Some(Blend::Add)));
    // The slave's particles stand off by the smoke's own offset, the game's (4, 5, 6), on the
    // engine's axes (4, 6, −5), where the spark's own (1, 2, 3) offsets no slave of its own.
    assert_eq!(
        spark.slave,
        Some(SlaveSystem {
            system: declared("smoketrail"),
            offset: Vec3::new(4.0, 6.0, -5.0),
        })
    );
    assert_eq!(spark.alpha.len(), 1);
}

#[test]
fn a_list_s_shakes_add_and_its_pulses_scorches_and_tracers_draw_or_drop_as_the_game_draws_them() {
    // A severe and a strong shake, 5 and 2.5; a pulse of 30 that rises over 100 ms and falls over
    // 500, 3 and 15 frames; one of 19, which the game lights none of, and of 20, which it does;
    // one sized by its object, of a `Radius` of 100; one that never falls; a scorch of 15 at
    // random, one of the shadow's 250, and one of no radius; a tracer of 300 units a second, one
    // of its weapon's 600, of a chance of 2, and one of no chance. A tracer of its weapons' speed
    // takes the first of two, and of no weapon's goes with its list.
    let lists = "FXList FX_Mixed
  Tracer
  End
End
FXList FX_Unfired
  Tracer
  End
End
FXList FX_Blast
  Tracer
    Length = 20
    Width = 0.5
    Color = R:255 G:0 B:51
    Speed = 300
    DecayAt = 0.5
    Probability = 0.7
  End
  Tracer
    Probability = 2
  End
  Tracer
    Probability = 0
  End
  TerrainScorch
    Type = RANDOM
    Radius = 15
  End
  TerrainScorch
    Type = SHADOW_SCORCH
    Radius = 250
  End
  TerrainScorch
    Type = SCORCH_2
  End
  ViewShake
    Type = SEVERE
  End
  ViewShake
    Type = STRONG
  End
  LightPulse
    Color = R:255 G:0 B:51
    Radius = 30
    IncreaseTime = 100
    DecreaseTime = 500
  End
  LightPulse
    Radius = 19
    DecreaseTime = 500
  End
  LightPulse
    Radius = 20
    DecreaseTime = 1
  End
  LightPulse
    Radius = 100
    RadiusAsPercentOfObjectSize = 150%
    DecreaseTime = 2333
  End
  LightPulse
    Radius = 60
  End
End
FXList FX_Dark
  LightPulse
    Radius = 10
    DecreaseTime = 500
  End
End
";
    let mut losses = LossLog::default();
    let effects = effects(PARTICLE_SYSTEMS, lists, &mut losses);
    assert_eq!(
        losses.finish(),
        [
            dropped("FX_Blast", EffectDropCause::Tracer),
            dropped("FX_Blast", EffectDropCause::TerrainScorch),
            dropped("FX_Blast", EffectDropCause::LightPulse),
            dropped("FX_Blast", EffectDropCause::PulseSize),
            dropped("FX_Dark", EffectDropCause::LightPulse),
            dropped("FX_Mixed", EffectDropCause::TracerSpeed),
            dropped("FX_Unfired", EffectDropCause::TracerSpeed),
        ]
    );
    // The scorches' texture converts with the systems'.
    assert!(
        effects
            .textures
            .contains(&ArchivePath::of("art\\textures\\EXScorch01.tga"))
    );
    let file = EffectsFile::new(effects.finish(BTreeMap::new())).unwrap();
    // Up to 500 scorches over 32768 vertices, 0.625 / 10 m up; five cells, the fifth, the
    // shadow's, the second of the second row: `u` from 1 × 1.5 / 4 = 0.375 to 0.625, and `v`
    // from 0.625 at the least `z`, the game's most `y`, down to 0.375.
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
    assert_eq!(marks.cells.len(), 5);
    assert_eq!(
        marks.cells[0],
        ScorchCell {
            low: [0.0, 0.25],
            high: [0.25, 0.0],
        }
    );
    assert_eq!(
        marks.cells[4],
        ScorchCell {
            low: [0.375, 0.625],
            high: [0.625, 0.375],
        }
    );
    // The shakes reach the game's 150, at most its 10, keeping 3/4 a step to 0.01; 20 pulses.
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
    // The dark and the unfired lists, of nothing left, go.
    assert_eq!(
        file.lists().keys().collect::<Vec<_>>(),
        [&declared("fx_blast"), &declared("fx_mixed")]
    );
    let tracer = |length, width, color, speed, decay, chance| ListTracer {
        length,
        width,
        color,
        speed,
        decay,
        chance,
    };
    assert_eq!(
        file.lists()[&declared("fx_mixed")].tracers,
        [tracer(10.0, 1.0, [1.0; 3], 300.0, 1.0, 1.0)]
    );
    let blast = &file.lists()[&declared("fx_blast")];
    assert_eq!(blast.shake, Some(7.5));
    // The random scorch draws from the four scorches, the shadow's is the fifth cell alone.
    let scorch = |radius, first, last| ListScorch {
        radius,
        first,
        last,
    };
    assert_eq!(blast.scorches, [scorch(15.0, 0, 3), scorch(250.0, 4, 4)]);
    assert_eq!(
        blast.tracers,
        [
            tracer(20.0, 0.5, [1.0, 0.0, 0.2], 300.0, 0.5, 0.7),
            tracer(10.0, 1.0, [1.0; 3], 600.0, 1.0, 1.0),
        ]
    );
    // ⌈1 ms × 0.03⌉ is a frame; ⌈2333 × 0.03⌉ = ⌈69.99⌉ = 70.
    let fall = |frames| NonZeroU32::new(frames).unwrap();
    assert_eq!(
        blast.pulses,
        [
            LightPulse {
                color: [1.0, 0.0, 0.2],
                radius: 30.0,
                rise: 3,
                fall: fall(15),
            },
            LightPulse {
                color: [0.0; 3],
                radius: 20.0,
                rise: 0,
                fall: fall(1),
            },
            LightPulse {
                color: [0.0; 3],
                radius: 100.0,
                rise: 0,
                fall: fall(70),
            },
        ]
    );
}

#[test]
fn a_system_nothing_plays_goes_and_a_name_of_no_system_or_a_system_drawn_otherwise_drops() {
    // A streak, a volume on the ground, a drawable, a smudge and a particle of a smudge's texture,
    // and winds to and fro, one that may end before it starts.
    let systems = "ParticleSystem Shown
  Shader = ALPHA
  Type = PARTICLE
  ParticleName = Shown.tga
  SlaveSystem = Nowhere
  PerParticleAttachedSystem = Streaky
  WindMotion = PingPong
  VelocityType = ORTHO
  VelOrthoX = 1 2
  VelOrthoY = 3 4
  VelOrthoZ = 5 6
  VolumeType = BOX
  VolBoxHalfSize = X:1 Y:2 Z:3
  Alpha1 = 0.5 0.5 10
  Alpha2 = 0.1 0.1 4
  Alpha3 = 0.2 0.2 10
  Alpha4 = 0.3 0.3 20
End
ParticleSystem Streaky
  Shader = ALPHA
  Type = STREAK
  ParticleName = Streak.tga
End
ParticleSystem Glow
  Shader = ADDITIVE
  Type = VOLUME_PARTICLE
  ParticleName = Glow.tga
  IsGroundAligned = Yes
End
ParticleSystem Shards
  Shader = NONE
  Type = DRAWABLE
  ParticleName = GlassShard01
End
ParticleSystem Smudged
  Shader = ALPHA
  Type = SMUDGE
  ParticleName = Haze.tga
  Alpha1 = 0.5 0.5 0
  Alpha2 = 0.0 0.0 10
End
ParticleSystem Microwave
  Shader = ADDITIVE
  Type = PARTICLE
  ParticleName = smudge.tga
  AngleZ = -0.5 0.5
  AngularRateZ = 0.1 0.2
  IsParticleUpTowardsEmitter = Yes
  Alpha1 = 1.0 1.0 0
  Alpha2 = 0.5 0.5 10
  Color1 = R:0 G:0 B:0 0
  Color2 = R:255 G:255 B:255 3
  ColorScale = 1 2
End
ParticleSystem Gusty
  Shader = ALPHA
  Type = PARTICLE
  ParticleName = Gusty.tga
  WindMotion = PingPong
  WindPingPongStartAngleMax = 6
End
ParticleSystem Plain
  Type = PARTICLE
  ParticleName = Plain.tga
End
ParticleSystem Faded
  Shader = ADDITIVE
  Type = PARTICLE
  ParticleName = LostFaded.tga
End
ParticleSystem Unplayed
  Shader = ADDITIVE
  Type = PARTICLE
  ParticleName = Unplayed.tga
End
";
    let lists = "FXList FX_Mixed
  ParticleSystem
    Name = Shown
    RotateY = 90
    RotateZ = 90
  End
  ParticleSystem
    Name = Missing
  End
  ParticleSystem
    Name = Plain
  End
  ParticleSystem
    Name = Faded
  End
  ParticleSystem
    Name = Shown
    Count = 0
  End
  ParticleSystem
    Name = Glow
  End
  ParticleSystem
    Name = Shards
  End
  ParticleSystem
    Name = Smudged
  End
  ParticleSystem
    Name = Gusty
  End
  ParticleSystem
    Name = Microwave
  End
  TerrainScorch
  End
End
";
    let mut losses = LossLog::default();
    let effects = effects(systems, lists, &mut losses);
    let effects_textures = effects.textures.clone();
    // Each system drops by its cause as the systems read, then each list's nugget, then each
    // system kept by its wind and its names; the system nothing plays goes and is no loss, and
    // so does the drawable, which the game draws nothing of.
    assert_eq!(
        losses.finish(),
        [
            dropped("Faded", EffectDropCause::Texture),
            dropped("Plain", EffectDropCause::Shader),
            dropped("FX_Mixed", EffectDropCause::NoSystem),
            dropped("FX_Mixed", EffectDropCause::TerrainScorch),
            dropped("Gusty", EffectDropCause::Wind),
            dropped("Shown", EffectDropCause::NoSystem),
        ]
    );
    let file = &EffectsFile::new(effects.finish(BTreeMap::new())).unwrap();
    let kept = ["glow", "gusty", "microwave", "shown", "smudged", "streaky"].map(declared);
    assert_eq!(file.systems().keys().collect::<Vec<_>>(), kept.each_ref());
    // The shown system's entry, of count 0 none, the glow's, the smudge's, the gusty's and the
    // microwave's; the shown's slave of no system goes, and its particles carry the streak.
    let mixed = &file.lists()[&declared("fx_mixed")].systems;
    let entries = mixed.iter().map(|entry| &entry.system).collect::<Vec<_>>();
    assert_eq!(entries, [&kept[3], &kept[0], &kept[4], &kept[1], &kept[2]]);
    let shown = &file.systems()[&declared("shown")];
    assert_eq!(
        (&shown.slave, &shown.attached),
        (&None, &Some(kept[5].clone()))
    );
    // A particle draws a square facing the camera in its shader's blend, a volume one in the
    // game's 6 layers, on the ground for one aligned to it, and a streak its strip; a smudge and
    // a particle of a texture named `SMUDGE.`, case ignored, a smudge moved by 6 % of its side,
    // of no texture.
    let draws = kept
        .each_ref()
        .map(|name| match &file.systems()[name].draw {
            ParticleDraw::Painted { blend, shape, .. } => (Some(*blend), Some(*shape), None),
            ParticleDraw::Smudge { jitter } => (None, None, Some(*jitter)),
        });
    let square = |blend, facing, layers| {
        let layers = NonZeroU8::new(layers).unwrap();
        let shape = ParticleShape::Square { facing, layers };
        (Some(blend), Some(shape), None)
    };
    let smudge = (None, None, Some(0.06));
    let streak = ParticleShape::Streak {
        facing: ParticleFacing::Camera,
    };
    let expected = [
        square(Blend::Add, ParticleFacing::Ground, 6),
        square(Blend::Alpha, ParticleFacing::Camera, 1),
        smudge,
        square(Blend::Alpha, ParticleFacing::Camera, 1),
        smudge,
        (Some(Blend::Alpha), Some(streak), None),
    ];
    assert_eq!(draws, expected);
    let smudged =
        |path: &ArchivePath| path.as_str().contains("smudge") || path.as_str().contains("Haze");
    assert!(!effects_textures.iter().any(smudged));
    // A smudge draws square to the view, tinted by the game's smudge color, 255, 238 and 221 of
    // 255, whatever its colors; an additive one of its first alpha, which the game never moves,
    // and one mixed by its alpha of its keys.
    let microwave = &file.systems()[&kept[2]];
    let still = Spread {
        low: 0.0,
        high: 0.0,
    };
    assert_eq!(
        (
            microwave.angle,
            microwave.angular_rate,
            microwave.color_scale
        ),
        (still, still, still)
    );
    assert!(!microwave.up_towards_emitter);
    let tint = [ColorKey {
        color: [1.0, 238.0 / 255.0, 221.0 / 255.0],
        at: 0,
    }];
    assert_eq!(microwave.color, tint);
    let alphas = |name: &DeclaredName| {
        let keys = file.systems()[name].alpha.iter();
        keys.map(|key| (key.alpha.low, key.at)).collect::<Vec<_>>()
    };
    assert_eq!(alphas(&kept[2]), [(1.0, 0)]);
    assert_eq!(alphas(&kept[4]), [(0.5, 0), (0.0, 10)]);
    // The shown's wind turns to and fro from 0.15 a step, by 0.15 to 0.45 at each end, at least
    // 0.005, from 0 to π/4 and to 2π − π/4 to 2π, pushing 2 × 0.7 to 1.3 within 75 and none from
    // 200; the gusty's, whose start may pass its end, goes, as does any of the others'.
    let spread = |low, high| Spread { low, high };
    let wind = ParticleWind {
        turn: WindTurn::PingPong {
            change: 0.15,
            changes: spread(0.15, 0.45),
            least: 0.005,
        },
        start: spread(0.0, FRAC_PI_4),
        end: spread(TAU - FRAC_PI_4, TAU),
        push: spread(1.4, 2.6),
        full: 75.0,
        reach: 200.0,
    };
    let winds = kept.each_ref().map(|name| file.systems()[name].wind);
    assert_eq!(winds, [None, None, None, Some(wind), None, None]);
    // The game turns the entry's frame 90° about its y, then 90° about its z: about the engine's
    // −z, then its y. A point on the game's x turns about its z to its y, the engine's −z, which
    // the turn about its y keeps.
    let turned = mixed[0].rotation * Vec3::X;
    assert!(turned.abs_diff_eq(Vec3::NEG_Z, 1e-6), "{turned}");
    let check = Quat::from_rotation_z(-FRAC_PI_2) * Quat::from_rotation_y(FRAC_PI_2);
    assert!(mixed[0].rotation.abs_diff_eq(check, 1e-6));
    // The game's speeds along its y, 3 to 4, are the engine's along −z, −4 to −3; its box's half
    // sizes keep their sign.
    assert_eq!(
        (shown.velocity, shown.volume),
        (
            EmissionVelocity::Ortho {
                x: Spread {
                    low: 1.0,
                    high: 2.0
                },
                y: Spread {
                    low: 5.0,
                    high: 6.0
                },
                z: Spread {
                    low: -4.0,
                    high: -3.0
                },
            },
            EmissionVolume::Box {
                half: Vec3::new(1.0, 3.0, 2.0)
            }
        )
    );
    // The keys by their frames, of frame 10 the later, 0.2.
    let alpha: Vec<(f32, u32)> = shown
        .alpha
        .iter()
        .map(|key| (key.alpha.low, key.at))
        .collect();
    assert_eq!(alpha, [(0.1, 4), (0.2, 10), (0.3, 20)]);
}

#[test]
fn a_projectile_s_stream_draws_its_stream_object_s_strip_and_a_stream_of_no_draw_drops() {
    // By the weapons' names: the sprayer's stream object draws a strip of `EXStream.tga`, 1.5 wide, the texture 2 times
    // a segment, scrolled 6 times a second, through its 14 newest shots; its texture converts.
    // The leaker's stream names no object, and its shot plays nothing; the dripper's draws a
    // texture no archive holds, and its shot plays nothing.
    let mut weapons = WeaponIni::default();
    let text = "Weapon Sprayer\n  ProjectileStreamName = SprayStream\nEnd\n\
                Weapon Leaker\n  ProjectileStreamName = Missing\nEnd\n\
                Weapon Dripper\n  ProjectileStreamName = DripStream\nEnd\n";
    weapons.read(text.as_bytes()).unwrap();
    let mut objects = ObjectFiles::default();
    let text = "Object SprayStream\n  Draw = W3DProjectileStreamDraw D\n    \
                Texture = EXStream.tga\n    Width = 1.5\n    TileFactor = 2.0\n    \
                ScrollRate = 6.0\n    MaxSegments = 14\n  End\nEnd\n\
                Object DripStream\n  Draw = W3DProjectileStreamDraw D\n    \
                Texture = LostStream.tga\n  End\nEnd\n";
    objects.read(text.as_bytes()).unwrap();
    let objects = objects.finish();
    let mut losses = LossLog::default();
    let mut effects = effects(PARTICLE_SYSTEMS, FX_LISTS, &mut losses);
    let audio = AudioIni::default();
    let mut sounds = SoundImport::new(
        &audio,
        None,
        |path: &ArchivePath| Ok(sound_file(path)),
        |_: &PackagePath, _: &[u8]| Ok(()),
    );
    let [spray, leak, drip] = ["spray", "leak", "drip"].map(declared);
    let actions = ["weapon_sprayer", "weapon_leaker", "weapon_dripper"].map(declared);
    let shots = [&spray, &leak, &drip]
        .into_iter()
        .zip(&actions)
        .map(|(projectile, action)| {
            [ConvertedShot {
                action,
                shot: WeaponShot::Projectile(projectile),
            }]
        })
        .collect::<Vec<_>>();
    let converted = |weapon: &str| match weapon {
        "Sprayer" => &shots[0][..],
        "Leaker" => &shots[1][..],
        "Dripper" => &shots[2][..],
        _ => &[],
    };
    let path = ArchivePath::of("art\\textures\\exstream.tga");
    let sources = ActionSources {
        weapons: &weapons,
        objects: &objects,
        converted,
        texture: |name: &str| {
            (!name.starts_with("Lost")).then(|| ArchivePath::of(&format!("art\\textures\\{name}")))
        },
    };
    let before = losses.losses().len();
    let mut units = BTreeMap::new();
    let looks = effects
        .action_looks(sources, &mut sounds, &mut units, &mut losses)
        .unwrap();
    assert!(looks.is_empty());
    let stream = StreamLook {
        texture: game_path::texture(&path).unwrap(),
        width: Num::ONE + Num::HALF,
        tiles: Num::int(2),
        scroll: Num::int(6),
        shots: NonZeroU8::new(14),
    };
    assert_eq!(units.keys().collect::<Vec<_>>(), [&spray]);
    assert_eq!(units[&spray].stream, Some(stream));
    assert!(effects.textures.contains(&path));
    assert_eq!(
        losses.losses()[before..],
        [
            dropped("DripStream", EffectDropCause::Texture),
            dropped("Missing", EffectDropCause::NoStream),
        ]
    );
}

#[test]
fn a_laser_draws_its_laser_object_s_beam_and_a_beam_the_engine_cannot_draw_drops() {
    // By the weapons' names: the lance's object draws three layers of `EXLaser4.tga` from 0.5
    // wide to 4.5, from a magenta of alpha 0.2 to an opaque green, tiled by a scalar below 0, so
    // its texture stands still along it, scrolled 2,500 times a second, living 95 ms, the 3
    // frames of 100; its texture converts. The sweep's draws one layer 2 wide, yellow at alpha
    // 0.2, untiled, once along it, living 33 ms, 1 frame. The others draw nothing, each counted:
    // a life drawn at random, a curve, a texture no archive holds, an object of no laser draw and
    // none at all. The tiled's draws one layer of no width, black, tiled by its strips' widths
    // times 0.25, living 95 ms, 100. The uplink's beam, of the tiled laser, falls from 3,500 above
    // it, of the tiled's strips; the dark uplink's, of a texture no archive holds, draws none,
    // counted.
    let mut weapons = WeaponIni::default();
    let lasers = [
        "Lance",
        "Sweep",
        "Wobble",
        "Arc",
        "Tiled",
        "LostLight",
        "Plain",
        "Missing",
    ];
    let text = lasers.iter().fold(String::new(), |mut text, laser| {
        writeln!(text, "Weapon {laser}Gun\n  LaserName = {laser}\nEnd").unwrap();
        text
    });
    weapons.read(text.as_bytes()).unwrap();
    let laser = |name: &str, lines: &str, life: &str| {
        format!(
            "Object {name}\n  Draw = W3DLaserDraw D\n{lines}  End\n  \
             Behavior = LifetimeUpdate L\n    {life}\n  End\nEnd\n"
        )
    };
    let fixed = |ms: u32| format!("MinLifetime = {ms}\n    MaxLifetime = {ms}");
    let cannon = |name: &str, laser: &str| {
        format!(
            "Object {name}\n  Behavior = ParticleUplinkCannonUpdate U\n    TotalDamagePulses = 40\n    \
             ParticleBeamLaserName = {laser}\n  End\nEnd\n"
        )
    };
    let objects_text = [
        laser(
            "Lance",
            "    Texture = EXLaser4.tga\n    NumBeams = 3\n    InnerBeamWidth = 0.5\n    \
             OuterBeamWidth = 4.5\n    InnerColor = R:255 G:0 B:255 A:51\n    \
             OuterColor = R:0 G:255 B:0\n    Tile = Yes\n    TilingScalar = -3\n    \
             ScrollRate = -2500\n",
            &fixed(95),
        ),
        laser(
            "Sweep",
            "    Texture = EXLaser4.tga\n    InnerBeamWidth = 2\n    \
             InnerColor = R:255 G:255 B:0 A:51\n",
            &fixed(33),
        ),
        laser(
            "Wobble",
            "    Texture = EXLaser4.tga\n",
            "MinLifetime = 95\n    MaxLifetime = 640",
        ),
        laser(
            "Arc",
            "    Texture = EXLaser4.tga\n    Segments = 20\n    ArcHeight = 30\n",
            &fixed(95),
        ),
        laser(
            "Tiled",
            "    Texture = EXLaser4.tga\n    Tile = Yes\n    TilingScalar = 0.25\n",
            &fixed(95),
        ),
        laser("LostLight", "    Texture = LostLaser.tga\n", &fixed(95)),
        "Object Plain\nEnd\n".to_owned(),
        cannon("Uplink", "Tiled"),
        cannon("DarkUplink", "LostLight"),
    ]
    .concat();
    let mut objects = ObjectFiles::default();
    objects.read(objects_text.as_bytes()).unwrap();
    weapons.add_uplink_beams(&mut objects);
    let objects = objects.finish();
    let mut losses = LossLog::default();
    let mut effects = effects(PARTICLE_SYSTEMS, FX_LISTS, &mut losses);
    let audio = AudioIni::default();
    let mut sounds = SoundImport::new(
        &audio,
        None,
        |path: &ArchivePath| Ok(sound_file(path)),
        |_: &PackagePath, _: &[u8]| Ok(()),
    );
    let actions: Vec<DeclaredName> = lasers
        .iter()
        .map(|laser| declared(&format!("weapon_{}gun", laser.to_ascii_lowercase())))
        .collect();
    let shots: Vec<[ConvertedShot<'_>; 1]> = actions
        .iter()
        .map(|action| {
            [ConvertedShot {
                action,
                shot: WeaponShot::Shot,
            }]
        })
        .collect();
    let converted = |weapon: &str| {
        let at = lasers
            .iter()
            .position(|laser| format!("{laser}Gun") == weapon);
        at.map_or(&[][..], |at| &shots[at][..])
    };
    let archived = |name: &str| {
        (!name.starts_with("Lost")).then(|| ArchivePath::of(&format!("art\\textures\\{name}")))
    };
    let sources = ActionSources {
        weapons: &weapons,
        objects: &objects,
        converted,
        texture: archived,
    };
    let before = losses.losses().len();
    let mut units = BTreeMap::new();
    let looks = effects
        .action_looks(sources, &mut sounds, &mut units, &mut losses)
        .unwrap();
    // Each layer's color, of channels of 255 in the game's `f32`: of three, the inner color
    // moved towards the outer by its share, 0, 0.5 or 1, times the inner alpha, 51 / 255; of one,
    // the inner times its alpha.
    let num = |value: f32| game_float::to_num(value).unwrap();
    let alpha = 51.0 / 255.0;
    let toward = |inner: f32, outer: f32, scale: f32| num(inner + scale * (outer - inner) * alpha);
    let layer = |width: f32, color: [Num; 3]| BeamLayer {
        width: num(width),
        color,
    };
    let path = ArchivePath::of("art\\textures\\exlaser4.tga");
    let texture = game_path::texture(&path).unwrap();
    let lance = BeamLook {
        strips: BeamStrips {
            texture: texture.clone(),
            layers: vec![
                layer(0.5, [Num::ONE, Num::ZERO, Num::ONE]),
                layer(
                    2.5,
                    [
                        toward(1.0, 0.0, 0.5),
                        toward(0.0, 1.0, 0.5),
                        toward(1.0, 0.0, 0.5),
                    ],
                ),
                layer(
                    4.5,
                    [
                        toward(1.0, 0.0, 1.0),
                        toward(0.0, 1.0, 1.0),
                        toward(1.0, 0.0, 1.0),
                    ],
                ),
            ],
            tiles: BeamTiles::Along(Num::ZERO),
            scroll: Num::int(-2500),
        },
        ms: 100,
    };
    let sweep = BeamLook {
        strips: BeamStrips {
            texture: texture.clone(),
            layers: vec![layer(2.0, [num(alpha), num(alpha), Num::ZERO])],
            tiles: BeamTiles::Along(Num::ONE),
            scroll: Num::ZERO,
        },
        ms: 33,
    };
    let tiled_strips = BeamStrips {
        texture,
        layers: vec![layer(0.0, [Num::ZERO; 3])],
        tiles: BeamTiles::ByWidth(num(0.25)),
        scroll: Num::ZERO,
    };
    let tiled = BeamLook {
        strips: tiled_strips.clone(),
        ms: 100,
    };
    let beamed = |beam| ActionLook {
        beam: Some(beam),
        ..ActionLook::default()
    };
    assert_eq!(
        looks,
        BTreeMap::from([
            (actions[0].clone(), beamed(lance)),
            (actions[1].clone(), beamed(sweep)),
            (actions[4].clone(), beamed(tiled)),
        ])
    );
    // The layers' colors differ from a color of no alpha: the middle red is 0.9, not 0.5.
    assert_eq!(toward(1.0, 0.0, 0.5), num(0.9));
    assert!(units.is_empty());
    assert!(effects.textures.contains(&path));
    assert_eq!(
        losses.losses()[before..],
        [
            dropped("Arc", EffectDropCause::BeamArc),
            dropped("LostLight", EffectDropCause::Texture),
            dropped("Missing", EffectDropCause::NoBeam),
            dropped("Plain", EffectDropCause::NoBeam),
            dropped("Wobble", EffectDropCause::BeamLife),
        ]
    );
    let before = losses.losses().len();
    effects
        .orbit_looks(&objects, &archived, &mut units, &mut losses)
        .unwrap();
    let beam = objects.named("UplinkBeam").unwrap();
    let beam = TypeName::of(beam).unwrap().declared().clone();
    let orbit = ClientUnit {
        orbit: Some(OrbitLook {
            strips: tiled_strips,
            height: Num::int(3500),
        }),
        ..ClientUnit::new(Vec::new())
    };
    assert_eq!(units, BTreeMap::from([(beam, orbit)]));
    assert_eq!(
        losses.losses()[before..],
        [dropped("DarkUplinkBeam", EffectDropCause::Texture)]
    );
}

#[test]
fn a_projectile_s_trail_plays_and_each_weapon_and_death_names_the_effects_the_file_holds() {
    // A system no list names, which a projectile carries, plays; with none, it goes.
    let exhaust = format!(
        "{PARTICLE_SYSTEMS}ParticleSystem Exhaust\n  Shader = ALPHA\n  Type = PARTICLE\n  ParticleName = Puff.tga\nEnd\n"
    );
    let mut losses = LossLog::default();
    let trimmed = effects(&exhaust, FX_LISTS, &mut losses);
    assert!(!trimmed.systems.contains_key(&declared("exhaust")));
    let mut audio = AudioIni::default();
    audio.read(AUDIO.as_bytes()).unwrap();
    let mut sounds = SoundImport::new(
        &audio,
        None,
        |path: &ArchivePath| Ok(sound_file(path)),
        |_: &PackagePath, _: &[u8]| Ok(()),
    );
    let mut losses = LossLog::default();
    let mut effects = carried((&exhaust, FX_LISTS), &["Exhaust"], &mut sounds, &mut losses);
    let listed = losses.losses().len();
    assert!(effects.systems.contains_key(&declared("exhaust")));

    // The cannon fires `FX_TankFire`, which the lists do not hold, and its shell hits with
    // `FX_TankHit`, which its shell's look names, of no exhaust; the rifle, a shot, plays
    // nothing, and names no look. The cannon converts to the action of each set it serves, and
    // each plays its look (09-zero-hour.md, A look follows its converted action).
    let mut weapons = WeaponIni::default();
    weapons.read(WEAPONS.as_bytes()).unwrap();
    let shell = declared("tank_shell");
    let [starting, upgraded, rifle] = [
        "weapon_tankcannon_if_nu",
        "weapon_tankcannon_if_u",
        "weapon_rangerrifle",
    ]
    .map(declared);
    let fired_shells = [&starting, &upgraded].map(|action| ConvertedShot {
        action,
        shot: WeaponShot::Projectile(&shell),
    });
    let rifle_shot = [ConvertedShot {
        action: &rifle,
        shot: WeaponShot::Shot,
    }];
    // The launcher's rocket, a type of its own, plays nothing, and gains no look.
    let [launcher, rocket] = ["weapon_launcher", "rocket"].map(declared);
    let fired_rocket = [ConvertedShot {
        action: &launcher,
        shot: WeaponShot::Projectile(&rocket),
    }];
    // A power's neutron missile, whose weapon detonates nothing, ends with its slow death's effect
    // (09-zero-hour.md, The Nuclear Missile is a cast of its missile).
    weapons
        .read(b"Weapon Silo\n  ProjectileObject = Nuke\nEnd\n")
        .unwrap();
    let [power, nuke] = ["power_nuke", "nuke"].map(declared);
    let fired_nuke = [ConvertedShot {
        action: &power,
        shot: WeaponShot::Projectile(&nuke),
    }];
    let projectile = |weapon: &str| match weapon {
        "TankCannon" => &fired_shells[..],
        "RangerRifle" => &rifle_shot[..],
        "Launcher" => &fired_rocket[..],
        "Silo" => &fired_nuke[..],
        _ => &[],
    };
    let mut objects = ObjectFiles::default();
    let nuke_object = "Object Nuke\n  Behavior = NeutronMissileSlowDeathBehavior M\n    \
                       FXList = FX_TankHit\n  End\nEnd\n";
    objects.read(nuke_object.as_bytes()).unwrap();
    let objects = objects.finish();
    let mut units = BTreeMap::new();
    let looks = effects
        .action_looks(
            ActionSources {
                weapons: &weapons,
                objects: &objects,
                converted: projectile,
                texture: |_: &str| None,
            },
            &mut sounds,
            &mut units,
            &mut losses,
        )
        .unwrap();
    // The cannon's fire plays its sound, which each shot holds for 80 ms past it.
    let cannon = |look: ActionLook| {
        BTreeMap::from([(starting.clone(), look.clone()), (upgraded.clone(), look)])
    };
    let fired = ActionLook {
        fire_sound: Some(FireSound {
            sound: declared("tankcannonfire"),
            held_ms: NonZeroU32::new(80),
        }),
        ..ActionLook::default()
    };
    assert_eq!(looks, cannon(fired.clone()));
    assert_eq!(
        (&units[&shell].end, &units[&shell].trail),
        (&Some(declared("fx_tankhit")), &None)
    );
    assert_eq!(units[&nuke].end, Some(declared("fx_tankhit")));
    assert_eq!(units.keys().collect::<Vec<_>>(), [&nuke, &shell]);
    // A shot of no projectile names its hit on its action; a weapon the import does not
    // convert names none.
    let cannon_shots = [&starting, &upgraded].map(|action| ConvertedShot {
        action,
        shot: WeaponShot::Shot,
    });
    let mut units = BTreeMap::new();
    let shot = |weapon: &str| match weapon {
        "TankCannon" => &cannon_shots[..],
        _ => &[],
    };
    let looks = effects
        .action_looks(
            ActionSources {
                weapons: &weapons,
                objects: &objects,
                converted: shot,
                texture: |_: &str| None,
            },
            &mut sounds,
            &mut units,
            &mut losses,
        )
        .unwrap();
    assert_eq!(
        looks,
        cannon(ActionLook {
            hit: Some(declared("fx_tankhit")),
            ..fired
        })
    );
    assert!(units.is_empty());
    let nothing = |_: &str| -> &[ConvertedShot<'_>] { &[] };
    let none = effects.action_looks(
        ActionSources {
            weapons: &weapons,
            objects: &objects,
            converted: nothing,
            texture: |_: &str| None,
        },
        &mut sounds,
        &mut units,
        &mut losses,
    );
    assert!(none.unwrap().is_empty());
    assert_eq!(losses.losses()[listed..], []);

    // A tank's die plays its `FXListDie`'s list, and its way plays at its start its slow death's
    // `INITIAL` list, at its middle its `MIDPOINT`'s, which the file lacks, and at its end its
    // `FINAL` lists the file holds; a look of no object, or an object of no look, names none. Its
    // tread throws the game's dirt, which the file lacks, and lays the track marks of a texture
    // an archive holds, which the import converts. Its tread's systems are counted, as is the
    // rock's state's system the file lacks; its ways, its dies and its hulk are the wrecks'
    // import's. A jet's die plays its `FXListDie`'s list, and its way's fall, which the wrecks'
    // import named, plays its own at its start, its hit and on the ground; its slow death's own
    // phase is counted.
    let tank = "Object Tank\n  Draw = W3DTankDraw D\n    TrackMarks = EXTnkTrack.tga\n  End\n  \
                Behavior = FXListDie M\n    DeathFX = FX_TankHit\n  End\n  \
                Behavior = SlowDeathBehavior S\n    FX = INITIAL FX_TankHit\n    \
                FX = MIDPOINT FX_Missing\n    OCL = MIDPOINT OCL_Hulk\n    OCL = FINAL OCL_Turret\n    \
                FX = FINAL FX_TankHit\n    FX = FINAL FX_Other\n    Weapon = FINAL Blast\n  End\nEnd\n";
    let jet = "Object Jet\n  Behavior = FXListDie M\n    DeathFX = FX_TankHit\n  End\n  \
               Behavior = JetSlowDeathBehavior J\n    FXInitialDeath = FX_TankHit\n    \
               FXHitGround = FX_TankHit\n    FXOnGroundDeath = FX_TankHit\n    \
               FX = INITIAL FX_TankHit\n  End\nEnd\n";
    let rock =
        "Object Rock\n  Draw = W3DModelDraw D\n    TrackMarks = EXTnkTrack.tga\n  End\nEnd\n";
    let mut objects = ObjectFiles::default();
    objects
        .read(format!("{tank}{jet}{rock}").as_bytes())
        .unwrap();
    let objects = objects.finish();
    // The rock's look's state runs the exhaust, which the file holds, and a system it lacks.
    let state_system = |system: &str| StateSystem {
        system: declared(system),
        bone: None,
    };
    let mut smoking = LookDraw::still(Vec::new());
    smoking.states_mut()[0].systems = vec![state_system("exhaust"), state_system("missing")];
    let units = BTreeMap::from([
        (declared("tank"), ClientUnit::new(Vec::new())),
        (declared("rock"), ClientUnit::new(vec![smoking])),
        (declared("jet"), ClientUnit::new(Vec::new())),
    ]);
    let mut looks = ImportedLooks {
        units,
        conditions: BTreeMap::new(),
        objects: BTreeMap::new(),
        track_widths: BTreeMap::from([(declared("tank"), 17.5)]),
    };
    let units = &mut looks.units;
    let fall = DeathFall {
        gravity: Num::ONE,
        roll: Num::ZERO,
        spiral: None,
        start: FallStage::default(),
        hit: FallStage::default(),
        blow_up_after: Num::ZERO,
        blow_up: FallStage::default(),
        ground: Some(GroundDeath {
            height: Num::ONE,
            stage: FallStage::default(),
        }),
    };
    units.get_mut(&declared("jet")).unwrap().death = DeathLook {
        ways: vec![WayLook {
            fall: Some(fall.clone()),
            ..WayLook::NONE
        }],
        dies: vec![DieLook::default()],
    };
    units.get_mut(&declared("tank")).unwrap().death = DeathLook {
        ways: vec![WayLook::NONE],
        dies: vec![DieLook::default()],
    };
    let before = losses.losses().len();
    let track = ArchivePath::of("art\\textures\\extnktrack.tga");
    let found = |name: &str| (name == "EXTnkTrack.tga").then(|| track.clone());
    effects
        .name_deaths(&objects, found, &mut looks, &mut losses)
        .unwrap();
    let units = &looks.units;
    assert!(effects.textures.contains(&track));
    // The tank's track is as wide as its model's tread bones say; the rock's, of none, the
    // game's 14.
    let laid = |width: &str| TreadLook {
        systems: Vec::new(),
        track: Some(TrackLook {
            texture: game_path::texture(&track).unwrap(),
            width: width.parse().unwrap(),
        }),
    };
    assert_eq!(units[&declared("tank")].tread, laid("17.5"));
    assert_eq!(units[&declared("rock")].tread, laid("14"));
    let hit = declared("fx_tankhit");
    let die = DieLook {
        effects: vec![hit.clone()],
        ..DieLook::default()
    };
    assert_eq!(
        units[&declared("tank")].death,
        DeathLook {
            ways: vec![WayLook {
                start: vec![hit.clone()],
                end: vec![hit.clone()],
                ..WayLook::NONE
            }],
            dies: vec![die.clone()],
        }
    );
    let played = FallStage {
        effects: vec![hit],
        wrecks: Vec::new(),
    };
    assert_eq!(
        units[&declared("jet")].death,
        DeathLook {
            ways: vec![WayLook {
                fall: Some(DeathFall {
                    start: played.clone(),
                    hit: played.clone(),
                    ground: Some(GroundDeath {
                        height: Num::ONE,
                        stage: played,
                    }),
                    ..fall
                }),
                ..WayLook::NONE
            }],
            dies: vec![die],
        }
    );
    assert!(units[&declared("rock")].death.is_empty());
    let states = units[&declared("rock")].draws[0].states();
    assert_eq!(states[0].systems, [state_system("exhaust")]);
    let mut expected = vec![
        dropped("Jet", EffectDropCause::FallPhase),
        dropped("Rock", EffectDropCause::NoSystem),
        dropped("Tank", EffectDropCause::NoSystem),
    ];
    let mut seen = losses.losses()[before..].to_vec();
    seen.sort();
    expected.sort();
    assert_eq!(seen, expected);
}
