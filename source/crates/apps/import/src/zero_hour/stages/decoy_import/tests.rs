use std::collections::BTreeMap;

use campfire_math::{Num, Rounding};

use super::*;
use crate::zero_hour::format::ini::object_ini::ObjectIni;
use crate::zero_hour::loss::import_loss::ImportLoss;
use crate::zero_hour::samples::declared;
use crate::zero_hour::types::import_names::ImportNames;

/// A jet whose countermeasures throw flares of 3 s, 4 a volley, 5 volleys 1 s apart, the first
/// 100 ms after a missile it drew, which turns 200 ms after its launch, at 30%; a helicopter of
/// another flare, 2 a volley, 3 volleys, which reloads 4 s after its last; and a module of each
/// value the import drops.
const DECOYS: &str = "Object Flare
  KindOf = PROJECTILE
  Behavior = LifetimeUpdate M1
    MinLifetime = 3000
    MaxLifetime = 3000
  End
End
Object Spark
  Behavior = LifetimeUpdate M1
    MinLifetime = 1000
    MaxLifetime = 1000
  End
End
Object Ember
  Behavior = LifetimeUpdate M1
    MinLifetime = 1000
    MaxLifetime = 2000
  End
End
Object Jet
  Behavior = CountermeasuresBehavior M1
    TriggeredBy = Upgrade_Flares
    FlareTemplateName = Flare
    VolleySize = 4
    VolleyArcAngle = 90.0
    DelayBetweenVolleys = 1000
    NumberOfVolleys = 5
    ReloadTime = 0
    EvasionRate = 30%
    ReactionLaunchLatency = 100
    MissileDecoyDelay = 200
  End
End
Object Heli
  Behavior = CountermeasuresBehavior M1
    TriggeredBy = Upgrade_Flares
    FlareTemplateName = Spark
    VolleySize = 2
    DelayBetweenVolleys = 1000
    NumberOfVolleys = 3
    ReloadTime = 4000
    EvasionRate = 30%
  End
End
Object Unflared
  Behavior = CountermeasuresBehavior M1
    TriggeredBy = Upgrade_Flares
    VolleySize = 2
    DelayBetweenVolleys = 1000
    NumberOfVolleys = 3
  End
End
Object Lasting
  Behavior = CountermeasuresBehavior M1
    TriggeredBy = Upgrade_Flares
    FlareTemplateName = Ember
    VolleySize = 2
    DelayBetweenVolleys = 1000
    NumberOfVolleys = 3
  End
End
Object Untriggered
  Behavior = CountermeasuresBehavior M1
    FlareTemplateName = Flare
    VolleySize = 2
    DelayBetweenVolleys = 1000
    NumberOfVolleys = 3
  End
End
Object Unknown
  Behavior = CountermeasuresBehavior M1
    TriggeredBy = Upgrade_Missing
    FlareTemplateName = Flare
    VolleySize = 2
    DelayBetweenVolleys = 1000
    NumberOfVolleys = 3
  End
End
Object Empty
  Behavior = CountermeasuresBehavior M1
    TriggeredBy = Upgrade_Flares
    FlareTemplateName = Flare
    DelayBetweenVolleys = 1000
    NumberOfVolleys = 3
  End
End
Object Constant
  Behavior = CountermeasuresBehavior M1
    TriggeredBy = Upgrade_Flares
    FlareTemplateName = Flare
    VolleySize = 2
    NumberOfVolleys = 3
  End
End
Object Sure
  Behavior = CountermeasuresBehavior M1
    TriggeredBy = Upgrade_Flares
    FlareTemplateName = Flare
    VolleySize = 2
    DelayBetweenVolleys = 1000
    NumberOfVolleys = 3
    EvasionRate = 120%
  End
End
";

/// The decoys the import of `DECOYS` gave each type, the types it made, and what it dropped.
#[derive(Debug)]
struct Decoys {
    added: BTreeMap<TypeName, DecoysData>,
    types: Vec<TypeName>,
    losses: Vec<ImportLoss>,
}

