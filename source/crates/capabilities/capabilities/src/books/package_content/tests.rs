use campfire_actions::EffectTo;
use campfire_areas::LandEffectData;
use campfire_codec::{Toml, TomlTable};
use campfire_combat::HealEffectData;
use campfire_progression::{XpEffectData, XpGives};
use campfire_values::{Number, Scalar};

use super::*;
use crate::release::Release;

#[test]
fn a_package_reads_its_unit_types_and_its_sections_and_no_other_key() {
    let readers = Release::sections();
    let read = |text: &str| {
        let raw = Toml::parse::<TomlTable>(text).unwrap();
        raw.read_with(PackageContent::seed(readers, &UnitDefaults::default()))
    };
    let content = read("[units.scout]\ntags = [\"fast\"]\n[actions]\n[modifiers]").unwrap();
    let units: Vec<&str> = content.units.keys().map(DeclaredName::as_str).collect();
    assert_eq!(units, ["scout"]);
    assert_eq!(
        content
            .section::<ActionsData>()
            .map(|actions| actions.0.len()),
        Some(0)
    );
    assert_eq!(
        PackageContent::keys(readers).collect::<Vec<_>>(),
        ["units", "actions", "modifiers", "items"]
    );
    assert_eq!(
        read("[unit]").unwrap_err().message(),
        "unknown field `unit`, expected one of `units`, `actions`, `modifiers`, `items`"
    );
    // An action's lists read each effect as the module of its key registers it, a launch's
    // own lists among them, and `to` beside it.
    let bolt = |list: &str| {
        read(&format!(
            "[actions.bolt]\ntargeting = \"none\"\non_resolve = {list}"
        ))
    };
    let name = |name: &str| DeclaredName::new(name).unwrap();
    let one = || Number::Value(Scalar::Int(1));
    let list = r#"[{ heal = { amount = 1 }, to = "source" }, { land = { area = "blast", on_end = [{ xp = { track = "valor", amount = 1 } }] } }]"#;
    let content = bolt(list).unwrap();
    let actions = content.section::<ActionsData>().unwrap();
    let [heal, land] = actions.0[&name("bolt")].on_resolve.as_slice() else {
        panic!("two effects");
    };
    assert_eq!(heal.to, EffectTo::Source);
    assert_eq!(
        heal.does::<HealEffectData>(),
        Some(&HealEffectData { amount: one() })
    );
    assert_eq!(
        heal.does::<XpEffectData>(),
        None,
        "an effect of another type"
    );
    assert_eq!(land.to, EffectTo::Reached);
    let land = land.does::<LandEffectData>().unwrap();
    assert_eq!(land.area, name("blast"));
    assert!(land.lists.on_hit.is_empty());
    let [xp] = land.lists.on_end.as_slice() else {
        panic!("one effect at the end");
    };
    assert_eq!(xp.to, EffectTo::Reached);
    let valor = XpEffectData {
        track: name("valor"),
        gives: XpGives::Amount(one()),
    };
    assert_eq!(xp.does::<XpEffectData>(), Some(&valor));
    // Exactly one effect's key, of a module or planned, at every depth.
    let unknown = "unknown field `bogus`, expected one of `spawn`, `remove`, `replace`, `end_tethered`, `first`, `nearest`, `modifier`, `purge`, `restore`, `xp`, `perk`, `damage`, `attack`, `detonate`, `disarm`, `respond`, `kill`, `heal`, `move`, `disguise`, `land`, `recharge`, `outage`, `run`, `clear`, `capture`, `sweep`, `withdraw`, `resource`, `steal`, `bounty_share`, `loot`, `noise`, `to`";
    for (list, message) in [
        ("[{}]", "exactly one effect"),
        (r#"[{ to = "source" }]"#, "exactly one effect"),
        (
            "[{ heal = { amount = 1 }, loot = {} }]",
            "exactly one effect",
        ),
        ("[{ bogus = {} }]", unknown),
        (
            r#"[{ land = { area = "blast", on_hit = [{ bogus = {} }] } }]"#,
            unknown,
        ),
    ] {
        let error = bolt(list).unwrap_err();
        assert_eq!(error.message(), message, "{list}");
    }
    assert!(bolt("[{ loot = { anything = 1 } }]").is_ok());
}
