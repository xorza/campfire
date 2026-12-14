use campfire_codec::Toml;
use campfire_interaction::UseData;
use campfire_progression::{Thresholds, TrackData};

use super::*;
use crate::zero_hour::format::ini::object_ini::ObjectIni;
use crate::zero_hour::loss::import_loss::ImportLoss;
use crate::zero_hour::types::additions::Additions;
use crate::zero_hour::types::import_names::ImportNames;

/// A salvager whose deaths name a template of each kind, a unit a crate gives, a crate of each
/// module and each loss, and a pilot, the vehicles it enters or not and the pilots dropped.
const OBJECTS: &str = "Object Technical
  KindOf = VEHICLE SALVAGER WEAPON_SALVAGER
  Behavior = CreateCrateDie ModuleTag_01
    CrateData = SalvageCrateData
    CrateData = Tank
    CrateData = NoSuch
    CrateData = Elite
    CrateData = SalvageCrateData
    CrateData = Promotion
  End
  Behavior = CreateCrateDie ModuleTag_02
    CrateData = Elite
    DeathTypes = ALL -CRUSHED
  End
End
Object Crusader
  KindOf = VEHICLE
  IsTrainable = Yes
End
Object Dozer
  KindOf = VEHICLE DOZER
  IsTrainable = Yes
End
Object Jet
  KindOf = VEHICLE AIRCRAFT
  IsTrainable = Yes
End
Object Pilot
  KindOf = INFANTRY
  IsTrainable = Yes
  Behavior = VeterancyCrateCollide M
    RequiredKindOf = VEHICLE
    ForbiddenKindOf = DOZER
    EffectRange = 0
    AddsOwnerVeterancy = Yes
    IsPilot = Yes
  End
End
Object OddPilot
  Behavior = VeterancyCrateCollide M
    EffectRange = 10
    AddsOwnerVeterancy = Yes
    IsPilot = Yes
  End
End
Object Wingman
  Behavior = VeterancyCrateCollide M
    RequiredKindOf = VEHICLE
    AddsOwnerVeterancy = Yes
    IsPilot = Yes
  End
End
Object Owner
  Behavior = VeterancyCrateCollide M
    AddsOwnerVeterancy = Yes
  End
End
";

/// `Crate.ini`'s templates and crates.
const CRATES: &str = "CrateData SalvageCrateData
  CreationChance = 1.0
  KilledByType = SALVAGER
  KillerScience = SCIENCE_GLA
  CrateObject = SalvageCrate 1.0
End
CrateData Tank
  CreationChance = .75
  CrateObject = Money 1.0
End
CrateData Elite
  CreationChance = 1.0
  VeterancyLevel = ELITE
  CrateObject = Money 1.0
  OwnedByMaker = Yes
End
CrateData Promotion
  CreationChance = 1.0
  CrateObject = LevelHere 1.0
End
Object SalvageCrate
  Behavior = SalvageCrateCollide ModuleTag_02
    ForbiddenKindOf = PROJECTILE
    PickupScience = SCIENCE_GLA
    WeaponChance = 100%
    LevelChance = 25%
    MinMoney = 25
    MaxMoney = 75
  End
  Behavior = DeletionUpdate ModuleTag_03
    MinLifetime = 30000
    MaxLifetime = 35000
  End
  Geometry = BOX
  GeometryMajorRadius = 12.0
  GeometryMinorRadius = 12.0
End
Object Money
  Behavior = MoneyCrateCollide M
    ForbiddenKindOf = PROJECTILE
    MoneyProvided = 1000
    UpgradedBoost = UpgradeType:Upgrade_AmericaSupplyLines Boost:25
    BuildingPickup = Yes
  End
  GeometryMajorRadius = 4.0
End
Object Level
  Behavior = VeterancyCrateCollide M
    EffectRange = 100
  End
End
Object LevelHere
  Behavior = VeterancyCrateCollide M
  End
  GeometryMajorRadius = 4.0
End
Object Units
  Behavior = UnitCrateCollide M
    RequiredKindOf = INFANTRY
    UnitCount = 2
    UnitName = Crusader
  End
  GeometryMajorRadius = 4.0
End
Object Ghost
  Behavior = UnitCrateCollide M
    UnitCount = 1
    UnitName = Nobody
  End
