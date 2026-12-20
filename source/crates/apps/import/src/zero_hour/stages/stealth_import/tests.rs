use std::collections::BTreeMap;

use campfire_math::Num;
use campfire_values::{AnyOf, FilterTag, TagFilterData};

use super::*;
use crate::zero_hour::format::ini::object_ini::ObjectIni;
use crate::zero_hour::loss::import_loss::ImportLoss;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::rules::type_name::TypeName;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::samples::declared;
use crate::zero_hour::types::additions::TypeAdditions;
use crate::zero_hour::types::import_names::ImportNames;

/// A hero hidden 2.5 s after its last shot of either slot; a scout that moves past 3 a second; a
/// rebel that hides once camouflaged, but while it attacks or casts; an outpost hidden but while it
/// moves or its riders attack, which detects within 300; a jet that detects within its sight; and
/// a module of each field the import drops.
const STEALTHS: &str = "Object Hero
  Behavior = StealthUpdate M1
    StealthDelay = 2500
    StealthForbiddenConditions = FIRING_PRIMARY FIRING_SECONDARY
    OrderIdleEnemiesToAttackMeUponReveal = Yes
  End
End
Object Scout
  Behavior = StealthUpdate M1
    StealthDelay = 2000
    StealthForbiddenConditions = MOVING
    MoveThresholdSpeed = 3
  End
End
Object Rebel
  Behavior = StealthUpdate M1
    StealthDelay = 2500
    StealthForbiddenConditions = ATTACKING USING_ABILITY
    InnateStealth = No
  End
End
Object Outpost
  Behavior = StealthUpdate M1
    StealthDelay = 33
    StealthForbiddenConditions = MOVING RIDERS_ATTACKING
  End
  Behavior = StealthDetectorUpdate M2
    DetectionRate = 900
    DetectionRange = 300
  End
End
Object Jet
  Behavior = StealthDetectorUpdate M1
    DetectionRate = 500
    CanDetectWhileGarrisoned = No
    CanDetectWhileContained = No
  End
End
Object Truck
  Behavior = StealthUpdate M1
    StealthDelay = 2500
    DisguisesAsTeam = Yes
  End
End
Object Market
  Behavior = StealthUpdate M1
    StealthDelay = 2500
    StealthForbiddenConditions = ATTACKING NO_BLACK_MARKET
  End
End
Object Bike
  Behavior = StealthUpdate M1
    UseRiderStealth = Yes
  End
End
Object Watcher
  Behavior = StealthUpdate M1
    StealthDelay = 2500
    RequiredStatus = IS_FIRING_WEAPON
  End
End
Object Dozer
  Behavior = StealthDetectorUpdate M1
    ExtraRequiredKindOf = MINE
  End
End
Object Sapper
  Behavior = StealthDetectorUpdate M1
    ExtraRequiredKindOf = MINE INFANTRY
  End
End
Object Sentry
  Behavior = StealthDetectorUpdate M1
    ExtraForbiddenKindOf = MINE
  End
End
Object Center
  Behavior = StealthDetectorUpdate M1
    DetectionRange = 200
    InitiallyDisabled = Yes
  End
End
Object Cannon
  Behavior = StealthDetectorUpdate M1
    DetectionRange = 200
    CanDetectWhileContained = Yes
  End
End
";

/// What the import of `STEALTHS` gave each type, and what it dropped.
#[derive(Debug)]
struct Stealths {
    added: BTreeMap<TypeName, TypeAdditions>,
    losses: Vec<ImportLoss>,
}