fn decoys() -> Decoys {
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[DECOYS]));
    rules
        .upgrades
        .read(b"Upgrade Upgrade_Flares\nEnd\n")
        .unwrap();
    let mut names = ImportNames::default();
    let objects = [
        "Jet",
        "Heli",
        "Unflared",
        "Lasting",
        "Untriggered",
        "Unknown",
        "Empty",
        "Constant",
        "Sure",
    ];
    for object in objects {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    let mut names = names.into_production().into_projectiles();
    let mut stores = Stores::default();
    DecoyImport::convert(&rules, &mut names, &mut stores).unwrap();
    let added = (stores.additions.iter())
        .filter_map(|(name, added)| Some((name.clone(), added.decoys.clone()?)))
        .collect();
    let types = names.types().map(|named| named.name.clone()).collect();
    Decoys {
        added,
        types,
        losses: stores.losses.finish(),
    }
}

#[test]
fn countermeasures_throw_their_flares_type_drawing_small_missiles_while_upgraded_in_the_air() {
    let Decoys {
        added,
        types,
        losses,
    } = decoys();
    let name = |name: &str| TypeName::named(&name.to_ascii_lowercase());
    let tagged = |tag: &str| DecoyImport::tagged(declared(tag));
    // Each time is its frames' at 30 a second: 3000 ms is 90 frames, 3000 ms; 100 ms is 3
    // frames, 100 ms; 200 ms is 6, 200 ms. 30% is 0.3 in an `f32`, 0x3E99999A, 10066330 × 2⁻²⁵,
    // 5033165 × 2⁻²⁴.
    let chance = Num::int(5_033_165)
        .checked_div_int(1 << 24, Rounding::NearestEven)
        .unwrap();
    let jet = DecoysData {
        unit: declared("flare"),
        life_ms: 3000,
        volley: NonZeroU8::new(4).unwrap(),
        volleys: NonZeroU8::new(5).unwrap(),
        every_ms: 1000,
        latency_ms: 100,
        reload_ms: None,
        chance,
        delay_ms: 200,
        fools: tagged("small_missile"),
        when: Some(tagged("upgrade_flares_decoys")),
        throw_when: Some(tagged("air_target")),
    };
    // The helicopter throws its own flare, and reloads 4000 ms, 120 frames, after its last.
    let heli = DecoysData {
        unit: declared("spark"),
        life_ms: 1000,
        volley: NonZeroU8::new(2).unwrap(),
        volleys: NonZeroU8::new(3).unwrap(),
        latency_ms: 0,
        reload_ms: NonZeroU32::new(4000),
        delay_ms: 0,
        ..jet.clone()
    };
    let expected = BTreeMap::from([(name("Jet"), jet), (name("Heli"), heli)]);
    assert_eq!(added, expected);
    // Each flare a module keeps joins the types; one of a module dropped does not.
    for flare in ["Flare", "Spark"] {
        assert!(types.contains(&name(flare)), "{flare}");
    }
    assert!(!types.contains(&name("Ember")));
    let dropped: Vec<(String, DecoyDropCause)> = losses
        .into_iter()
        .map(|loss| match loss {
            ImportLoss::Decoys(dropped) => (dropped.name, dropped.cause),
            other => panic!("{other}"),
        })
        .collect();
    // By the order of the types' names.
    let expected = [
        ("Constant", DecoyDropCause::BadNumber),
        ("Empty", DecoyDropCause::BadNumber),
        ("Lasting", DecoyDropCause::FlareLife),
        ("Sure", DecoyDropCause::BadNumber),
        ("Unflared", DecoyDropCause::NoFlare),
        ("Unknown", DecoyDropCause::Trigger),
        ("Untriggered", DecoyDropCause::Trigger),
    ]
    .map(|(name, cause)| (name.to_owned(), cause));
    assert_eq!(dropped, expected);
}