End
Object Owners
  Behavior = MoneyCrateCollide M
    ForbidOwnerPlayer = Yes
  End
End
Object Odd
  Behavior = MoneyCrateCollide M
    RequiredKindOf = CRATE
  End
End
Object Twice
  Behavior = MoneyCrateCollide M
  End
  Behavior = MoneyCrateCollide N
  End
End
";

/// The crates of `OBJECTS` and `CRATES` converted, the technical, the vehicles and the pilot typed
/// before,
/// of a veterancy track `track`: what the stage gives, and what it gives the stores.
fn converted(track: Option<&str>) -> (CrateImport, Stores) {
    let rules = ZeroHourRules::of_objects(ObjectIni::of(&[OBJECTS, CRATES]));
    let mut names = ImportNames::default();
    for name in ["Technical", "Crusader", "Dozer", "Jet", "Pilot"] {
        names
            .unit_type(rules.objects.named(name).unwrap(), &rules)
            .unwrap();
    }
    let mut names = names.into_production();
    let mut stores = Stores::default();
    // The death action of the technical's death weapon, which combat gave it first.
    let technical = stores.additions.type_mut(&TypeName::named("technical"));
    technical
        .deaths
        .push(DeclaredName::new("technical_death_1").unwrap());
    let plan = CrateImport::plan(&rules, &mut names, &mut stores.losses).unwrap();
    let names = names.into_projectiles();
    let levels = Thresholds::new([Num::int(100)]).unwrap();
    let veterancy = VeterancyImport {
        track: track.map(|track| {
            (
                DeclaredName::new(track).unwrap(),
                TrackData::new(levels, true),
            )
        }),
        ..VeterancyImport::default()
    };
    let crates = plan
        .convert(&rules, &names, &veterancy, &mut stores)
        .unwrap();
    (crates, stores)
}

