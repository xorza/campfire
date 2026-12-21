use campfire_values::{FilterTag, TagFilterData};

use super::*;
use crate::zero_hour::format::ini::death_type::DeathType;
use crate::zero_hour::format::ini::object_ini::ObjectFiles;
use crate::zero_hour::loss::import_loss::ImportLoss;
use crate::zero_hour::samples::declared;

/// A tank whose death's middle throws its hulk and debris and its end its turret, a list no file
/// holds and none; whose crush, but of a site, throws its turret; of an instant death of a
/// rider's status no tag says; whose next instant death throws its hulk and debris and fires a
/// weapon; and of one more of a death that one takes; its hulk; the game's debris; a jet and a
/// helicopter that fall.
const OBJECTS: &str = "Object Tank
  Behavior = SlowDeathBehavior S
    OCL = MIDPOINT OCL_Death
    OCL = FINAL OCL_Turret
    OCL = FINAL OCL_Missing
  End
  Behavior = CreateObjectDie C
    CreationList = OCL_Turret
    DeathTypes = NONE +CRUSHED
    ExemptStatus = UNDER_CONSTRUCTION SOLD
  End
  Behavior = InstantDeathBehavior R
    RequiredStatus = STATUS_RIDER1
  End
  Behavior = InstantDeathBehavior I
    OCL = OCL_Death
    Weapon = Boom
  End
  Behavior = InstantDeathBehavior N
    DeathTypes = NONE +NORMAL
    FX = FX_Twice
  End
End
Object DeadTankHulk
  Draw = W3DModelDraw D
    ConditionState = NONE
      Model = AVHulk
    End
  End
  KindOf = NO_COLLIDE HULK
  Behavior = PhysicsBehavior P
    Mass = 100.0
  End
  Behavior = LifetimeUpdate L
    MinLifetime = 1500
    MaxLifetime = 1600
  End
  Behavior = SlowDeathBehavior S
    SinkDelay = 1500
    SinkRate = 2
    DestructionDelay = 8000
  End
End
Object GenericDebris
  Behavior = SlowDeathBehavior S
    SinkDelay = 1000
    SinkRate = 1
    DestructionDelay = 2000
  End
End
Object Soldier
End
Object Jet
  Behavior = JetSlowDeathBehavior J
    DestructionDelay = 99999999
    RollRate = 0.2
    FallHowFast = 110.0%
    FXInitialDeath = FX_Start
    OCLInitialDeath = OCL_Death
    FXSecondary = FX_Second
    OCLHitGround = OCL_Turret
    DelayFinalBlowUpFromHitGround = 200
    OCLFinalBlowUp = None
    FXOnGroundDeath = FX_Ground
  End
End
Object Heli
  Locomotor = SET_NORMAL Rotors
  Behavior = PhysicsBehavior P
    Mass = 50.0
  End
  Behavior = HelicopterSlowDeathBehavior H
    SpiralOrbitTurnRate = 140.0
    SpiralOrbitForwardSpeed = 350.0
    SpiralOrbitForwardSpeedDamping = .9999
    MaxBraking = 190
    MinSelfSpin = 100
    MaxSelfSpin = 300
    SelfSpinUpdateDelay = 100
    SelfSpinUpdateAmount = 10
    FallHowFast = 12.0%
    DelayFromGroundToFinalDeath = 1500
    OCLBlade = OCL_Turret
  End
End
";

const LISTS: &str = "ObjectCreationList OCL_Death
  CreateObject
    ObjectNames = DeadTankHulk
    Disposition = SEND_IT_FLYING
    DispositionIntensity = 0.1
  End
  CreateDebris
    ModelNames = GXDebris GXBroken
    Offset = X:17.5 Y:2.0 Z:10.0
    Mass = 5.0
    Count = 2
    Disposition = SEND_IT_FLYING
    DispositionIntensity = 2.5
  End
  DeliverPayload
  End
End
ObjectCreationList OCL_Turret
  CreateDebris
    ModelNames = AVTurret
    Mass = 50.0
    Disposition = RANDOM_FORCE INHERIT_VELOCITY
    MinForceMagnitude = 100
    MaxForceMagnitude = 150
    MinForcePitch = 85
    MaxForcePitch = 90
    SpinRate = 300
  End
  CreateObject
    ObjectNames = Soldier
  End
End
";

/// The helicopter's hover, which brakes harder than its death's `MaxBraking` and accelerates
/// less damaged.
const LOCOMOTORS: &str = "Locomotor Rotors
  Surfaces = AIR
  Acceleration = 60
  AccelerationDamaged = 50
  Braking = 240
  Appearance = HOVER
