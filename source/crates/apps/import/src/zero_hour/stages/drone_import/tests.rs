use campfire_codec::Toml;

use super::*;
use crate::zero_hour::format::ini::object_ini::ObjectIni;
use crate::zero_hour::loss::import_loss::ImportLoss;
use crate::zero_hour::samples::declared;
use crate::zero_hour::stages::combat_import::CombatImport;
use crate::zero_hour::stages::production_import::ProductionImport;
use crate::zero_hour::stages::upgrade_import::{UpgradeImport, UpgradeSources};
use crate::zero_hour::stages::veterancy_import::VeterancyImport;
use crate::zero_hour::types::import_names::ImportNames;

/// The Humvee, which buys a Battle drone, a Scout drone and a pair; the drones; and the slaves
/// of no drone.
const OBJECTS: &str = "Object Humvee
 Behavior = ObjectCreationUpgrade M1
  UpgradeObject = OCL_Battle
  TriggeredBy = Upgrade_Battle
 End
 Behavior = ObjectCreationUpgrade M2
  UpgradeObject = OCL_Scout
  TriggeredBy = Upgrade_Scout
 End
 Behavior = ObjectCreationUpgrade M3
  UpgradeObject = OCL_Pair
  TriggeredBy = Upgrade_Pair
 End
End
Object Battle
 Behavior = SlavedUpdate M1
  GuardMaxRange = 35
  GuardWanderRange = 35
  AttackRange = 75
  AttackWanderRange = 10
  ScoutRange = 75
  ScoutWanderRange = 10
  RepairRatePerSecond = 10.0
  RepairWhenBelowHealth% = 60
  RepairMinReadyTime = 300
 End
 Behavior = UpgradeDie M2
  DeathTypes = ALL
  UpgradeToRemove = Upgrade_Battle M3
 End
End
Object Scout
 Behavior = SlavedUpdate M1
  GuardMaxRange = 20
  ScoutRange = 40
  ScoutWanderRange = 5
 End
 Behavior = UpgradeDie M2
  DeathTypes = NONE +CRUSHED +BURNED
  UpgradeToRemove = Upgrade_Scout
 End
 Behavior = UpgradeDie M3
  UpgradeToRemove = Upgrade_None
 End
 Behavior = UpgradeDie M4
  RequiredStatus = HIJACKED
  UpgradeToRemove = Upgrade_Scout
 End
 Behavior = UpgradeDie M5
  DeathTypes = NONE
  UpgradeToRemove = Upgrade_Scout
 End
End
Object Stinger
 Behavior = SlavedUpdate M1
 End
End
Object Stray
 Behavior = SlavedUpdate M1
  AttackRange = 10
 End
End
Object Wild
 Behavior = SlavedUpdate M1
  GuardMaxRange = 30
  AttackRange = 10
  AttackWanderRange = -1
 End
End
";

