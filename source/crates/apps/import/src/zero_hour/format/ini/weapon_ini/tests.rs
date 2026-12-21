use super::*;
use crate::zero_hour::format::ini::object_ini::fight_data::IniNeutronMissile;
use crate::zero_hour::format::ini::object_ini::ini_death_weapon::IniDeathWeapon;
use crate::zero_hour::format::ini::object_ini::ini_fire_weapon::IniFireWeapon;
use crate::zero_hour::format::ini::object_ini::ini_uplink_cannon::IniUplinkCannon;
use crate::zero_hour::rules::game_time;

#[test]
fn a_weapon_reads_its_numbers_its_type_its_times_and_its_projectile() {
    let mut ini = WeaponIni::default();
    ini.read(samples::WEAPONS.as_bytes()).unwrap();
    let rifle = ini.get("RangerRifle").unwrap();
    assert_eq!(
        *rifle,
        IniWeapon {
            damage: 5.0,
            radius: 0.0,
            secondary_damage: 0.0,
            secondary_radius: 0.0,
            scatter: 0.0,
            infantry_scatter: 0.0,
            range: 100.0,
            speed: IniWeapon::INSTANT,
            pitch: [-180.0, 180.0],
            aim_delta: 0.0,
            laser: None,
            laser_bone: None,
            faerie_fire: false,
            assist_range: 0.0,
            anti_ground: true,
            anti_air: false,
            anti_mine: false,
            anti_projectiles: AntiProjectiles::NONE,
            affects: RadiusAffects::DEFAULT,
            collides: CollideMask::DEFAULT,
            at_self: false,
            continuous_fire: ContinuousFire::default(),
            upgrade: UpgradeBonus::default(),
            min_range: 0.0,
            continue_range: 0.0,
            damage_type: DamageType::SmallArms,
            death_type: DeathType::Normal,
            delay: ShotDelay::Fixed(100),
            pattern: Vec::new(),
            pattern_scale: 0.0,
            clip_size: 3,
            clip_reload_ms: 700,
            reloads_at_home: false,
            pre_attack_ms: 0,
            pre_attack_type: PrefireType::Shot,
            projectile: None,
            stream: None,
            detonation_list: None,
            fire_list: None,
            remnant: None,
            fire_fx: None,
            detonation_fx: None,
            exhaust: None,
            fire_sound: None,
            fire_sound_loop_ms: 0,
            falls_off: false,
        }
    );
    // The cannon's shell detonates on structures and walls, and its radius damages every
    // relation but its own unit; its pitch and its aim are read in degrees.
    let cannon = ini.get("TankCannon").unwrap();
    assert_eq!(cannon.projectile.as_deref(), Some("TankShell"));
    // Its effects: its fire's and its hit's lists, and no exhaust, of `NONE`.
    assert_eq!(
        [&cannon.fire_fx, &cannon.detonation_fx, &cannon.exhaust].map(Option::as_deref),
        [Some("FX_TankFire"), Some("FX_TankHit"), None]
    );
    // Its fire's sound, looped over 80 ms as it fires again.
    assert_eq!(
        (cannon.fire_sound.as_deref(), cannon.fire_sound_loop_ms),
        (Some("TankCannonFire"), 80)
    );
    assert_eq!((cannon.pitch, cannon.aim_delta), ([-15.0, 15.0], 30.0));
    // Its death type, of either case, where the rifle's is the default.
    assert_eq!(cannon.death_type, DeathType::Exploded);
    let collides = CollideMask {
        walls: true,
        ..CollideMask::DEFAULT
    };
    assert_eq!(cannon.collides, collides);
    assert_eq!(cannon.affects, RadiusAffects::DEFAULT);
    assert_eq!(
        ini.get("Pistol").unwrap().delay,
        ShotDelay::Random { min: 200, max: 400 }
    );
    // A pattern's points in order, of either case and of a label cut from its value or not, and
    // its scale; none and 0 by default.
    let mut scud = WeaponIni::default();
    let text = b"Weapon Scud\n  ScatterTargetScalar = 120\n  ScatterTarget = X: 0.5 Y:-1\n  \
        scattertarget = x:-0.25 y: 0\nEnd\n";
    scud.read(text).unwrap();
    let scud = scud.get("Scud").unwrap();
    assert_eq!(
        (scud.pattern.clone(), scud.pattern_scale),
        (vec![[0.5, -1.0], [-0.25, 0.0]], 120.0)
    );
    let pistol = ini.get("Pistol").unwrap();
    assert_eq!(
        (pistol.pattern.clone(), pistol.pattern_scale),
        (vec![], 0.0)
    );
    // A weapon that names no type is of the default; a type of none of the game's names is
    // refused, as the game's reader refuses it.
    assert_eq!(
        ini.get("Mortar").unwrap().damage_type,
        DamageType::Explosion
    );
    let mut other = WeaponIni::default();
    assert_eq!(
        other.read(b"Weapon W\n  DamageType = SPLASH\nEnd\n"),
        Err(IniError::NotListed { line: 2 })
    );
    let knife = ini.get("Knife").unwrap();
    assert_eq!(
        (knife.pre_attack_ms, knife.pre_attack_type),
        (833, PrefireType::Attack)
    );
    assert_eq!(
        other.read(b"Weapon W\n  PreAttackType = PER_TURN\nEnd\n"),
        Err(IniError::NotListed { line: 2 })
    );
    // A secondary damage, a stream's name and the lists of a detonation and of a firing are
    // read; a name of `None` names no stream and no list.
    let mut extra = WeaponIni::default();
    let text = "Weapon W\n  SecondaryDamage = 2.5\n  ProjectileStreamName = Stream\n  \
                ProjectileDetonationOCL = OCL_Field\n  FireOCL = OCL_Fired\nEnd\nWeapon V\n  \
                ProjectileStreamName = None\n  ProjectileDetonationOCL = None\nEnd\n";
    extra.read(text.as_bytes()).unwrap();
    let sprayed = extra.get("W").unwrap();
    assert_eq!(
        (
            sprayed.secondary_damage,
            sprayed.stream.as_deref(),
            sprayed.detonation_list.as_deref(),
            sprayed.fire_list.as_deref()
        ),
        (2.5, Some("Stream"), Some("OCL_Field"), Some("OCL_Fired"))
    );
    let plain = extra.get("V").unwrap();
    assert_eq!((&plain.stream, &plain.detonation_list), (&None, &None));
    assert!(ini.get("rangerrifle").is_none());
    // A laser names its beam's object and the bone it starts at.
    let beam = ini.get("Beam").unwrap();
    let names = (beam.laser.as_deref(), beam.laser_bone.as_deref());
    assert_eq!(names, (Some("BeamLaser"), Some("Muzzle01")));
    // `SUICIDE` is held by a list of it, or added by `+`, and gone after `NONE`, a list
    // without it, or `-`.
    let affects = |lines: &str| {
        let mut ini = WeaponIni::default();
        ini.read(format!("Weapon W\n{lines}End\n").as_bytes())
            .unwrap();
        ini.get("W").unwrap().affects.suicide
    };
    assert!(affects("  RadiusDamageAffects = ENEMIES SUICIDE\n"));
    assert!(affects("  RadiusDamageAffects = +SUICIDE\n"));
    assert!(!affects(
        "  RadiusDamageAffects = SUICIDE\n  RadiusDamageAffects = NONE\n"
    ));
    assert!(!affects(
        "  RadiusDamageAffects = SUICIDE\n  RadiusDamageAffects = ENEMIES\n"
    ));
    assert!(!affects("  RadiusDamageAffects = +SUICIDE -SUICIDE\n"));
    // `SELF` is the unit itself; a name the game does not list is refused, as its reader
    // refuses it.
    let mut own = WeaponIni::default();
    own.read(b"Weapon W\n  RadiusDamageAffects = SELF NOT_SIMILAR\nEnd\n")
        .unwrap();
    let own = own.get("W").unwrap().affects;
    let expected = RadiusAffects {
        source: true,
        not_similar: true,
        ..RadiusAffects::NONE
    };
    assert_eq!(own, expected);
    for line in [
        "RadiusDamageAffects = FRIENDS",
        "ProjectileCollidesWith = STRUCTURES TREES",
    ] {
        let text = format!("Weapon W\n  {line}\nEnd\n");
        let read = WeaponIni::default().read(text.as_bytes());
        assert_eq!(read, Err(IniError::NotListed { line: 2 }), "{line}");
    }
    // The minigun's stages above 1 and 5 shots give it twice and thrice its rate of fire,
    // names of either case, and its coast is 2,000 ms; its upgrade's damage is no stage's.
    // The spinner's fast stage changes its damage too; a later line of a field takes the
    // earlier's place, so one back to 100 % changes nothing.
    let minigun = ini.get("Minigun").unwrap().continuous_fire;
    assert_eq!(
        (minigun.shots, minigun.coast_ms, minigun.rates()),
        ([1, 5], 2000, [2.0, 3.0])
    );
    assert!(!minigun.changes_other_fields());
    assert!(
        ini.get("Spinner")
            .unwrap()
            .continuous_fire
            .changes_other_fields()
    );
    // The minigun's upgrade gives 125 % of its damage and changes nothing else; a bonus of
    // another field changes one.
    let upgrade = ini.get("Minigun").unwrap().upgrade;
    assert_eq!(
        (upgrade.damage(), upgrade.changes_other_fields()),
        (1.25, false)
    );
    assert_eq!(rifle.upgrade.damage(), 1.0);
    let mut ranged = WeaponIni::default();
    ranged
        .read(b"Weapon W\n  WeaponBonus = PLAYER_UPGRADE RANGE 150%\nEnd\n")
        .unwrap();
    assert!(ranged.get("W").unwrap().upgrade.changes_other_fields());
    let undone = "Weapon W\n  WeaponBonus = CONTINUOUS_FIRE_MEAN DAMAGE 150%\n  \
                  WeaponBonus = CONTINUOUS_FIRE_MEAN DAMAGE 100%\nEnd\n";
    let mut read = WeaponIni::default();
    read.read(undone.as_bytes()).unwrap();
    let undone = read.get("W").unwrap().continuous_fire;
    assert_eq!(undone.rates(), [1.0, 1.0]);
    assert!(!undone.changes_other_fields());
    for line in [
        "WeaponBonus = CONTINUOUS_FIRE_SLOW RATE_OF_FIRE 200%",
        "WeaponBonus = VETERAN SPEED 200%",
    ] {
        let text = format!("Weapon W\n  {line}\nEnd\n");
        let read = WeaponIni::default().read(text.as_bytes());
        assert_eq!(read, Err(IniError::NotListed { line: 2 }), "{line}");
    }
    assert!(!ini.get("Stinger").unwrap().anti_ground);
    // The interceptor hits any projectile but a missile.
    let interceptor = AntiProjectiles {
        other: true,
        ..AntiProjectiles::NONE
    };
    assert_eq!(
        ini.get("Interceptor").unwrap().anti_projectiles,
        interceptor
    );
    // A line outside a block, and a block left open, are refused.
    let read = |text: &[u8]| WeaponIni::default().read(text);
    assert_eq!(
        read(b"PrimaryDamage = 5\r\n"),
        Err(IniError::NotBlock { line: 1 })
    );
    assert_eq!(read(b"Weapon Open\r\n"), Err(IniError::Unclosed));
}

