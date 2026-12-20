use std::collections::BTreeMap;

use campfire_math::Num;

use super::*;
use crate::zero_hour::format::ini::object_ini::ObjectIni;
use crate::zero_hour::loss::import_loss::ImportLoss;
use crate::zero_hour::modifiers::mode_modifiers::ModeModifiers;
use crate::zero_hour::samples::declared;
use crate::zero_hour::types::import_names::ImportNames;

/// A Red Guard and a Tank Hunter that count the infantry within 30, 5 of them, a Mini-Gunner
/// alike but of a rub-off of 100 and no Nationalism, a Battlemaster that counts its own type
/// within 75, its enemies too, a Loner of a horde of one, and a Ghost of a kind the import does
/// not read.
const HORDES: &str = "Object RedGuard
  KindOf = INFANTRY
  Behavior = HordeUpdate ModuleTag_01
    RubOffRadius = 60
    Radius = 30
    KindOf = INFANTRY
    AlliesOnly = Yes
    ExactMatch = No
    Count = 5
    Action = HORDE
  End
End
Object TankHunter
  KindOf = INFANTRY
  Behavior = HordeUpdate ModuleTag_01
    RubOffRadius = 60
    Radius = 30
    KindOf = INFANTRY
    Count = 5
  End
End
Object MiniGunner
  KindOf = INFANTRY
  Behavior = HordeUpdate ModuleTag_01
    RubOffRadius = 100
    Radius = 30
    KindOf = INFANTRY
    Count = 5
    AllowedNationalism = No
  End
End
Object Battlemaster
  KindOf = VEHICLE
  Behavior = HordeUpdate ModuleTag_01
    RubOffRadius = 150
    Radius = 75
    KindOf = VEHICLE
    AlliesOnly = No
    ExactMatch = Yes
    Count = 5
  End
End
Object Loner
  KindOf = INFANTRY
  Behavior = HordeUpdate ModuleTag_01
    Radius = 30
    KindOf = INFANTRY HERO
    Count = 1
  End
End
Object Ghost
  KindOf = INFANTRY
  Behavior = HordeUpdate ModuleTag_01
    Radius = 30
    KindOf = DRAWABLE_ONLY
    Count = 5
  End
End
";

/// The entries of the upgrades the import of a fixture's hordes gave each type, the modifiers
/// it gave the mode, and what it dropped.
#[derive(Debug)]
struct Hordes {
    upgrades: BTreeMap<TypeName, Vec<UpgradeData>>,
    modifiers: ModeModifiers,
    losses: Vec<ImportLoss>,
}

/// The hordes of `HORDES`, of game data of a horde's rate of `horde`, 125 % Nationalism and
/// 175 % Fanaticism.
fn hordes(horde: f32) -> Result<Hordes, ZeroHourError> {
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[HORDES]));
    rules.game_data.morale_rates = MoraleRates {
        horde,
        nationalism: 1.25,
        fanaticism: 1.75,
    };
    let mut names = ImportNames::default();
    let objects = [
        "RedGuard",
        "TankHunter",
        "MiniGunner",
        "Battlemaster",
        "Loner",
        "Ghost",
    ];
    for object in objects {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    let names = names.into_production().into_projectiles();
    let mut stores = Stores::default();
    HordeImport::convert(&rules, &names, &mut stores)?;
    let upgrades = (stores.additions.iter())
        .filter_map(|(name, added)| Some((name.clone(), added.upgrades.clone()?.0)))
        .collect();
    Ok(Hordes {
        upgrades,
        modifiers: stores.modifiers,
        losses: stores.losses.finish(),
    })
}

/// An entry of `triggers`, each from `sources` sources, every one of them with `all`, of
/// `modifier`.
fn entry(triggers: &[&str], all: bool, sources: u32, modifier: &str) -> UpgradeData {
    UpgradeData {
        triggers: triggers.iter().map(|name| declared(name)).collect(),
        all,
        sources: NonZeroU32::new(sources).unwrap(),
        conflicts: Vec::new(),
        when: None,
        below: None,
        stays: false,
        modifier: declared(modifier),
    }
}

