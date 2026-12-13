use std::collections::BTreeMap;

use campfire_values::FilterData;

use super::*;
use crate::zero_hour::format::ini::object_ini::ObjectIni;
use crate::zero_hour::loss::import_loss::ImportLoss;
use crate::zero_hour::modifiers::mode_modifiers::ModeModifiers;
use crate::zero_hour::samples::declared;
use crate::zero_hour::types::import_names::ImportNames;

/// A speaker tower of 2 % a second, 4 % upgraded, and a carrier whose upgrade makes a portable
/// tower of 1 %, 2 % upgraded, inside it, each upgraded by `Upgrade_Slogans`.
const TOWERS: &str = "Object Speaker
  KindOf = STRUCTURE
  Behavior = PropagandaTowerBehavior ModuleTag_01
    Radius = 150.0
    HealPercentEachSecond = 2%
    UpgradeRequired = Upgrade_Slogans
    UpgradedHealPercentEachSecond = 4%
  End
End
Object Carrier
  Behavior = ObjectCreationUpgrade ModuleTag_01
    UpgradeObject = OCL_Tower
    TriggeredBy = Upgrade_Tower
    ConflictsWith = Upgrade_Gun
  End
End
Object Tower
  KindOf = PORTABLE_STRUCTURE
  Behavior = PropagandaTowerBehavior ModuleTag_01
    Radius = 150.0
    HealPercentEachSecond = 1%
    UpgradeRequired = Upgrade_Slogans
    UpgradedHealPercentEachSecond = 2%
  End
End
";

/// The rules of a fixture's towers, the entries of the upgrades their import gave each type, the
/// modifiers it gave the mode, and what it dropped.
#[derive(Debug)]
struct Towers {
    rules: ZeroHourRules,
    upgrades: BTreeMap<TypeName, Vec<UpgradeData>>,
    modifiers: ModeModifiers,
    losses: Vec<ImportLoss>,
}

/// The towers of `towers`, of game data of an `ENTHUSIASTIC` rate of `enthusiastic`.
fn towers(towers: &str, enthusiastic: f32) -> Result<Towers, ZeroHourError> {
    let mut rules = ZeroHourRules {
        ..ZeroHourRules::of_objects(ObjectIni::of(&[towers]))
    };
    let list = "ObjectCreationList OCL_Tower\n  CreateObject\n    ObjectNames = Tower\n    \
                ContainInsideSourceObject = Yes\n  End\nEnd\n";
    rules.creation_lists.read(list.as_bytes()).unwrap();
    rules.game_data.enthusiastic_rate = enthusiastic;
    rules.game_data.subliminal_rate = 1.5;
    let mut names = ImportNames::default();
    for object in ["Speaker", "Carrier"] {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    let names = names.into_production().into_projectiles();
    let mut stores = Stores::default();
    PropagandaImport::convert(&rules, &names, &mut stores)?;
    let upgrades = (stores.additions.iter())
        .filter_map(|(name, added)| Some((name.clone(), added.upgrades.clone()?.0)))
        .collect();
    Ok(Towers {
        rules,
        upgrades,
        modifiers: stores.modifiers,
        losses: stores.losses.finish(),
    })
}

#[test]
fn a_tower_of_a_number_of_no_num_drops_and_the_game_datas_fails() {
    // The speaker's radius of 10⁴⁰ drops the speaker's tower alone, counted, and the carrier's
    // stays; a rate of the game data of no `Num` fails the import.
    let far = TOWERS.replacen("Radius = 150.0", "Radius = 1e40", 1);
    let Towers {
        upgrades,
        modifiers,
        losses,
        ..
    } = towers(&far, 1.25).unwrap();
    assert_eq!(
        upgrades.keys().collect::<Vec<_>>(),
        [&TypeName::named("carrier")]
    );
    // The carrier's tower gives its four modifiers, and the three upgrades its entries name.
    let given: Vec<&str> = modifiers.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        given,
        [
            "tower_propaganda",
            "tower_propaganda_heal",
            "tower_propaganda_upgraded",
            "tower_propaganda_upgraded_heal",
            "upgrade_gun",
            "upgrade_slogans",
            "upgrade_tower",
        ]
    );
    let speaker = Dropped::of("Speaker", UpgradeDropCause::BadNumber);
    assert_eq!(losses, [ImportLoss::Upgrade(speaker)]);
    assert!(matches!(
        towers(TOWERS, f32::INFINITY),
        Err(ZeroHourError::Propaganda)
    ));
}

