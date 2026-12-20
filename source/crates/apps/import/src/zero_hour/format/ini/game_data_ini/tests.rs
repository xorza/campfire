use super::*;

#[test]
fn a_field_keeps_the_default_until_a_file_sets_it_and_the_last_file_wins() {
    // The terrain's fields: `AdjustCliffTextures` off and three-way blends on by default, and
    // the blends on for any count but 0.
    let mut ini = GameDataIni::default();
    let fields = |ini: &GameDataIni| {
        (
            ini.terrain.adjust_cliff_textures,
            ini.terrain.three_way_blends,
        )
    };
    assert_eq!(fields(&ini), (false, true));
    ini.read(b"GameData\n  MapName = NoName.map\nEnd\n")
        .unwrap();
    ini.read(b"GameData\n  AdjustCliffTextures = Yes\n  Use3WayTerrainBlends = 0\nEnd\n")
        .unwrap();
    assert_eq!(fields(&ini), (true, false));
    ini.read(b"GameData\n  adjustclifftextures = NO\n  Use3WayTerrainBlends = 2\nEnd\n")
        .unwrap();
    assert_eq!(fields(&ini), (false, true));
    // The shakes: the game's defaults, then retail's cinematic 7.5 and range of 200 once read.
    let shakes = IniShakes {
        intensities: [0.5, 1.0, 2.5, 5.0, 8.0, 12.0],
        most: 10.0,
        range: 150.0,
    };
    assert_eq!(ini.shakes, shakes);
    ini.read(b"GameData\n  ShakeCineExtremeIntensity = 7.5\n  MaxShakeRange = 200.0\nEnd\n")
        .unwrap();
    assert_eq!(
        ini.shakes,
        IniShakes {
            intensities: [0.5, 1.0, 2.5, 5.0, 7.5, 12.0],
            range: 200.0,
            ..shakes
        }
    );
    // No veterancy or garrison bonus by default; the shipped veteran's 110 % damage, 120 % rate
    // of fire and 120 % health, a heroic's 150 % health, and a garrison's 133 % range, once they
    // read; the other conditions and a garrison's other fields pass over.
    let none = GarrisonBonus {
        range: 1.0,
        damage: 1.0,
    };
    assert_eq!(
        (ini.veterancy, ini.garrison),
        ([VeterancyBonus::NONE; 3], none)
    );
    ini.read(
        b"GameData\n  WeaponBonus = VETERAN DAMAGE 110%\n  WeaponBonus = VETERAN RATE_OF_FIRE 120%\n  \
          WeaponBonus = GARRISONED RANGE 133%\n  WeaponBonus = GARRISONED RATE_OF_FIRE 200%\n  \
          WeaponBonus = HORDE DAMAGE 120%\n  HealthBonus_Veteran = 120%\n  \
          HealthBonus_Heroic = 150%\nEnd\n",
    )
    .unwrap();
    assert_eq!(
        ini.garrison,
        GarrisonBonus {
            range: 1.33,
            ..none
        }
    );
    assert_eq!(ini.plan_bonuses, [PlanBonus::NONE; 3]);
    ini.read(
        b"GameData\n  WeaponBonus = GARRISONED DAMAGE 125%\n  \
          WeaponBonus = BATTLEPLAN_BOMBARDMENT DAMAGE 120%\n  \
          WeaponBonus = BATTLEPLAN_SEARCHANDDESTROY RANGE 130%\n  \
          WeaponBonus = BATTLEPLAN_HOLDTHELINE RATE_OF_FIRE 90%\n  \
          WeaponBonus = BATTLEPLAN_HOLDTHELINE RADIUS 150%\nEnd\n",
    )
    .unwrap();
    assert_eq!(
        ini.garrison,
        GarrisonBonus {
            range: 1.33,
            damage: 1.25
        }
    );
    // Each plan's damage, range and rate of fire, by its condition; a radius passes over.
    let planned = |damage, range, rate_of_fire| PlanBonus {
        damage,
        range,
        rate_of_fire,
    };
    assert_eq!(
        ini.plan_bonuses,
        [
            planned(1.2, 1.0, 1.0),
            planned(1.0, 1.0, 0.9),
            planned(1.0, 1.3, 1.0)
        ]
    );
    let veteran = VeterancyBonus {
        damage: 1.1,
        rate_of_fire: 1.2,
        health: 1.2,
    };
    let heroic = VeterancyBonus {
        health: 1.5,
        ..VeterancyBonus::NONE
    };
    assert_eq!(ini.veterancy, [veteran, VeterancyBonus::NONE, heroic]);
    // A difficulty's rate of fire and health, not its damage, of a person's and of an AI's, each 1
    // until it reads.
    let mut solo = ini.solo;
    assert_eq!(
        solo,
        SoloBonuses {
            person: [SoloBonus::NONE; 3],
            ai: [SoloBonus::NONE; 3],
        }
    );
    ini.read(
        b"GameData\n  WeaponBonus = SOLO_AI_EASY RATE_OF_FIRE 80%\n  \
          WeaponBonus = SOLO_AI_HARD DAMAGE 300%\n  \
          WeaponBonus = SOLO_HUMAN_HARD RATE_OF_FIRE 120%\n  \
          HumanSoloPlayerHealthBonus_Easy = 150%\n  \
          AISoloPlayerHealthBonus_Normal = 75%\nEnd\n",
    )
    .unwrap();
    solo.ai[0].rate_of_fire = 0.8;
    solo.person[2].rate_of_fire = 1.2;
    solo.person[0].health = 1.5;
    solo.ai[1].health = 0.75;
    assert_eq!(ini.solo, solo);
    // A horde's rate of fire, not its damage, and Nationalism's and Fanaticism's, each 1 until
    // it reads.
    let morale = |horde, nationalism, fanaticism| MoraleRates {
        horde,
        nationalism,
        fanaticism,
    };
    assert_eq!(ini.morale_rates, morale(1.0, 1.0, 1.0));
    ini.read(
        b"GameData
  WeaponBonus = HORDE RATE_OF_FIRE 150%
            WeaponBonus = NATIONALISM RATE_OF_FIRE 125%
            WeaponBonus = FANATICISM RATE_OF_FIRE 130%
End
",
    )
    .unwrap();
    assert_eq!(ini.morale_rates, morale(1.5, 1.25, 1.3));
    // Frenzy's damage by level, each 1 until it reads; a frenzy's rate of fire changes none.
    assert_eq!(ini.frenzy_damage, [1.0; 3]);
    ini.read(
        b"GameData
  WeaponBonus = FRENZY_ONE DAMAGE 110%
  WeaponBonus = FRENZY_THREE DAMAGE 130%
  WeaponBonus = FRENZY_TWO RATE_OF_FIRE 200%
End
",
    )
    .unwrap();
    assert_eq!(ini.frenzy_damage, [1.1, 1.0, 1.3]);
    // A box pays 100 by default, the shipped file's 75 once it reads; none of no money.
    assert_eq!(ini.box_value.get(), 100);
    ini.read(b"GameData\n  ValuePerSupplyBox = 75\nEnd\n")
        .unwrap();
    assert_eq!(ini.box_value.get(), 75);
    // No particle lives by default, the shipped 2,500 once it reads.
    assert_eq!(ini.max_particles, 0);
    ini.read(b"GameData\n  MaxParticleCount = 2500\nEnd\n")
        .unwrap();
    assert_eq!(ini.max_particles, 2500);
    // No body system by default; a file's small fire and aflame, each of its three fields, the
    // others left as they were.
    assert_eq!(ini.body_systems, <[BodySystem; 7]>::default());
    let text = b"GameData\n  AutoFireParticleSmallPrefix = FireS\n  AutoFireParticleSmallSystem = FireFactionSmall\n  AutoFireParticleSmallMax = 2\n  AutoAflameParticleMax = 4\nEnd\n";
    ini.read(text).unwrap();
    let fire = BodySystem {
        prefix: "FireS".to_owned(),
        system: "FireFactionSmall".to_owned(),
        most: 2,
    };
    let aflame = BodySystem {
        most: 4,
        ..BodySystem::default()
    };
    assert_eq!(ini.body_systems[0], fire);
    assert_eq!(ini.body_systems[6], aflame);
    assert_eq!(ini.body_systems[1..6], <[BodySystem; 5]>::default());
    // No level's gain by default; the shipped animation, for 4 s, rising 15 a second.
    assert_eq!(ini.level_gain, LevelGain::default());
    let text = b"GameData\n  LevelGainAnimationName = LevelGainedAnimation\n  LevelGainAnimationTime = 4.0\n  LevelGainAnimationZRise = 15.0\nEnd\n";
    ini.read(text).unwrap();
    let gain = LevelGain {
        animation: "LevelGainedAnimation".to_owned(),
        seconds: 4.0,
        rise: 15.0,
    };
    assert_eq!(ini.level_gain, gain);
    // Gravity: −1 a frame squared by default, −900 a second squared at 30 frames a second; the
    // shipped −64 once it reads.
    assert_eq!(ini.gravity, -900.0);
    ini.read(b"GameData\n  Gravity = -64.0\nEnd\n").unwrap();
    assert_eq!(ini.gravity, -64.0);
    // No track by default, of none at once; the shipped 100 once they read, and a count past a
    // `u16` refused.
    assert_eq!((ini.track_marks, ini.most_tracks), (false, 0));
    ini.read(b"GameData\n  MakeTrackMarks = Yes\n  MaxTerrainTracks = 100\nEnd\n")
        .unwrap();
    assert_eq!((ini.track_marks, ini.most_tracks), (true, 100));
    assert_eq!(
        ini.read(b"GameData\n  MaxTerrainTracks = 70000\nEnd\n"),
        Err(IniError::Range { line: 2 })
    );
    // A selection's flash: white at 0.5 by default; the house's color at 1 once they read, and a
    // factor past 4, or not a number, refused.
    let flash = |ini: &GameDataIni| {
        let flash = ini.selection_flash;
        (flash.saturation, flash.house_color)
    };
    assert_eq!(flash(&ini), (0.5, false));
    ini.read(b"GameData\n  SelectionFlashSaturationFactor = 1.0\n  SelectionFlashHouseColor = Yes\nEnd\n")
        .unwrap();
    assert_eq!(flash(&ini), (1.0, true));
    for factor in ["4.5", "-1.0", "nan"] {
        let text = format!("GameData\n  SelectionFlashSaturationFactor = {factor}\nEnd\n");
        assert_eq!(ini.read(text.as_bytes()), Err(IniError::Range { line: 2 }));
    }
    assert_eq!(flash(&ini), (1.0, true));
    // The ground's stiffness: 0.5 by default, the shipped 0.8 once it reads.
    assert_eq!(ini.ground_stiffness, 0.5);
    ini.read(b"GameData\n  GroundStiffness = 0.8\nEnd\n")
        .unwrap();
    assert_eq!(ini.ground_stiffness, 0.8);
    // The damage thresholds, 0.5 and 0.1 by default, the shipped 0.7 and 0.35 once they read.
    let thresholds = |ini: &GameDataIni| [ini.damaged_threshold, ini.really_damaged_threshold];
    assert_eq!(thresholds(&ini), [0.5, 0.1]);
    ini.read(
        b"GameData
  UnitDamagedThreshold = 0.7
  UnitReallyDamagedThreshold = 0.35
End
",
    )
    .unwrap();
    assert_eq!(thresholds(&ini), [0.7, 0.35]);
    // No low-energy speed by default, and a power bar of base 7, 3 intervals and a yellow range
    // of 5; the shipped 0.5, 0.8 and 1.0 once they read, and the bar's fields as a file sets them.
    let low = |ini: &GameDataIni| ini.low_energy;
    let none = LowEnergy {
        min: 0.0,
        max: 0.0,
        penalty: 0.0,
    };
    let bar = IniPowerBar {
        base: 7,
        intervals: 3.0,
        yellow_range: 5,
    };
    assert_eq!((low(&ini), ini.power_bar), (none, bar));
    ini.read(
        b"GameData\n  MinLowEnergyProductionSpeed = 0.5\n  MaxLowEnergyProductionSpeed = 0.8\n  \
          LowEnergyPenaltyModifier = 1.0\n  PowerBarBase = 5\n  PowerBarIntervals = 4.0\n  \
          PowerBarYellowRange = 2\nEnd\n",
    )
    .unwrap();
    let shipped = LowEnergy {
        min: 0.5,
        max: 0.8,
        penalty: 1.0,
    };
    let set = IniPowerBar {
        base: 5,
        intervals: 4.0,
        yellow_range: 2,
    };
    assert_eq!((low(&ini), ini.power_bar), (shipped, set));
    // A sale gives back all of its cost by default, the shipped 50 % once it reads.
    assert_eq!(ini.sell_share, 1.0);
    ini.read(b"GameData\n  SellPercentage = 50%\nEnd\n")
        .unwrap();
    assert_eq!(ini.sell_share, 0.5);
    // A base regenerates nothing and waits no time by default; the shipped 0.3 % a second, the
    // game's `f32` of 0.3 ÷ 100, after 3,000 ms once it reads.
    assert_eq!((ini.base_regen_share, ini.base_regen_ms), (0.0, 0.0));
    ini.read(b"GameData\n  BaseRegenHealthPercentPerSecond = 0.3%\n  BaseRegenDelay = 3000\nEnd\n")
        .unwrap();
    assert_eq!(
        (ini.base_regen_share, ini.base_regen_ms),
        (0.3 / 100.0, 3000.0)
    );
    // A minefield reaches 40 from its object's center by default; the shipped 40 too once it
    // reads, here 55.
    assert_eq!(ini.minefield_distance, 40.0);
    ini.read(b"GameData\n  StandardMinefieldDistance = 55\nEnd\n")
        .unwrap();
    assert_eq!(ini.minefield_distance, 55.0);
    // The shroud: white, with clear cells whole, fogged ones at 127 and shrouded ones dark, until
    // a file sets them; a level past a byte refused.
    assert_eq!(
        (ini.shroud_color, ini.shroud_levels),
        ([255; 3], [255, 127, 0])
    );
    ini.read(
        b"GameData\n  ShroudColor = R:0 G:64 B:128\n  FogAlpha = 100\n  ShroudAlpha = 20\nEnd\n",
    )
    .unwrap();
    assert_eq!(
        (ini.shroud_color, ini.shroud_levels),
        ([0, 64, 128], [255, 100, 20])
    );
    assert_eq!(
        ini.read(b"GameData\n  ClearAlpha = 256\nEnd\n"),
        Err(IniError::Range { line: 2 })
    );
    assert_eq!(
        ini.read(b"GameData\n  ShroudColor = R:0 G:300 B:0\nEnd\n"),
        Err(IniError::Range { line: 2 })
    );

    // The shipped camera's fields, which the camera's conversion reads.
    let mut shipped = GameDataIni::default();
    shipped
            .read(b"GameData\n CameraPitch = 37.5\n CameraHeight = 232.0\n MaxCameraHeight = 310.0\n MinCameraHeight = 120.0\n HorizontalScrollSpeedFactor = 1.6;\n VerticalScrollSpeedFactor = 2.0\nEnd\n")
            .unwrap();
    assert_eq!(
        [
            shipped.camera_pitch,
            shipped.camera_height,
            shipped.min_camera_height,
            shipped.max_camera_height,
            shipped.horizontal_scroll,
            shipped.vertical_scroll,
        ],
        [37.5, 232.0, 120.0, 310.0, 1.6, 2.0]
    );

    let fails = |text: &[u8]| GameDataIni::default().read(text).unwrap_err();
    assert!(matches!(
        fails(b"GameData\n CameraPitch = steep\nEnd\n"),
        IniError::Real { line: 2, .. }
    ));
    // Three lights by default; a file may draw fewer, and none past the three a map keeps.
    assert_eq!(GameDataIni::default().global_lights(), 3);
    let mut two = GameDataIni::default();
    two.read(b"GameData\n NumberGlobalLights = 2\nEnd\n")
        .unwrap();
    assert_eq!(two.global_lights(), 2);
    assert_eq!(
        fails(b"GameData\n NumberGlobalLights = 4\nEnd\n"),
        IniError::Range { line: 2 }
    );
    assert_eq!(
        fails(b"GameData\n NumberGlobalLights = -1\nEnd\n"),
        IniError::Range { line: 2 }
    );
    for value in ["0", "-75"] {
        let text = format!("GameData\n ValuePerSupplyBox = {value}\nEnd\n");
        assert_eq!(fails(text.as_bytes()), IniError::Range { line: 2 });
    }
    assert_eq!(
        fails(b"GameData\n MaxParticleCount = -1\nEnd\n"),
        IniError::Range { line: 2 }
    );
    assert_eq!(fails(b"MapName = A.map\n"), IniError::NotBlock { line: 1 });
    assert_eq!(fails(b"End\n"), IniError::StrayEnd { line: 1 });
    assert_eq!(
        fails(b"GameData\n AdjustCliffTextures = True\nEnd\n"),
        IniError::Bool { line: 2 }
    );
    assert!(matches!(
        fails(b"GameData\n Use3WayTerrainBlends = one\nEnd\n"),
        IniError::Number { line: 2, .. }
    ));
    assert_eq!(
        fails(b"GameData\n AdjustCliffTextures\nEnd\n"),
        IniError::NoValue { line: 2 }
    );
    assert_eq!(fails(b"GameData\n"), IniError::Unclosed);
}
