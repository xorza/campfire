use super::*;

#[test]
fn each_flag_tests_its_part_of_a_unit_and_any_other_none() {
    let mut game_data = GameDataIni::default();
    game_data.damaged_threshold = 0.5;
    game_data.really_damaged_threshold = 0.25;
    // A power plant's rods and a model condition of `USER_1` an upgrade sets.
    let plant = "Object Plant\n  Behavior = PowerPlantUpgrade M1\n    TriggeredBy = Upgrade_A\n  End\n  \
                 Behavior = ModelConditionUpgrade M2\n    TriggeredBy = Upgrade_A\n    \
                 ConditionFlag = USER_1\n  End\nEnd\n";
    let objects = ObjectIni::of(&[plant]);
    let flags = LookFlags::of(&game_data, &RulesNames::default(), &objects).unwrap();
    let test = |flag: &str| flags.condition(flag).unwrap().test.expect("a tested flag");
    let untested = |flag: &str| flags.condition(flag).unwrap().test.is_none();
    let [quarter, half] = [4, 2].map(|part| Num::from_bits(Num::ONE.to_bits() / part));
    // A map's night and snow, which a unit holds or lacks by its own tags.
    let own = |held: &str, lacked: &str| {
        let [held, lacked] = [held, lacked].map(|name| DeclaredName::new(name).unwrap());
        let own = Some(OwnCondition { held, lacked });
        ConditionTest::Map { own }
    };
    assert_eq!(test("night"), own("own_night", "own_day"));
    assert_eq!(test("snow"), own("own_snow", "own_clear"));
    // Damaged above a quarter and at most half; really damaged above none and at most a
    // quarter.
    assert_eq!(
        test("damaged"),
        ConditionTest::Life(LifeShare::new(quarter, half).unwrap())
    );
    assert_eq!(
        test("reallydamaged"),
        ConditionTest::Life(LifeShare::new(Num::ZERO, quarter).unwrap())
    );
    assert_eq!(test("moving"), ConditionTest::Moving { still_ms: 250 });
    assert_eq!(test("attacking"), ConditionTest::Attacking);
    assert_eq!(test("captured"), ConditionTest::Owned);
    // Each stage of continuous fire, and its fall, the tag its modifier gives.
    let names = RulesNames::default();
    let [mean, fast] = names.continuous_fire.clone();
    assert_eq!(
        [
            "continuous_fire_mean",
            "continuous_fire_fast",
            "continuous_fire_slow"
        ]
        .map(test),
        [mean, fast, names.continuous_fire_slow].map(|tag| ConditionTest::Tag { tag })
    );
    // Aflame and smoldering the tags of a burning and of a unit burned out.
    assert_eq!(
        ["aflame", "smoldering"].map(test),
        [names.aflame, names.burned].map(|tag| ConditionTest::Tag { tag })
    );
    // A bike's first and last rider the tags of their weapon sets, which the bike holds beside
    // them; a rider past the eighth, or of none, is none.
    assert_eq!(
        ["rider1", "rider8"].map(test),
        ["set_rider_1", "set_rider_8"].map(|tag| ConditionTest::Tag {
            tag: DeclaredName::new(tag).unwrap()
        })
    );
    assert!(untested("rider9"));
    assert!(untested("rider0"));
    // Dying, and rubble, the damage state of no life, which only a dead unit holds.
    assert_eq!(test("dying"), ConditionTest::Dead);
    assert_eq!(test("rubble"), ConditionTest::Dead);
    assert_eq!(
        test("weaponset_player_upgrade"),
        ConditionTest::Tag {
            tag: RulesNames::default().weapon_upgrade
        }
    );
    // A site before and after a builder first built it, and one that grew in the tick.
    assert_eq!(
        [test("awaiting_construction"), test("partially_constructed")],
        [SiteStage::Waiting, SiteStage::Started].map(|stage| ConditionTest::Site { stage })
    );
    assert_eq!(
        test("actively_being_constructed"),
        ConditionTest::Tag {
            tag: DeclaredName::new("being_built").unwrap()
        }
    );
    // A jet's exhaust its flight on wings and its afterburner its takeoff's tag.
    assert_eq!(
        ["jetexhaust", "jetafterburner"].map(test),
        ["on_wings", "afterburner"].map(|tag| ConditionTest::Tag {
            tag: DeclaredName::new(tag).unwrap()
        })
    );
    // Each stage of a steer.
    assert_eq!(
        [
            "center_to_left",
            "left_to_center",
            "center_to_right",
            "right_to_center"
        ]
        .map(test),
        [
            SteerStage::CenterToLeft,
            SteerStage::LeftToCenter,
            SteerStage::CenterToRight,
            SteerStage::RightToCenter,
        ]
        .map(|stage| ConditionTest::Steer { stage })
    );
    // Each phase of an attack of slot A, B or C, of the look's group at its place, and the use of
    // a slot at any phase; a slot past C is none.
    let attack = |group, phase| ConditionTest::Attack { group, phase };
    assert_eq!(
        [
            test("preattack_a"),
            test("firing_b"),
            test("between_firing_shots_c"),
            test("reloading_a"),
            test("using_weapon_b"),
        ],
        [
            attack(0, Some(AttackPhase::PreAttack)),
            attack(1, Some(AttackPhase::Firing)),
            attack(2, Some(AttackPhase::Between)),
            attack(0, Some(AttackPhase::Reloading)),
            attack(1, None),
        ]
    );
    assert!(untested("firing_d"));
    // Each stage of a production door 1 to 4, of its door from 0; a door past 4 is none.
    let door = |door, stage| ConditionTest::Door { door, stage };
    assert_eq!(
        [
            test("door_1_opening"),
            test("door_2_waiting_open"),
            test("door_4_closing"),
        ],
        [
            door(0, DoorStage::Opening),
            door(1, DoorStage::Open),
            door(3, DoorStage::Closing),
        ]
    );
    assert!(untested("door_5_opening"));
    // Each stage of a deploy, as an uplink's antenna rises, stands and packs.
    let deploy = |stage| ConditionTest::Deploy { stage };
    assert_eq!(
        [test("unpacking"), test("deployed"), test("packing")],
        [
            deploy(DoorStage::Opening),
            deploy(DoorStage::Open),
            deploy(DoorStage::Closing),
        ]
    );
    // The flags an upgrade sets test the tags of their names, which the upgrades' modifiers give,
    // and a plant's rods' before its upgrade's (09-zero-hour.md, The rods extend for a time); a
    // flag none sets, none.
    let tag = |name: &str| ConditionTest::Tag {
        tag: DeclaredName::new(name).unwrap(),
    };
    assert_eq!(test("power_plant_upgraded"), tag("power_plant_upgraded"));
    assert_eq!(test("power_plant_upgrading"), tag("power_plant_upgrading"));
    assert_eq!(test("user_1"), tag("user_1"));
    assert!(untested("user_2"));
    assert!(untested("garrisoned"));
    // A flag that is no name; thresholds that do not fall, or reach none.
    assert!(
        matches!(flags.condition("1st"), Err(ZeroHourError::ConditionFlag(flag)) if flag == "1st")
    );
    for [damaged, really] in [[0.25, 0.5], [0.5, 0.0], [1.5, 0.5]] {
        game_data.damaged_threshold = damaged;
        game_data.really_damaged_threshold = really;
        assert!(
            matches!(
                LookFlags::of(&game_data, &RulesNames::default(), &objects),
                Err(ZeroHourError::DamageThresholds)
            ),
            "{damaged} {really}"
        );
    }
}