#[test]
fn a_neutron_missiles_death_is_an_object_that_fires_its_blasts_and_runs_its_midpoint_list() {
    // The missile reads its flight; its slow death's blasts that deal damage, the second alone,
    // become the weapons its blast object fires at its place, its first at 1,180 ms, the game's
    // ⌊1,180 × 0.03⌋ + 1 = 36 frames, which an initial delay of ⌈35.5⌉ frames gives; each waits
    // the whole death, 3,501 ms, so it fires once. Its one `MIDPOINT` list is a death weapon's of
    // no damage. A missile of two slow deaths, of which the game draws one, and one of a death
    // of no finite time make none (09-zero-hour.md, A neutron missile's death is an object of its blasts).
    const MISSILES: &str = "\
        Object Nuke\n KindOf = UNATTACKABLE\n\
         Body = ActiveBody M1\n  MaxHealth = 100\n End\n\
         Behavior = NeutronMissileUpdate M2\n  DistanceToTravelBeforeTurning = 300\n\
          MaxTurnRate = 7200\n  ForwardDamping = 0.1\n  RelativeSpeed = 2.0\n\
          TargetFromDirectlyAbove = 500\n End\n\
         Behavior = NeutronMissileSlowDeathBehavior M3\n  DestructionDelay = 3501\n\
          OCL = MIDPOINT Field\n  Blast1Enabled = Yes\n  Blast1Delay = 580\n\
          Blast1OuterRadius = 60\n\
          Blast2Enabled = Yes\n  Blast2Delay = 1180\n  Blast2InnerRadius = 60\n\
          Blast2OuterRadius = 210\n  Blast2MaxDamage = 3500\n  Blast2MinDamage = 300\n End\n\
        End\n\
        Object Twice\n\
         Behavior = NeutronMissileSlowDeathBehavior M1\n  Blast1Enabled = Yes\n\
          Blast1OuterRadius = 60\n  Blast1MaxDamage = 10\n End\n\
         Behavior = SlowDeathBehavior M2\n End\n\
        End\n\
        Object Forever\n\
         Behavior = NeutronMissileSlowDeathBehavior M1\n  DestructionDelay = inf\n\
          Blast1Enabled = Yes\n  Blast1OuterRadius = 60\n  Blast1MaxDamage = 10\n End\n\
        End\n";
    let mut files = ObjectFiles::default();
    files.read(MISSILES.as_bytes()).unwrap();
    let mut weapons = WeaponIni::default();
    weapons.add_neutron_blasts(&mut files);
    let objects = files.finish();
    let nuke = objects.named("Nuke").unwrap();
    assert_eq!(
        nuke.fight().neutron,
        Some(IniNeutronMissile {
            straight: 300.0,
            turn_rate: 7200.0,
            damping: 0.1,
            relative_speed: 2.0,
            above: 500.0,
        })
    );
    let blast = objects.named("NukeNeutronBlast").unwrap();
    assert_eq!(blast.kinds(), nuke.kinds());
    assert_eq!(blast.fight().body, nuke.fight().body);
    let [fired] = blast.fire_weapons() else {
        panic!("one blast deals damage");
    };
    assert_eq!(fired.weapon.as_deref(), Some("NukeNeutronBlast2"));
    assert_eq!(game_time::of_duration(fired.delay_ms), Ok(1200));
    let midpoint = IniDeathWeapon {
        weapon: Some("NukeNeutronBlastMidpoint".to_owned()),
        starts_active: true,
        ..IniDeathWeapon::default()
    };
    assert_eq!(blast.death_weapons(), [midpoint]);
    assert_eq!(
        weapons.get("NukeNeutronBlast2"),
        Some(&IniWeapon {
            damage: 3500.0,
            radius: 60.0,
            secondary_damage: 300.0,
            secondary_radius: 210.0,
            falls_off: true,
            damage_type: DamageType::Explosion,
            death_type: DeathType::Exploded,
            delay: ShotDelay::Fixed(3501),
            ..IniWeapon::default()
        })
    );
    assert_eq!(
        weapons.get("NukeNeutronBlastMidpoint"),
        Some(&IniWeapon {
            fire_list: Some("Field".to_owned()),
            ..IniWeapon::default()
        })
    );
    for missile in ["Twice", "Forever"] {
        assert!(objects.named(&format!("{missile}NeutronBlast")).is_none());
        assert!(weapons.get(&format!("{missile}NeutronBlast1")).is_none());
    }
}

