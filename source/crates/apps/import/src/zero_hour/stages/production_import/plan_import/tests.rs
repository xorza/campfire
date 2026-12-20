use campfire_codec::Toml;

use super::*;
use crate::zero_hour::format::ini::object_ini::ObjectIni;
use crate::zero_hour::loss::import_loss::ImportLoss;
use crate::zero_hour::rules::type_name::TypeName;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::samples::declared;
use crate::zero_hour::types::import_names::ImportNames;
use crate::zero_hour::types::stores::Stores;

#[test]
fn a_battle_plan_is_three_casts_of_its_center_and_a_chain_of_modifiers_on_its_members() {
    // A center whose plans unpack in 3, 4 and 5 s and wait 1 s between a pack and an unpack, of
    // a button for each plan and one of none; a second center of another paralysis drops its
    // button; infantry and vehicles but aircraft are members.
    const OBJECTS: &str = "\
        Object Center\n KindOf = STRUCTURE\n CommandSet = CenterSet\n\
         Behavior = BattlePlanUpdate M1\n  SpecialPowerTemplate = ChangePlans\n\
          BombardmentPlanAnimationTime = 3000\n  HoldTheLinePlanAnimationTime = 4000\n\
          SearchAndDestroyPlanAnimationTime = 5000\n  TransitionIdleTime = 1000\n\
          ValidMemberKindOf = INFANTRY VEHICLE\n  InvalidMemberKindOf = AIRCRAFT STRUCTURE\n\
          BattlePlanChangeParalyzeTime = 2000\n  HoldTheLinePlanArmorDamageScalar = 0.9\n\
          SearchAndDestroyPlanSightRangeScalar = 1.2\n\
          StrategyCenterSearchAndDestroySightRangeScalar = 2.0\n\
          StrategyCenterHoldTheLineMaxHealthScalar = 2.0\n End\nEnd\n\
        Object Other\n KindOf = STRUCTURE\n CommandSet = OtherSet\n\
         Behavior = BattlePlanUpdate M1\n  SpecialPowerTemplate = ChangePlans\n\
          BombardmentPlanAnimationTime = 3000\n  HoldTheLinePlanAnimationTime = 4000\n\
          SearchAndDestroyPlanAnimationTime = 5000\n End\nEnd\n\
        Object Soldier\n KindOf = INFANTRY\nEnd\n\
        Object Tank\n KindOf = VEHICLE\nEnd\n\
        Object Jet\n KindOf = VEHICLE AIRCRAFT\nEnd\n";
    const SETS: &str = "\
        CommandSet CenterSet\n 1 = Command_Bombard\n 3 = Command_Hold\n 5 = Command_Search\n\
         6 = Command_Plain\nEnd\n\
        CommandSet OtherSet\n 1 = Command_Bombard\nEnd\n";
    const BUTTONS: &str = "\
        CommandButton Command_Bombard\n Command = SPECIAL_POWER\n SpecialPower = ChangePlans\n\
         Options = CHECK_LIKE OPTION_ONE\nEnd\n\
        CommandButton Command_Hold\n Command = SPECIAL_POWER\n SpecialPower = ChangePlans\n\
         Options = OPTION_TWO\nEnd\n\
        CommandButton Command_Search\n Command = SPECIAL_POWER\n SpecialPower = ChangePlans\n\
         Options = OPTION_THREE\nEnd\n\
        CommandButton Command_Plain\n Command = SPECIAL_POWER\n SpecialPower = ChangePlans\nEnd\n";
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[OBJECTS]));
    rules.sets.read(SETS.as_bytes()).unwrap();
    rules.buttons.read(BUTTONS.as_bytes()).unwrap();
    // Bombardment's damage of 120 % and Search and Destroy's range of 130 %.
    rules.game_data.plan_bonuses[BattlePlan::Bombardment.index()].damage = 1.2;
    rules.game_data.plan_bonuses[BattlePlan::SearchAndDestroy.index()].range = 1.3;
    let mut names = ImportNames::default();
    for object in ["Center", "Other", "Soldier", "Tank", "Jet"] {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    let mut names = names.into_production();
    let mut stores = Stores::default();
    let cx = ProductionCx {
        rules: &rules,
        names: &mut names,
        stores: &mut stores,
    };
    let import = ProductionImport::of(cx, &BTreeSet::new()).unwrap();
    let names = names.into_projectiles();
    import
        .plans
        .members(&names, &rules.names, &mut stores.additions);

    // The center's commands, a cast each plan, refused while it holds the plan or one under way.
    let center = TypeName::named("center");
    let casts = [
        "plan_bombardment_center",
        "plan_hold_the_line_center",
        "plan_search_and_destroy_center",
    ];
    assert_eq!(stores.additions.commands(&center), casts.map(declared));
    let table = |id: &str| Toml::write(&import.actions[&declared(id)].table());
    assert_eq!(
        table("plan_bombardment_center"),
        "name = \"action-plan-bombardment-center\"\ntargeting = \"none\"\n\
         when = \"all:!plan_bombardment:!plan_changing\"\n\n[[on_resolve]]\nto = \"source\"\n\n\
         [[on_resolve.first]]\nwhen = \"all:plan_hold_the_line\"\n\n\
         [[on_resolve.first.then]]\nto = \"source\"\n\n[on_resolve.first.then.purge]\n\
         tag = \"plan_active\"\n\n[[on_resolve.first.then]]\nto = \"source\"\n\n\
         [on_resolve.first.then.modifier]\nid = \"plan_paralysis\"\n\n\
         [[on_resolve.first.then]]\nto = \"source\"\n\n[on_resolve.first.then.modifier]\n\
         id = \"plan_hold_the_line_packing_for_bombardment\"\n\n[[on_resolve.first]]\n\
         when = \"all:plan_search_and_destroy\"\n\n[[on_resolve.first.then]]\nto = \"source\"\n\n\
         [on_resolve.first.then.purge]\ntag = \"plan_active\"\n\n[[on_resolve.first.then]]\n\
         to = \"source\"\n\n[on_resolve.first.then.modifier]\nid = \"plan_paralysis\"\n\n\
         [[on_resolve.first.then]]\nto = \"source\"\n\n[on_resolve.first.then.modifier]\n\
         id = \"plan_search_and_destroy_packing_for_bombardment\"\n\n[[on_resolve.first]]\n\n\
         [[on_resolve.first.then]]\nto = \"source\"\n\n[on_resolve.first.then.modifier]\n\
         id = \"plan_bombardment_unpacking\"\n"
    );
    assert!(table("plan_hold_the_line_center").contains("when = \"all:!plan_hold_the_line:"));
    // Each plan's start actions apply its modifier and its unpack at their carrier.
    assert_eq!(
        table("plan_search_and_destroy_unpacking"),
        "kind = \"start\"\ntargeting = \"all\"\n\n[[on_resolve]]\n\n[on_resolve.modifier]\n\
         id = \"plan_search_and_destroy_unpacking\"\n"
    );
    assert!(import.actions.contains_key(&declared("plan_hold_the_line")));

    // The chain: an unpack of the plan's time gives the plan; a pack of the held plan's time and
    // the wait gives the unpack; 3,000 ms is 90 frames, 3,000 ms again.
    let modifiers = &stores.modifiers;
    let number = |value: i64| Number::from(value);
    // A scalar adds its value less 1 in the game's `f32`, as `appendBonuses` adds a bonus: 1.2
    // less 1 is 0.20000005.
    let less_one = |factor: f32| {
        let value = game_float::to_num(factor - 1.0).unwrap();
        Number::Value(Scalar::Decimal(value))
    };
    let decimal = |text: &str| Number::Value(Scalar::Decimal(text.parse().unwrap()));
    assert_eq!(less_one(1.2), decimal("0.20000005"));
    assert_eq!(less_one(2.0), decimal("1"));
    let changing = ImportedModifier::tagged(&declared("plan_changing"));
    assert_eq!(
        modifiers.of("plan_bombardment_unpacking"),
        &ImportedModifier {
            duration_ms: Some(number(3000)),
            expire_action: Some(declared("plan_bombardment")),
            ..changing.clone()
        }
    );
    assert_eq!(
        modifiers.of("plan_search_and_destroy_packing_for_hold_the_line"),
        &ImportedModifier {
            duration_ms: Some(number(6000)),
            expire_action: Some(declared("plan_hold_the_line_unpacking")),
            ..changing
        }
    );
    // Each plan's modifier gives the center its tags and its own, and its player the members',
    // from one center however many hold it, as the player counts each plan once.
    let members = Some(FilterData::parse("allies:plan_member").unwrap());
    let plan = |name: &str| ImportedModifier {
        player: Some(declared(&format!("plan_{name}_members"))),
        tags: vec![declared(&format!("plan_{name}")), declared("plan_active")],
        ..ImportedModifier::default()
    };
    assert_eq!(modifiers.of("plan_bombardment"), &plan("bombardment"));
    let mut hold = plan("hold_the_line");
    let life = ImportedStat::Pct(less_one(2.0));
    hold.stats.insert(Stat::named("life").unwrap(), life);
    assert_eq!(modifiers.of("plan_hold_the_line"), &hold);
    let mut search = plan("search_and_destroy");
    let sight = Stat::named("sight_scale").unwrap();
    search.stats.insert(sight.clone(), less_one(2.0).into());
    search.tags.push(declared("detector"));
    assert_eq!(modifiers.of("plan_search_and_destroy"), &search);
    let given = |stat: &str, factor: f32| ImportedModifier {
        affects: members.clone(),
        held_sources: Some(HeldSources::One),
        ..ImportedModifier::adding([(Stat::named(stat).unwrap(), less_one(factor))])
    };
    assert_eq!(
        modifiers.of("plan_bombardment_members"),
        &given("plan_damage", 1.2)
    );
    assert_eq!(
        modifiers.of("plan_hold_the_line_members"),
        &given("damage_taken", 0.9)
    );
    let mut searching = given("plan_range", 1.3);
    searching.stats.insert(sight, less_one(1.2).into());
    assert_eq!(modifiers.of("plan_search_and_destroy_members"), &searching);
    // A change paralyzes the members for 2 s.
    assert_eq!(
        modifiers.of("plan_paralysis"),
        &ImportedModifier {
            duration_ms: Some(number(2000)),
            player: Some(declared("plan_paralyzed")),
            ..ImportedModifier::default()
        }
    );
    assert_eq!(
        modifiers.of("plan_paralyzed"),
        &ImportedModifier {
            affects: members,
            held_sources: Some(HeldSources::One),
            ..ImportedModifier::tagged(&declared("disabled"))
        }
    );

    // The soldier and the tank are members; the jet, an aircraft, and the centers are not.
    for (unit, member) in [
        ("soldier", true),
        ("tank", true),
        ("jet", false),
        ("center", false),
    ] {
        let added = stores.additions.get(&TypeName::named(unit));
        let tagged = added.is_some_and(|added| added.tags.contains(&declared("plan_member")));
        assert_eq!(tagged, member, "{unit}");
    }
    let dropped = stores.losses.dropped(|loss| match loss {
        ImportLoss::Button(dropped) => Some(dropped),
        _ => None,
    });
    assert_eq!(
        dropped,
        [
            ("Command_Plain", ButtonDropCause::NoPlan),
            ("Command_Bombard", ButtonDropCause::OtherPlan),
        ]
    );
}