End
";

/// The effects `losses` holds, which a wreck import writes no other loss to.
fn effects(losses: LossLog) -> Vec<Dropped<EffectDropCause>> {
    let effect = |loss| match loss {
        ImportLoss::Effect(dropped) => dropped,
        other => panic!("a wreck drops effects alone, not {other:?}"),
    };
    losses.finish().into_iter().map(effect).collect()
}

fn num(value: f32) -> Num {
    game_float::to_num(value).unwrap()
}

fn model(name: &str) -> PackagePath {
    game_path::model(name).unwrap()
}

#[test]
fn a_death_throws_its_lists_hulks_and_debris_and_an_aircraft_falls() {
    let mut files = ObjectFiles::default();
    files.read(OBJECTS.as_bytes()).unwrap();
    let objects = files.finish();
    let mut lists = CreationListIni::default();
    lists.read(LISTS.as_bytes()).unwrap();
    let name = declared;
    let mut looks: BTreeMap<DeclaredName, ClientUnit> = ["tank", "jet", "heli"]
        .map(|look| (name(look), ClientUnit::new(Vec::new())))
        .into();
    // Every model writes but `gxbroken`.
    let mut written = |model: &str, _: &mut LossLog| Ok(model != "gxbroken");
    let mut locomotors = LocomotorIni::default();
    locomotors.read(LOCOMOTORS.as_bytes()).unwrap();
    let names = RulesNames::default();
    let sources = WreckSources {
        objects: &objects,
        names: &names,
        lists: &lists,
        locomotors: &locomotors,
        gravity: -64.0,
    };
    let mut losses = LossLog::default();
    WreckImport::new(sources, &mut written, &mut losses)
        .unwrap()
        .name(&mut looks)
        .unwrap();
    let losses = effects(losses);

    // The hulk: flung by 4 × 0.1 across and 3 × 0.1 up, from 33 % of it, over its mass of 100, a
    // frame's change of velocity, 30 a second; spun at π/32 × 0.1 a frame; living the mean of 1.5 s
    // and 1.6 s, then sinking 2 a second after 1.5 s, gone at 8 s.
    let hulk = Wreck {
        models: vec![model("avhulk")],
        count: 1,
        offset: [Num::ZERO; 3],
        launch: WreckLaunch::Fling {
            across: num(4.0 * 0.1 / 100.0 * 30.0),
            up: [
                num(3.0 * 0.1 * 0.33 / 100.0 * 30.0),
                num(3.0 * 0.1 / 100.0 * 30.0),
            ],
        },
        spin: num(PI / 32.0 * 0.1 * 30.0),
        sink: WreckSink {
            // The mean of 1,500 and 1,600 ms is 1,550, ⌈46.5⌉ = 47 frames of the game, 1,566 ms,
            // as the sim counts a death's delay.
            life: Some(num(1566.0 / 1000.0)),
            delay: num(1.5),
            rate: num(2.0),
            gone: num(8.0),
        },
    };
    // The debris: two pieces of the model that writes, its offset on the engine's axes, `y` up,
    // flung by 2.5 over 5; resting, it sinks as the game's debris, 1 a second after 1 s, gone at
    // 2 s.
    let debris = Wreck {
        models: vec![model("gxdebris")],
        count: 2,
        offset: [num(17.5), num(10.0), num(-2.0)],
        launch: WreckLaunch::Fling {
            across: num(4.0 * 2.5 / 5.0 * 30.0),
            up: [
                num(3.0 * 2.5 * 0.33 / 5.0 * 30.0),
                num(3.0 * 2.5 / 5.0 * 30.0),
            ],
        },
        spin: num(PI / 32.0 * 2.5 * 30.0),
        sink: WreckSink {
            life: None,
            delay: num(1.0),
            rate: num(1.0),
            gone: num(2.0),
        },
    };
    // The turret: forced by 100 to 150 over 50, at 85° to 90°, spun at 300° a second.
    let turret = Wreck {
        models: vec![model("avturret")],
        count: 1,
        offset: [Num::ZERO; 3],
        launch: WreckLaunch::Force {
            speed: [num(100.0 / 50.0 * 30.0), num(150.0 / 50.0 * 30.0)],
            pitch: [num(85.0_f32.to_radians()), num(90.0_f32.to_radians())],
        },
        spin: num(300.0_f32.to_radians()),
        sink: debris.sink,
    };
    let death = WreckList(vec![hulk, debris]);
    let turrets = WreckList(vec![turret]);
    let tank = &looks[&name("tank")].death;
    let way = WayLook {
        wrecks: DeathWrecks {
            start: Vec::new(),
            middle: vec![death.clone()],
            end: vec![turrets.clone()],
        },
        ..WayLook::NONE
    };
    assert_eq!(tank.ways, [way]);
    // Its instant death of every death, then its crush, which no site takes, a status no tag
    // says left out of its test.
    let not_site = FilterTag {
        name: names.constructing.clone(),
        negated: true,
    };
    let dies = [
        DieLook {
            wrecks: vec![death.clone()],
            ..DieLook::default()
        },
        DieLook {
            deaths: vec![DeathType::Crushed.kind()],
            when: Some(TagFilterData::new([not_site])),
            effects: Vec::new(),
            wrecks: vec![turrets.clone()],
        },
    ];
    assert_eq!(tank.dies, dies);

    // The jet: its fall's start throws the death's list; it falls at 110 % of gravity, rolling
    // 0.2 a frame, its hit throws the turret's list, and it blows up 200 ms after, of no list; it
    // dies on the ground at most 9 × 64 / 30² = 0.64 above it, which throws no list.
    let [jet] = &*looks[&name("jet")].death.ways else {
        panic!("a jet of one way");
    };
    assert_eq!(jet.wrecks, DeathWrecks::NONE);
    let stage = |wrecks: Vec<WreckList>| FallStage {
        effects: Vec::new(),
        wrecks,
    };
    assert_eq!(
        jet.fall,
        Some(DeathFall {
            gravity: num(110.0 / 100.0),
            roll: num(0.2 * 30.0),
            spiral: None,
            start: stage(vec![death]),
            hit: stage(vec![turrets]),
            blow_up_after: num(200.0 / 1000.0),
            blow_up: stage(Vec::new()),
            ground: Some(GroundDeath {
                height: num(9.0 * 64.0 / (30.0 * 30.0)),
                stage: stage(Vec::new()),
            }),
        })
    );
    // The helicopter spirals by a push of 350 a frame over its mass of 50 each frame, 350 × 30 ÷
    // 50 = 210 a second squared, along a way that turns 140° a second, kept 0.9999 each step; its
    // hover brakes by the least of its 240 and its death's 190, and accelerates by its damaged 50;
    // it spins from 100° to 300° a second by 10° each 0.1 s, falls at 12 % of gravity, and blows
    // up 1.5 s after it hits.
    let heli = &looks[&name("heli")].death.ways[0];
    assert_eq!(
        heli.fall,
        Some(DeathFall {
            gravity: num(12.0 / 100.0),
            roll: Num::ZERO,
            spiral: Some(Spiral {
                push: num(210.0),
                turn: num(140.0_f32.to_radians()),
                fade: num(0.9999),
                braking: num(190.0),
                acceleration: num(50.0),
                spin: SelfSpin {
                    least: num(100.0_f32.to_radians()),
                    most: num(300.0_f32.to_radians()),
                    change: Some(SpinChange::new(num(10.0_f32.to_radians()), num(0.1)).unwrap()),
                },
            }),
            start: stage(Vec::new()),
            hit: stage(Vec::new()),
            blow_up_after: num(1500.0 / 1000.0),
            blow_up: stage(Vec::new()),
            ground: None,
        })
    );
    // What each list and fall leaves, once a cause for each name.
    let causes = |name: &str| -> Vec<EffectDropCause> {
        (losses.iter())
            .filter(|dropped| dropped.name == name)
            .map(|dropped| dropped.cause)
            .collect()
    };
    assert_eq!(
        causes("OCL_Death"),
        [EffectDropCause::WreckModel, EffectDropCause::CreationNugget]
    );
    assert_eq!(
        causes("OCL_Turret"),
        [
            EffectDropCause::WreckLaunch,
            EffectDropCause::CreationObject
        ]
    );
    assert_eq!(
        causes("Tank"),
        [
            EffectDropCause::DieStatus,
            EffectDropCause::DieWeapon,
            EffectDropCause::DieOverlap,
            EffectDropCause::ExemptStatus,
            EffectDropCause::NoCreationList,
        ]
    );
    assert_eq!(causes("Jet"), [EffectDropCause::FallMoment]);
    assert_eq!(causes("Heli"), [EffectDropCause::FallMoment]);
}