fn stealths() -> Stealths {
    let rules = ZeroHourRules::of_objects(ObjectIni::of(&[STEALTHS]));
    let mut names = ImportNames::default();
    let objects = [
        "Hero", "Scout", "Rebel", "Outpost", "Jet", "Truck", "Market", "Bike", "Watcher", "Dozer",
        "Sapper", "Sentry", "Center", "Cannon",
    ];
    for object in objects {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    let names = names.into_production().into_projectiles();
    let mut stores = Stores::default();
    StealthImport::convert(&rules.names, &names, &mut stores);
    let added = (stores.additions.iter())
        .map(|(name, added)| (name.clone(), added.clone()))
        .collect();
    Stealths {
        added,
        losses: stores.losses.finish(),
    }
}

#[test]
fn a_stealth_takes_its_delay_breaks_and_speed_and_a_detector_its_tag_and_range() {
    let Stealths { added, losses } = stealths();
    let of = |name: &str| {
        let name = ImportName::latin(name).declared().unwrap();
        added.get(&name).cloned().unwrap_or_default()
    };
    let stealth = |delay_ms, breaks: &[StealthBreak], speed_max, requires| StealthData {
        delay_ms,
        breaks: breaks.to_vec(),
        speed_max,
        requires,
        rider: false,
    };
    // 2500 ms is 75 frames, 75 × 100 / 3 = 2500 ms; 33 ms rounds up to one frame, 33 ms. Each
    // slot's shot is the one break `fire`, listed once.
    // A script may bar each stealth.
    let let_hide = FilterTag {
        name: declared("script_unstealthed"),
        negated: true,
    };
    let all = AnyOf::new(vec![TagFilterData::new([let_hide.clone()])]).unwrap();
    assert_eq!(
        of("Hero").stealth,
        Some(stealth(2500, &[StealthBreak::Fire], None, all.clone()))
    );
    let three = Speed::new(Num::int(3));
    assert_eq!(
        of("Scout").stealth,
        Some(stealth(2000, &[StealthBreak::Move], three, all.clone()))
    );
    // A stealth that is not innate hides by its upgrade's tag or a power's grant's.
    let tag = |name: &str| {
        let held = FilterTag {
            name: declared(name),
            negated: false,
        };
        TagFilterData::new([held, let_hide.clone()])
    };
    let camouflaged = AnyOf::new(vec![tag("can_stealth"), tag("stealth_granted")]).unwrap();
    let rebel = stealth(
        2500,
        &[StealthBreak::Attack, StealthBreak::Cast],
        None,
        camouflaged,
    );
    assert_eq!(of("Rebel").stealth, Some(rebel));
    // The bike takes its rider's rules while one rides, and its own, the defaults, while none
    // does: innate, of no break, and of a delay of `UINT_MAX` frames that wraps to none.
    let bike = StealthData {
        rider: true,
        ..stealth(0, &[], None, all.clone())
    };
    assert_eq!(of("Bike").stealth, Some(bike));
    let outpost = stealth(33, &[StealthBreak::Move, StealthBreak::Riders], None, all);
    assert_eq!(of("Outpost").stealth, Some(outpost));
    // The outpost detects within 300, the jet within its sight; neither stealth holds a tag.
    let detector = vec![declared("detector")];
    assert_eq!(of("Outpost").tags, detector);
    assert_eq!(of("Outpost").detect_range, Distance::new(Num::int(300)));
    assert_eq!(of("Jet").tags, detector);
    assert_eq!(of("Jet").detect_range, None);
    assert!(of("Hero").tags.is_empty());
    // The center's starts off: its range, but no tag, which a battle plan gives.
    assert!(of("Center").tags.is_empty());
    assert_eq!(of("Center").detect_range, Distance::new(Num::int(200)));
    // The dozer detects mines alone, within its sight.
    assert_eq!(of("Dozer").tags, detector);
    assert_eq!(of("Dozer").detects, Some(declared("mine")));
    assert_eq!(of("Outpost").detects, None);
    // A disguise's stealth hides nothing and drops nothing; each module of a field the import
    // does not convert drops whole, by its object's name.
    for name in ["Truck", "Market", "Watcher", "Sapper", "Sentry", "Cannon"] {
        assert_eq!(of(name), TypeAdditions::default(), "{name}");
    }
    let mut dropped: Vec<(String, StealthDropCause)> = losses
        .into_iter()
        .map(|loss| match loss {
            ImportLoss::Stealth(dropped) => (dropped.name, dropped.cause),
            other => panic!("{other}"),
        })
        .collect();
    dropped.sort();
    let expected = [
        ("Cannon", StealthDropCause::Contained),
        ("Market", StealthDropCause::BlackMarket),
        ("Sapper", StealthDropCause::Kinds),
        ("Sentry", StealthDropCause::Kinds),
        ("Watcher", StealthDropCause::Status),
    ]
    .map(|(name, cause)| (name.to_owned(), cause));
    assert_eq!(dropped, expected);
}
