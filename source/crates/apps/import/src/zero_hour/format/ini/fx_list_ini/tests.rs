use super::*;
use crate::zero_hour::format::ini::fx_list_ini::samples::FX_LISTS;

#[test]
fn a_list_takes_its_nuggets_and_a_list_of_its_name_again_replaces_it() {
    let mut ini = FxListIni::default();
    ini.read(FX_LISTS.as_bytes()).unwrap();
    assert_eq!(ini.lists().len(), 2);
    assert_eq!(
        ini.lists()["FX_Quiet"],
        [FxNugget::Sound("Hush".to_owned())]
    );
    let hit = &ini.lists()["FX_TankHit"];
    assert_eq!(hit.len(), 3);
    assert_eq!(hit[1], FxNugget::Shake(ShakeKind::Subtle));
    let FxNugget::ParticleSystem(spark) = &hit[0] else {
        panic!("the first is a particle system's");
    };
    // A nugget's defaults: once, now, of no delay.
    assert_eq!(
        (spark.name.as_str(), spark.count, spark.delay),
        ("Spark", 1, Spread::of(-1.0))
    );
    let FxNugget::ParticleSystem(smoke) = &hit[2] else {
        panic!("the last is a particle system's");
    };
    assert_eq!(
        (smoke.count, smoke.radius),
        (
            2,
            Spread {
                low: 0.0,
                high: 3.0
            }
        )
    );

    // The first definition's fields, read before the second replaced it, its sound among them.
    let mut first = FxListIni::default();
    let end = FX_LISTS.find("FXList FX_Quiet").unwrap();
    first.read(&FX_LISTS.as_bytes()[..end]).unwrap();
    assert_eq!(
        first.lists()["FX_TankHit"][1],
        FxNugget::Sound("ExplosionSmall".to_owned())
    );
    let FxNugget::ParticleSystem(smoke) = &first.lists()["FX_TankHit"][0] else {
        panic!("the first is a particle system's");
    };
    assert_eq!(smoke.offset, [1.0, 2.0, 3.0]);
    assert_eq!(
        (smoke.height, smoke.delay),
        (
            Spread {
                low: 1.0,
                high: 2.0
            },
            Spread {
                low: 100.0,
                high: 200.0
            }
        )
    );
    assert_eq!(smoke.rotate, [0.0, 0.0, 90.0_f32.to_radians()]);
    assert!(smoke.orient_to_object && smoke.at_ground && !smoke.attach_to_object);

    let fails = |text: &[u8]| FxListIni::default().read(text).unwrap_err();
    assert_eq!(
        fails(b"FXList A\n  Glow\n  End\nEnd\n"),
        IniError::NotBlock { line: 2 }
    );
    assert_eq!(
        fails(b"FXList A\n  ParticleSystem\n    Colour = 1\n  End\nEnd\n"),
        IniError::NotListed { line: 3 }
    );
    assert_eq!(fails(b"FXList A\n  Sound\n  End\n"), IniError::Unclosed);
    assert_eq!(fails(b"End\n"), IniError::StrayEnd { line: 1 });
}

#[test]
fn a_shake_takes_its_kind_and_a_pulse_a_scorch_and_a_tracer_their_fields() {
    let text = "FXList FX_Blast
  Tracer
TracerName = GenericTracer
BoneName = Muzzle01
DecayAt = 0.5
Length = 20
Width = 0.5
Color = R:230 G:204 B:179
Speed = 600
Probability = 0.7
  End
  Tracer
  End
  TerrainScorch
Type = SHADOW_SCORCH
Radius = 15
  End
  TerrainScorch
  End
  ViewShake
  End
  ViewShake
Type = CINE_INSANE
  End
  LightPulse
Color = R:255 G:255 B:128
Radius = 30
RadiusAsPercentOfObjectSize = 150%
IncreaseTime = 100
DecreaseTime = 500
  End
  LightPulse
  End
End
";
    let mut ini = FxListIni::default();
    ini.read(text.as_bytes()).unwrap();
    // A tracer of no field is its constructor's, 10 long, 1 wide, white, of its weapon's speed,
    // fading out by its target and shot every time; a scorch of no field is random, of no
    // radius; a shake of no type is normal; a pulse of
    // no field black, of no radius and no time.
    assert_eq!(
        ini.lists()["FX_Blast"],
        [
            FxNugget::Tracer(TracerNugget {
                length: 20.0,
                width: 0.5,
                color: [230, 204, 179],
                speed: 600.0,
                decay: 0.5,
                probability: 0.7,
            }),
            FxNugget::Tracer(TracerNugget::default()),
            FxNugget::Scorch(ScorchNugget {
                kind: ScorchKind::Shadow,
                radius: 15.0,
            }),
            FxNugget::Scorch(ScorchNugget {
                kind: ScorchKind::Random,
                radius: 0.0,
            }),
            FxNugget::Shake(ShakeKind::Normal),
            FxNugget::Shake(ShakeKind::CineInsane),
            FxNugget::Pulse(PulseNugget {
                color: [255, 255, 128],
                radius: 30.0,
                of_size: 1.5,
                increase_ms: 100,
                decrease_ms: 500,
            }),
            FxNugget::Pulse(PulseNugget::default()),
        ]
    );
    // A scorch or a shake of a kind of no name, a field none reads, a channel past 255 and a
    // time below 0 are refused.
    for (from, to) in [
        ("SHADOW_SCORCH", "SCORCH_5"),
        ("Probability = 0.7", "Chance = 0.7"),
        ("Radius = 15", "Size = 15"),
        ("Type = CINE_INSANE", "Type = GENTLE"),
        ("Type = CINE_INSANE", "Kind = SUBTLE"),
        ("Radius = 30", "Size = 30"),
        ("B:128", "B:256"),
        ("DecreaseTime = 500", "DecreaseTime = -1"),
    ] {
        let mut ini = FxListIni::default();
        let wrong = text.replacen(from, to, 1);
        assert!(ini.read(wrong.as_bytes()).is_err(), "{to}");
    }
}