#[test]
fn a_number_the_engine_does_not_hold_drops_its_objects_wrecks_alone() {
    // A number holds below 2³⁹ = 549755813888. The wild tank's debris is forced by 2³⁹ over a
    // mass of 1, the tank's by 100 to 150 over 50, and the generic debris sinks 2³⁹ a second.
    const OBJECTS: &str = "Object Wild
  Behavior = SlowDeathBehavior S
    OCL = MIDPOINT OCL_Turret
    OCL = FINAL OCL_Wild
  End
End
Object Tank
  Behavior = SlowDeathBehavior S
    OCL = FINAL OCL_Turret
  End
End
Object GenericDebris
  Behavior = SlowDeathBehavior S
    SinkDelay = 1000
    SinkRate = 549755813888
    DestructionDelay = 2000
  End
End
";
    const LISTS: &str = "ObjectCreationList OCL_Wild
  CreateDebris
    ModelNames = AVTurret
    Mass = 1.0
    Disposition = RANDOM_FORCE
    MinForceMagnitude = 549755813888
    MaxForceMagnitude = 549755813888
  End
End
ObjectCreationList OCL_Turret
  CreateDebris
    ModelNames = AVTurret
    Mass = 50.0
    Disposition = RANDOM_FORCE
    MinForceMagnitude = 100
    MaxForceMagnitude = 150
  End
End
";
    let mut files = ObjectFiles::default();
    files.read(OBJECTS.as_bytes()).unwrap();
    let objects = files.finish();
    let mut lists = CreationListIni::default();
    lists.read(LISTS.as_bytes()).unwrap();
    let locomotors = LocomotorIni::default();
    let name = declared;
    let mut looks: BTreeMap<DeclaredName, ClientUnit> = ["wild", "tank"]
        .map(|look| (name(look), ClientUnit::new(Vec::new())))
        .into();
    let mut written = |_: &str, _: &mut LossLog| Ok(true);
    let names = RulesNames::default();
    let sources = WreckSources {
        objects: &objects,
        names: &names,
        lists: &lists,
        locomotors: &locomotors,
        gravity: -64.0,
    };
    let mut losses = LossLog::default();
    WreckImport::new(sources, &mut written, &mut losses)
        .unwrap()
        .name(&mut looks)
        .unwrap();
    // The generic debris's sink and the wild tank's wrecks drop, each counted once; the wild
    // tank keeps its way, of no wreck of the list that converts either, and the tank's debris
    // rests where it lands.
    let dropped = |name: &str| Dropped::of(name, EffectDropCause::Number);
    assert_eq!(effects(losses), [dropped("GenericDebris"), dropped("Wild")]);
    let wild = DeathLook {
        ways: vec![WayLook::NONE],
        dies: Vec::new(),
    };
    assert_eq!(looks[&name("wild")].death, wild);
    let still = WreckSink {
        life: None,
        delay: Num::ZERO,
        rate: Num::ZERO,
        gone: Num::ZERO,
    };
    let tank = &looks[&name("tank")].death.ways[0].wrecks;
    let sinks: Vec<WreckSink> = (tank.end.iter())
        .flat_map(|list| list.0.iter().map(|wreck| wreck.sink))
        .collect();
    assert_eq!(sinks, [still]);
    assert_eq!((tank.start.len(), tank.middle.len()), (0, 0));

    // A gravity whose 9 frames squared no number holds is the mode's own, and stops the import:
    // 9 ÷ 900 of 2⁴⁶ is 2³⁹ and a little, and of 2⁴⁵ half of it.
    let gravity = |gravity: f32| {
        let mut written = |_: &str, _: &mut LossLog| Ok(true);
        let mut losses = LossLog::default();
        WreckImport::new(
            WreckSources { gravity, ..sources },
            &mut written,
            &mut losses,
        )
        .map(|_| ())
    };
    let past = -(2.0_f32.powi(46));
    assert!(matches!(gravity(past), Err(ZeroHourError::Gravity)));
    assert!(matches!(gravity(past / 2.0), Ok(())));
}