#[test]
fn a_cannons_beam_is_its_lasers_object_that_pulses_its_damage_at_its_place() {
    // The cannon's beam travels 2.5 s, fires 10 s and grows 2 s: each of its 40 pulses deals
    // 10 s × 400 / 40 = 100 within half its laser's outer width of 26 times 3.4, 44.2, and waits
    // its firing and shrink, 12 s, as its spread times it, and leaves the cannon's remnant where
    // it strikes. Its beam is its laser's object, which
    // fires the pulse from its travel on. A cannon of no pulse, and one
    // of no laser, make none (09-zero-hour.md, The Particle Cannon's beam is a unit its building
    // drives). One whose firing and growth together are no finite time makes none.
    const CANNONS: &str = "\
        Object Laser\n KindOf = IMMOBILE\n VisionRange = 100\n\
         Draw = W3DLaserDraw M1\n  OuterBeamWidth = 26.0\n End\n\
        End\n\
        Object Cannon\n\
         Behavior = ParticleUplinkCannonUpdate M1\n  SpecialPowerTemplate = Uplink\n\
          RaiseAntennaTime = 4667\n  ReadyDelayTime = 2000\n\
          TotalFiringTime = 10000\n  DamagePerSecond = 400\n  TotalDamagePulses = 40\n\
          WidthGrowTime = 2000\n  BeamTravelTime = 2500\n  DamageType = PARTICLE_BEAM\n\
          DamageRadiusScalar = 3.4\n  ParticleBeamLaserName = Laser\n\
          DamagePulseRemnantObjectName = Remnant\n  ManualDrivingSpeed = 20\n\
          ManualFastDrivingSpeed = 40\n  DoubleClickToFastDriveDelay = 500\n End\n\
        End\n\
        Object Pulseless\n\
         Behavior = ParticleUplinkCannonUpdate M1\n  TotalFiringTime = 10000\n\
          WidthGrowTime = 2000\n  ParticleBeamLaserName = Laser\n End\n\
        End\n\
        Object Unlit\n\
         Behavior = ParticleUplinkCannonUpdate M1\n  TotalDamagePulses = 40\n End\n\
        End\n\
        Object Endless\n\
         Behavior = ParticleUplinkCannonUpdate M1\n  TotalFiringTime = 3e38\n\
          WidthGrowTime = 3e38\n  TotalDamagePulses = 40\n  ParticleBeamLaserName = Laser\n\
         End\n\
        End\n\
        Object Long\n\
         Behavior = ParticleUplinkCannonUpdate M1\n  TotalFiringTime = 3e9\n\
          TotalDamagePulses = 40\n  ParticleBeamLaserName = Laser\n End\n\
        End\n";
    let mut files = ObjectFiles::default();
    files.read(CANNONS.as_bytes()).unwrap();
    let mut weapons = WeaponIni::default();
    weapons.add_uplink_beams(&mut files);
    let objects = files.finish();
    let cannon = IniUplinkCannon {
        power: Some("Uplink".to_owned()),
        raise_ms: 4667.0,
        ready_delay_ms: 2000.0,
        travel_ms: 2500.0,
        firing_ms: 10000.0,
        grow_ms: 2000.0,
        pulses: 40,
        damage_per_second: 400.0,
        damage_type: DamageType::ParticleBeam,
        death_type: DeathType::Lasered,
        radius_scalar: 3.4,
        laser: Some("Laser".to_owned()),
        remnant: Some("Remnant".to_owned()),
        speed: 20.0,
        fast_speed: 40.0,
        double_click_ms: 500.0,
    };
    assert_eq!(
        objects.named("Cannon").unwrap().uplink_cannon(),
        Some(&cannon)
    );
    let laser = objects.named("Laser").unwrap();
    let beam = objects.named("CannonBeam").unwrap();
    assert_eq!(beam.kinds(), laser.kinds());
    assert_eq!(beam.draws(), laser.draws());
    assert_eq!(beam.beam_of.as_ref(), Some(&cannon));
    let pulse = IniFireWeapon {
        weapon: Some("CannonBeamPulse".to_owned()),
        delay_ms: 2500.0,
        exclusive_ms: 0.0,
    };
    assert_eq!(beam.fire_weapons(), [pulse]);
    let radius = 26.0_f32 * 0.5 * 3.4;
    assert_eq!(
        weapons.get("CannonBeamPulse"),
        Some(&IniWeapon {
            damage: 100.0,
            radius,
            range: radius,
            damage_type: DamageType::ParticleBeam,
            death_type: DeathType::Lasered,
            delay: ShotDelay::Fixed(12000),
            remnant: Some("Remnant".to_owned()),
            ..IniWeapon::default()
        })
    );
    // A firing past an i32's milliseconds waits its most, which fires it once all the same.
    let long = weapons.get("LongBeamPulse").unwrap();
    assert_eq!(long.delay, ShotDelay::Fixed(i32::MAX));
    for cannon in ["Pulseless", "Unlit", "Endless"] {
        assert!(
            objects.named(&format!("{cannon}Beam")).is_none(),
            "{cannon}"
        );
        assert!(
            weapons.get(&format!("{cannon}BeamPulse")).is_none(),
            "{cannon}"
        );
    }
}