#[test]
fn a_crate_object_is_a_pickup_and_a_crate_template_a_death_action() {
    let (crates, stores) = converted(Some("veterancy"));
    let Stores {
        additions,
        modifiers,
        losses,
    } = stores;
    let table = |name: &str| Toml::write(&crates.actions[&DeclaredName::new(name).unwrap()]);
    // The salvage template: a death, killed by an enemy salvager of the GLA's science, spawns the
    // salvage crate on the neutral team, of a life of 30,000 to 35,000 ms, 900 to 1,050 frames.
    let on_source = "[[on_resolve]]\nto = \"source\"\n\n";
    assert_eq!(
        table("crate_salvagecratedata"),
        format!(
            "kind = \"death\"\ntargeting = \"enemies:salvager:science_gla\"\n\n{on_source}\
             [on_resolve.spawn]\nduration_ms = 30000\nduration_ms_max = 35000\n\
             team = \"neutral\"\nunit_type = \"salvagecrate\"\n"
        )
    );
    // The elite template, of any enemy killer, tests its unit's elite tag, and spawns the money
    // crate, of no end, on the dead unit's own team.
    assert_eq!(
        table("crate_elite"),
        format!(
            "kind = \"death\"\ntargeting = \"enemies\"\nwhen = \"all:set_elite\"\n\n\
             {on_source}[on_resolve.spawn]\nunit_type = \"money\"\n"
        )
    );
    // The salvage crate's one `first`: the armor's two rises of no draw, the weapon's of its
    // chance of 100 %, none, the level's of 25 %, then money from 25 to 75.
    let then = "[[on_resolve.first.then]]\nto = \"source\"\n\n";
    let rises = |salvager: &str| {
        format!(
            "[[on_resolve.first]]\nwhen = \"all:{salvager}:set_crate_upgrade_one\"\n\n\
             {then}[on_resolve.first.then.purge]\ntag = \"set_crate_upgrade_one\"\n\n\
             {then}[on_resolve.first.then.modifier]\nid = \"crate_upgrade_two\"\n\n\
             [[on_resolve.first]]\n\
             when = \"all:{salvager}:!set_crate_upgrade_one:!set_crate_upgrade_two\"\n\n\
             {then}[on_resolve.first.then.modifier]\nid = \"crate_upgrade_one\"\n\n"
        )
    };
    let level = format!(
        "[[on_resolve.first]]\nchance = \"0.25\"\nwhen = \"all:trainable:!set_hero\"\n\n\
         {then}[on_resolve.first.then.xp]\nlevels = 1\ntrack = \"veterancy\"\n\n"
    );
    let money = format!(
        "[[on_resolve.first]]\n\n{then}[on_resolve.first.then.resource]\namount = 25\n\
         amount_max = 75\nname = \"money\"\n"
    );
    let pickup_head = format!("kind = \"pickup\"\ntargeting = \"all\"\n\n{on_source}");
    let salvage = |level: &str| {
        format!(
            "{pickup_head}{}{}{level}{money}",
            rises("armor_salvager"),
            rises("weapon_salvager")
        )
    };
    assert_eq!(table("pickup_salvagecrate"), salvage(&level));
    // The money crate pays its 1,000 without its boost; the level crate here gives one level; the
    // unit crate spawns its 2 crusaders at its taker, on its taker's team.
    assert_eq!(
        table("pickup_money"),
        format!("{pickup_head}[on_resolve.resource]\namount = 1000\nname = \"money\"\n")
    );
    assert_eq!(
        table("pickup_levelhere"),
        format!("{pickup_head}[on_resolve.xp]\nlevels = 1\ntrack = \"veterancy\"\n")
    );
    let spawn = "[on_resolve.spawn]\nunit_type = \"crusader\"\n";
    assert_eq!(
        table("pickup_units"),
        format!("{pickup_head}{spawn}\n{on_source}{spawn}")
    );
    // The promotion template spawns the level crate, of no end, on the neutral team.
    assert_eq!(
        table("crate_promotion"),
        format!(
            "kind = \"death\"\ntargeting = \"enemies\"\n\n{on_source}[on_resolve.spawn]\n\
             team = \"neutral\"\nunit_type = \"levelhere\"\n"
        )
    );
    // The pilots' use: a pilot within touch of a vehicle neither unmanned nor heroic gives it a
    // level for each of its own, by its level's tag, and goes.
    let cases = [("veteran", 1), ("elite", 2), ("hero", 3)].map(|(level, levels)| {
        format!(
            "[[on_resolve.first]]\nwhen = \"all:set_{level}\"\n\n\
             [[on_resolve.first.then]]\n\n[on_resolve.first.then.xp]\nlevels = {levels}\n\
             track = \"veterancy\"\n\n"
        )
    });
    assert_eq!(
        table("pilot"),
        format!(
            "kind = \"use\"\nrange = \"10\"\ntargeting = \"all:!unmanned:!set_hero\"\n\n\
             {on_source}{}{on_source}[on_resolve.remove]\n",
            cases.concat()
        )
    );
    assert_eq!(crates.actions.len(), 8);
    // Each pickup: the salvage crate's of a salvager of the science, no structure, within its
    // major radius; the money crate's of any unit, a structure among them; the level crate's of
    // a trainable unit below heroic; the unit crate's of infantry.
    let pickup = |name: &str| {
        let added = additions.get(&TypeName::named(name)).unwrap();
        let pickup = added.pickup.as_ref().unwrap();
        let takers = Toml::write(&BTreeMap::from([("takers", &pickup.takers)]));
        (
            pickup.action.as_str().to_owned(),
            takers,
            pickup.radius.get(),
        )
    };
    assert_eq!(
        pickup("salvagecrate"),
        (
            "pickup_salvagecrate".to_owned(),
            "takers = \"all:!structure:!parachute:science_gla:salvager\"\n".to_owned(),
            Num::int(12)
        )
    );
    assert_eq!(
        pickup("money"),
        (
            "pickup_money".to_owned(),
            "takers = \"all:!parachute\"\n".to_owned(),
            Num::int(4)
        )
    );
    assert_eq!(
        pickup("levelhere").1,
        "takers = \"all:!structure:!parachute:trainable:!set_hero\"\n"
    );
    assert_eq!(
        pickup("units").1,
        "takers = \"all:infantry:!structure:!parachute\"\n"
    );
    // The pilot holds the tag `pilot`; of the trainable vehicles, the crusader alone takes the
    // pilots' use of its allies' pilots, as the dozer is forbidden and the jet flies; the
    // technical gains no level.
    let added = |name: &str| additions.get(&TypeName::named(name));
    let piloted = UseData {
        action: DeclaredName::new("pilot").unwrap(),
        users: FilterData {
            relations: RelationSet::Allies,
            tags: vec![FilterTag {
                name: DeclaredName::new("pilot").unwrap(),
                negated: false,
            }],
        },
        open: Some(TagFilterData::new(["unmanned", "set_hero"].map(|name| {
            FilterTag {
                name: DeclaredName::new(name).unwrap(),
                negated: true,
            }
        }))),
    };
    assert_eq!(added("crusader").unwrap().uses.0, [piloted]);
    for unentered in ["dozer", "jet", "technical", "pilot"] {
        let uses = added(unentered).map_or(&[][..], |added| added.uses.0.as_slice());
        assert_eq!(uses, [], "{unentered}");
    }
    assert_eq!(
        added("pilot").unwrap().tags,
        [DeclaredName::new("pilot").unwrap()]
    );
    // The technical drops the salvage crate, the elite's money crate and the promotion's level
    // crate, each once, after its death weapon's death action.
    let deaths = |additions: &Additions| {
        let deaths = &additions.get(&TypeName::named("technical")).unwrap().deaths;
        deaths
            .iter()
            .map(|death| death.as_str().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        deaths(&additions),
        [
            "technical_death_1",
            "crate_salvagecratedata",
            "crate_elite",
            "crate_promotion"
        ]
    );
    // The salvage's levels give their tags; the GLA's science is the one the crates test.
    assert_eq!(
        modifiers.of("crate_upgrade_one").tags,
        [DeclaredName::new("set_crate_upgrade_one").unwrap()]
    );
    assert_eq!(
        modifiers.of("crate_upgrade_two").tags,
        [DeclaredName::new("set_crate_upgrade_two").unwrap()]
    );
    assert_eq!(crates.sciences, BTreeSet::from(["SCIENCE_GLA".to_owned()]));
    // What it drops, each with its cause, in the order of the work.
    let dropped = losses.dropped(|loss| match loss {
        ImportLoss::Crate(dropped) => Some(dropped),
        _ => None,
    });
    assert_eq!(dropped.len(), losses.losses().len());
    assert_eq!(
        dropped,
        [
            ("Ghost", CrateDropCause::NoUnit),
            ("Level", CrateDropCause::Range),
            ("Money", CrateDropCause::Boost),
            ("Odd", CrateDropCause::Kinds),
            ("OddPilot", CrateDropCause::Pilot),
            ("Owner", CrateDropCause::Owner),
            ("Owners", CrateDropCause::Takers),
            ("Twice", CrateDropCause::Collides),
            ("Wingman", CrateDropCause::Pilot),
            ("Technical", CrateDropCause::Drawn),
            ("Technical", CrateDropCause::NoTemplate),
            ("Technical", CrateDropCause::Filtered),
        ]
    );
    // Of no track, the level crate goes, with the template that drops it, the salvage crate
    // keeps every case but the level's, and the pilots go.
    let (crates, stores) = converted(None);
    let untracked = &crates.actions[&DeclaredName::new("pickup_salvagecrate").unwrap()];
    assert_eq!(Toml::write(untracked), salvage(""));
    assert!(
        !crates
            .actions
            .contains_key(&DeclaredName::new("pickup_levelhere").unwrap())
    );
    let no_track = stores.losses.dropped(|loss| match loss {
        ImportLoss::Crate(dropped) => Some(dropped),
        _ => None,
    });
    let no_track: Vec<_> = no_track
        .into_iter()
        .filter(|(_, cause)| [CrateDropCause::NoTrack, CrateDropCause::NoCrate].contains(cause))
        .collect();
    assert_eq!(
        no_track,
        [
            ("LevelHere", CrateDropCause::NoTrack),
            ("SalvageCrate", CrateDropCause::NoTrack),
            ("Pilot", CrateDropCause::NoTrack),
            ("Wingman", CrateDropCause::NoTrack),
            ("Technical", CrateDropCause::NoCrate),
        ]
    );
    assert_eq!(
        deaths(&stores.additions),
        ["technical_death_1", "crate_salvagecratedata", "crate_elite"]
    );
}