#[test]
fn a_tower_is_an_aura_of_its_heal_an_upgrade_of_its_own_type_while_built_or_of_its_carrier() {
    let Towers {
        rules,
        upgrades,
        modifiers,
        losses,
    } = towers(TOWERS, 1.25).unwrap();
    assert_eq!(losses, []);
    let declared = declared;
    // The speaker's aura is an upgrade of no trigger, its upgraded aura one of `Upgrade_Slogans`,
    // both while it is no site; the carrier's, upgrades of its module's trigger, and of that and
    // `Upgrade_Slogans`, each of the module's conflicts.
    let entry = |triggers: &[&str], all, conflicts: &[&str], modifier| UpgradeData {
        triggers: triggers.iter().map(|name| declared(name)).collect(),
        all,
        sources: NonZeroU32::MIN,
        conflicts: conflicts.iter().map(|name| declared(name)).collect(),
        when: None,
        below: None,
        stays: false,
        modifier: declared(modifier),
    };
    let built = |triggers, modifier| UpgradeData {
        when: Some(rules.names.built.clone()),
        ..entry(triggers, false, &[], modifier)
    };
    assert_eq!(
        upgrades,
        BTreeMap::from([
            (
                TypeName::named("carrier"),
                vec![
                    entry(
                        &["upgrade_tower"],
                        false,
                        &["upgrade_gun"],
                        "tower_propaganda"
                    ),
                    entry(
                        &["upgrade_tower", "upgrade_slogans"],
                        true,
                        &["upgrade_gun"],
                        "tower_propaganda_upgraded"
                    ),
                ]
            ),
            (
                TypeName::named("speaker"),
                vec![
                    built(&[], "speaker_propaganda"),
                    built(&["upgrade_slogans"], "speaker_propaganda_upgraded"),
                ]
            ),
        ])
    );
    // Each aura holds its heal on the allied units but structures within 150 m; a heal adds
    // its share of life a second and its rate of fire less 1, from one tower at a time; the
    // upgraded adds what its share passes the base's by: the speaker's 4 % − 2 %, in the
    // game's `f32`.
    let number = |value: f32| Number::from(game_float::to_num(value).unwrap());
    let heal = |share: f32, rate: f32| ImportedModifier {
        held_sources: Some(HeldSources::One),
        ..ImportedModifier::adding([
            (rules.names.life_regen_share.clone(), number(share)),
            (rules.names.propaganda_rate.clone(), number(rate)),
        ])
    };
    let aura = |modifier: &str| ImportedModifier {
        aura: Some(ImportedAura {
            radius: number(150.0),
            affects: FilterData::parse("allies:!structure").unwrap(),
            spares_source: false,
            modifier: declared(modifier),
        }),
        ..ImportedModifier::default()
    };
    assert_eq!(
        modifiers.of("speaker_propaganda"),
        &aura("speaker_propaganda_heal")
    );
    assert_eq!(modifiers.of("speaker_propaganda_heal"), &heal(0.02, 0.25));
    assert_eq!(
        modifiers.of("speaker_propaganda_upgraded_heal"),
        &heal(0.04 - 0.02, 0.5)
    );
    assert_eq!(modifiers.of("tower_propaganda_heal"), &heal(0.01, 0.25));
    // The two towers' eight modifiers, and the upgrades their entries name, each of nothing.
    let nothing = ImportedModifier::default();
    let upgrades = modifiers.iter().filter(|&(_, given)| *given == nothing);
    let upgrades: Vec<&str> = upgrades.map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        upgrades,
        ["upgrade_gun", "upgrade_slogans", "upgrade_tower"]
    );
    assert_eq!(modifiers.iter().len(), 8 + 3);
}