#[test]
fn a_horde_is_the_aura_of_its_presence_its_count_of_sources_and_the_reach_of_a_true_member() {
    let Hordes {
        upgrades,
        modifiers,
        losses,
    } = hordes(1.5).unwrap();
    // The Ghost's `DRAWABLE_ONLY` no tag takes alike: its horde drops, counted, and the others stay.
    assert_eq!(
        losses,
        [ImportLoss::Upgrade(Dropped::of(
            "Ghost",
            UpgradeDropCause::Horde
        ))]
    );
    // A member's presence always; a true member by 4 others' presence, 5 less itself; the horde
    // by a true member's reach; and Nationalism's and Fanaticism's bonuses by the player's
    // upgrades. The Red Guard and the Tank Hunter count as the Mini-Gunner does, of one radius
    // and the nearer of their rub-offs and their radius, so they share the count's modifiers,
    // named after the first type by name; the Mini-Gunner takes no Nationalism; the Battlemaster's count is its own; the Loner's of
    // one is a true member always, and its count of infantry heroes its own too.
    let morale = [
        entry(&["upgrade_nationalism"], false, 1, "nationalism"),
        entry(
            &["upgrade_nationalism", "upgrade_fanaticism"],
            true,
            1,
            "fanaticism",
        ),
    ];
    let horde = |count: &str, true_member: UpgradeData, nationalism: bool| {
        let aura = format!("{count}_horde");
        let reach = format!("{count}_horde_reach");
        let mut entries = vec![
            entry(&[], false, 1, &aura),
            true_member,
            entry(&[&reach], false, 1, "horde"),
        ];
        if nationalism {
            entries.extend(morale.clone());
        }
        entries
    };
    let of_others = |count: &str| {
        let presence = format!("{count}_horde_presence");
        entry(&[&presence], false, 4, &format!("{count}_horde_true"))
    };
    let red_guard = horde("minigunner", of_others("minigunner"), true);
    assert_eq!(
        upgrades,
        BTreeMap::from([
            (
                TypeName::named("battlemaster"),
                horde("battlemaster", of_others("battlemaster"), true)
            ),
            (
                TypeName::named("loner"),
                horde("loner", entry(&[], false, 1, "loner_horde_true"), true)
            ),
            (
                TypeName::named("minigunner"),
                horde("minigunner", of_others("minigunner"), false)
            ),
            (TypeName::named("redguard"), red_guard.clone()),
            (TypeName::named("tankhunter"), red_guard),
        ])
    );
    // Each count's aura of its presence on those it counts, sparing its source, within its
    // radius, the infantry allies of the Mini-Gunner's, the vehicles of any player of the
    // Battlemaster's, and the infantry heroes of the Loner's; a true member's aura of its reach,
    // on itself too, within the nearer of its radius and its rub-off, the Loner's 20 by default; the reach held from one
    // source; and the bonuses, each of its rate less 1 to the horde's stat, 0.5, 0.25 and 0.75.
    let filter = |text: &str| FilterData::parse(text).unwrap();
    let aura = |radius: i64, affects: &str, spares_source, modifier: &str| ImportedModifier {
        aura: Some(ImportedAura {
            radius: Number::from(Num::int(radius)),
            affects: filter(affects),
            spares_source,
            modifier: declared(modifier),
        }),
        ..ImportedModifier::default()
    };
    let count = |name: &str, radius, rub_off, affects: &str| {
        let [aura_name, presence, true_member, reach] =
            ["horde", "horde_presence", "horde_true", "horde_reach"]
                .map(|suffix| declared(&format!("{name}_{suffix}")));
        [
            (aura_name, aura(radius, affects, true, presence.as_str())),
            (presence, ImportedModifier::default()),
            (true_member, aura(rub_off, affects, false, reach.as_str())),
            (
                reach,
                ImportedModifier {
                    held_sources: Some(HeldSources::One),
                    ..ImportedModifier::default()
                },
            ),
        ]
    };
    let bonus = |added: &str| {
        let added: Num = added.parse().unwrap();
        ImportedModifier::adding([(RulesNames::default().horde_rate, Number::from(added))])
    };
    let mut expected: BTreeMap<DeclaredName, ImportedModifier> = [
        count("minigunner", 30, 30, "allies:infantry"),
        count("battlemaster", 75, 75, "all:vehicle"),
        count("loner", 30, 20, "allies:infantry:hero"),
    ]
    .into_iter()
    .flatten()
    .collect();
    expected.extend([
        (declared("horde"), bonus("0.5")),
        (declared("nationalism"), bonus("0.25")),
        (declared("fanaticism"), bonus("0.75")),
        (declared("upgrade_nationalism"), ImportedModifier::default()),
        (declared("upgrade_fanaticism"), ImportedModifier::default()),
    ]);
    let given: BTreeMap<DeclaredName, ImportedModifier> = modifiers
        .iter()
        .map(|(name, modifier)| (name.clone(), modifier.clone()))
        .collect();
    assert_eq!(given, expected);
    // A horde's bonus of no `Num` fails the import.
    assert!(matches!(hordes(f32::INFINITY), Err(ZeroHourError::Morale)));
}