#[test]
fn an_upgrade_spawns_its_drone_which_follows_mends_and_frees_the_upgrade_as_it_dies() {
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[OBJECTS]));
    (rules.upgrades.read(
        b"Upgrade Upgrade_Battle\nEnd\nUpgrade Upgrade_Scout\nEnd\nUpgrade Upgrade_Pair\nEnd\n",
    ))
    .unwrap();
    (rules.creation_lists.read(
        b"ObjectCreationList OCL_Battle\n CreateObject\n  ObjectNames = Battle\n End\nEnd\n\
          ObjectCreationList OCL_Scout\n CreateObject\n  ObjectNames = Scout\n End\nEnd\n\
          ObjectCreationList OCL_Pair\n CreateObject\n  ObjectNames = Battle Scout\n End\nEnd\n",
    ))
    .unwrap();
    let mut names = ImportNames::default();
    for object in ["Humvee", "Stinger", "Stray", "Wild"] {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    // Production plans the drones the Humvee's upgrades make, which no command set makes.
    let mut names = names.into_production();
    DroneImport::plan(&rules, &mut names).unwrap();
    let names = names.into_projectiles();
    assert!(names.has(&TypeName::named("battle")));
    assert!(names.has(&TypeName::named("scout")));
    let (production, combat) = (ProductionImport::default(), CombatImport::default());
    let veterancy = VeterancyImport::default();
    let sources = UpgradeSources {
        rules: &rules,
        production: &production,
        combat: &combat,
        veterancy: &veterancy,
    };
    let mut stores = Stores::default();
    let upgrades = UpgradeImport::convert(sources, &names, &mut stores).unwrap();
    // Each upgrade's modifier, named after its drone, spawns it at the Humvee as it starts, tied
    // to die with it; the pair, of two objects, is no drone.
    let battle = declared("battle_launch");
    let scout = declared("scout_launch");
    assert_eq!(
        upgrades.starts.keys().collect::<Vec<_>>(),
        [&battle, &scout]
    );
    let spawn = |drone: &str| {
        format!(
            "kind = \"start\"\ntargeting = \"all\"\n\n[[on_resolve]]\n\n[on_resolve.spawn]\n\
             tethered = \"dies\"\nunit_type = \"{drone}\"\n"
        )
    };
    assert_eq!(
        Toml::write(&upgrades.starts[&battle].table()),
        spawn("battle")
    );
    assert_eq!(
        Toml::write(&upgrades.starts[&scout].table()),
        spawn("scout")
    );
    let entries = stores.additions.get(&TypeName::named("humvee")).unwrap();
    let modifiers: Vec<_> = (entries.upgrades.as_ref().unwrap().0.iter())
        .map(|entry| &entry.modifier)
        .collect();
    assert_eq!(modifiers, [&battle, &scout]);
    let drones = DroneImport::convert(&rules, &names, &mut stores).unwrap();
    // The Battle drone looks every 7 frames, ⌊7 · 100 / 3⌋ = 233 ms; guards 35 from its
    // Humvee, settled within 15; goes 75 toward its Humvee's target or goal, wandering 10; and
    // mends it at 10 life a second from 12 of its body, first while its life is below
    // (60 + 1) / 100 of its most.
    let distance = |meters| Distance::new(Num::int(meters)).unwrap();
    let reach = |range, wander| FollowReachData {
        range: distance(range),
        wander: distance(wander),
    };
    let added = |name| stores.additions.get(&TypeName::named(name)).unwrap();
    let battled = added("battle");
    assert_eq!(
        battled.follow,
        Some(FollowData {
            period_ms: 233,
            guard: FollowGuardData {
                range: distance(35),
                settle: distance(15),
            },
            attack: Some(reach(75, 10)),
            scout: Some(reach(75, 10)),
            mend: Some(FollowMendData {
                below: Share::billionths(610_000_000).unwrap(),
            }),
        })
    );
    assert_eq!(
        battled.repair,
        Some(RepairData {
            share: None,
            amount: Some(Num::int(10)),
            targets: vec![FilterData::parse("allies").unwrap()],
            reach: distance(12),
            idle: None,
        })
    );
    // The Scout drone guards 20 from its Humvee and scouts 40, wandering 5, and neither attacks
    // nor mends.
    let scouted = added("scout");
    assert_eq!(
        scouted.follow,
        Some(FollowData {
            period_ms: 233,
            guard: FollowGuardData {
                range: distance(20),
                settle: distance(15),
            },
            attack: None,
            scout: Some(reach(40, 5)),
            mend: None,
        })
    );
    assert_eq!(scouted.repair, None);
    // The Stinger's slave follows nothing, and neither does the stray's or the wild one's,
    // which drop.
    for name in ["stinger", "stray", "wild"] {
        assert_eq!(stores.additions.get(&TypeName::named(name)), None, "{name}");
    }
    // Each drone's death purges its upgrade from its maker: the Battle drone's of every death,
    // the Scout drone's of a crush and a burn; the Scout drone's other deaths drop.
    let ids = |name| added(name).deaths.clone();
    assert_eq!(ids("battle"), [declared("battle_release")]);
    assert_eq!(ids("scout"), [declared("scout_release")]);
    assert_eq!(
        drones.deaths.keys().collect::<Vec<_>>(),
        [&declared("battle_release"), &declared("scout_release")]
    );
    let release = |deaths: &str, upgrade: &str| {
        format!(
            "{deaths}kind = \"death\"\ntargeting = \"none\"\n\n[[on_resolve]]\nto = \"maker\"\n\n\
             [on_resolve.purge]\nmodifier = \"{upgrade}\"\n"
        )
    };
    assert_eq!(
        Toml::write(&drones.deaths[&declared("battle_release")]),
        release("", "upgrade_battle")
    );
    assert_eq!(
        Toml::write(&drones.deaths[&declared("scout_release")]),
        release("deaths = [\"crushed\", \"burned\"]\n", "upgrade_scout")
    );
    let nothing = ImportedModifier::default();
    let given: Vec<_> = stores.modifiers.iter().collect();
    let started = |id: &DeclaredName| ImportedModifier {
        start_action: Some(id.clone()),
        ..ImportedModifier::default()
    };
    assert_eq!(
        given,
        [
            (&battle, &started(&battle)),
            (&scout, &started(&scout)),
            (&declared("upgrade_battle"), &nothing),
            (&declared("upgrade_scout"), &nothing),
        ]
    );
    let slave = |object: &str, cause| ImportLoss::Slave(Dropped::of(object, cause));
    assert_eq!(
        stores.losses.finish(),
        [
            ImportLoss::UpgradeModule {
                object: "Humvee".to_owned(),
                class: "ObjectCreationUpgrade".to_owned(),
                cause: UpgradeDropCause::Effect,
            },
            slave("Scout", SlaveDropCause::NoUpgrade),
            slave("Scout", SlaveDropCause::Filtered),
            slave("Scout", SlaveDropCause::NoDeath),
            slave("Stray", SlaveDropCause::NoGuard),
            slave("Wild", SlaveDropCause::BadNumber),
        ]
    );
}

#[test]
fn a_mend_holds_below_one_percent_past_its_whole_percentage() {
    // At or below p % of its most, truncated, is below (p + 1) %: none at −1 and below, the
    // whole at 99 and above.
    let below = |percent| DroneImport::below(percent).parts();
    assert_eq!(below(-5), 0);
    assert_eq!(below(-1), 0);
    assert_eq!(below(0), 10_000_000);
    assert_eq!(below(60), 610_000_000);
    assert_eq!(below(99), 1_000_000_000);
    assert_eq!(below(150), 1_000_000_000);
}