#[test]
fn a_death_sinks_or_collapses_and_a_toppler_falls_whatever_its_life() {
    // A soldier sinks from 1.5 s, up to 0.5 s later, at 0.5 a second; a house of a sinking slow
    // death collapses instead; a husk that sinks at 0 moves not; a tree of no life falls and sinks
    // by its slow death of `TOPPLED`, and so does a lamp of life; a post of no such death falls
    // not.
    let text = "Object Corpse
  Behavior = SlowDeathBehavior S
    SinkDelay = 1500
    SinkDelayVariance = 500
    SinkRate = 0.5
    DestructionDelay = 3000
  End
End
Object House
  Behavior = SlowDeathBehavior S
    SinkRate = 2
    DestructionDelay = 3000
  End
  Behavior = StructureCollapseUpdate C
    MinCollapseDelay = 500
    MaxCollapseDelay = 1000
    CollapseDamping = 0.25
    MaxShudder = 0.6
  End
End
Object Husk
  Behavior = SlowDeathBehavior S
    DestructionDelay = 3000
  End
End
Object Tree
  Behavior = ToppleUpdate T
    BounceVelocityPercent = 20%
  End
  Behavior = SlowDeathBehavior S
    DeathTypes = NONE +TOPPLED
    SinkDelay = 14000
    SinkRate = 2
    DestructionDelay = 20000
  End
End
Object Lamp
  Body = ActiveBody B
    MaxHealth = 100.0
  End
  Behavior = ToppleUpdate T
  End
  Behavior = SlowDeathBehavior S
    DeathTypes = NONE +TOPPLED
    DestructionDelay = 20000
  End
End
Object Post
  Behavior = ToppleUpdate T
  End
End
";
    let mut files = ObjectFiles::default();
    files.read(text.as_bytes()).unwrap();
    let objects = files.finish();
    let names = ["corpse", "house", "husk", "tree", "lamp", "post"];
    let mut looks: BTreeMap<DeclaredName, ClientUnit> = names
        .map(|look| (declared(look), ClientUnit::new(Vec::new())))
        .into();
    let mut written = |_: &str, _: &mut LossLog| Ok(true);
    let names = RulesNames::default();
    let sources = WreckSources {
        objects: &objects,
        names: &names,
        lists: &CreationListIni::default(),
        locomotors: &LocomotorIni::default(),
        gravity: -64.0,
    };
    let mut losses = LossLog::default();
    WreckImport::new(sources, &mut written, &mut losses)
        .unwrap()
        .name(&mut looks)
        .unwrap();
    assert_eq!(effects(losses), []);
    let look = |name: &str| &looks[&declared(name)];
    let sink = DeathMotion::Sink(ModelSink {
        delay: SpanS::new(num(1.5), num(2.0)).unwrap(),
        rate: Speed::new(num(0.5)).unwrap(),
    });
    let motion = |name: &str| look(name).death.ways[0].motion;
    assert_eq!(motion("corpse"), Some(sink));
    // Its drop's speed grows by 64 × (1 − 0.25) = 48 a second each second, from 0.5 s to 1 s,
    // its shudder of 0.6 drawn each frame.
    let collapse = DeathMotion::Collapse(Collapse {
        delay: SpanS::new(num(0.5), num(1.0)).unwrap(),
        gravity: num(48.0),
        shudder: Some(Shudder::new(num(1.0 / 30.0), num(0.6)).unwrap()),
    });
    assert_eq!(motion("house"), Some(collapse));
    assert_eq!(motion("husk"), None);
    // From 20 % of its feller's speed a frame, 30 frames a second, at 1 % of that speed a frame
    // squared, 1 % × 30 of it a second squared; it bounces at 20 %, lies at π/2 − π/64 and stills
    // under 0.01 a frame, 0.3 a second; it sinks 2 a second from 14 s.
    let topple = ToppleLook {
        velocity: num(20.0 / 100.0),
        acceleration: num(1.0 / 100.0 * 30.0),
        bounce: Share::billionths(200_000_000).unwrap(),
        rest: num(0.01 * 30.0),
        angle: num(FRAC_PI_2 - PI / 64.0),
        sink: Some(ModelSink {
            delay: SpanS::new(num(14.0), num(14.0)).unwrap(),
            rate: Speed::new(num(2.0)).unwrap(),
        }),
    };
    assert_eq!(look("tree").topple, Some(topple));
    // Its way of `TOPPLED` sinks as its topple's does.
    let sinks = DeathMotion::Sink(ModelSink {
        delay: SpanS::new(num(14.0), num(14.0)).unwrap(),
        rate: Speed::new(num(2.0)).unwrap(),
    });
    assert_eq!(motion("tree"), Some(sinks));
    assert_eq!(look("post").death.ways, []);
    // A lamp of the module's percents, 20 %, 1 % and 30 %, falls as the tree but bounces at 30 %,
    // and sinks not, as its slow death sinks not.
    let lamp = ToppleLook {
        bounce: Share::billionths(300_000_000).unwrap(),
        sink: None,
        ..topple
    };
    assert_eq!(look("lamp").topple, Some(lamp));
    assert_eq!(look("post").topple, None);
}
