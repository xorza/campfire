use std::num::NonZeroU32;

use campfire_codec::Toml;
use campfire_common::NamedEnum;
use campfire_units::PoolId;
use campfire_values::ResourceId;
use serde::Serialize;

use super::*;
use crate::action_keys::ActionPassiveData;
use crate::kind_section::tests::TestKind;
use crate::kind_takes::KindTakes;

fn read(text: &str) -> Result<ActionData, TomlError> {
    ActionData::read(Toml::parse(text)?, &TestKind::readers())
}

#[test]
fn a_table_reads_its_pipeline_keys_and_gives_the_rest_to_its_kind() {
    /// A table of its targeting alone.
    #[derive(Serialize)]
    struct Written {
        targeting: Targeting,
    }

    let none = read(r#"targeting = "none""#).unwrap();
    assert_eq!(
        none.keys,
        ActionData::of(Targeting::None, TestKind::default()).keys
    );
    assert_eq!(none.section::<TestKind>(), Some(&TestKind::default()));
    assert!(none.delivery.is_none());
    assert_eq!(none.effects().count(), 0);
    let read_most = read("targeting = \"point\"\ncooldown_ms = 5\nmost = [1, 2]").unwrap();
    assert_eq!(
        read_most.keys.cooldown_ms,
        Some(Ranked::One(Number::Value(Scalar::Int(5))))
    );
    let most = Ranked::PerRank(vec![
        Number::Value(Scalar::Int(1)),
        Number::Value(Scalar::Int(2)),
    ]);
    assert_eq!(read_most.section::<TestKind>().unwrap().most, Some(most));
    // The kind reads what the pipeline does not, so it refuses a key neither takes.
    let unknown = read("targeting = \"none\"\nfastest = 1").unwrap_err();
    assert!(unknown.to_string().contains("fastest"), "{unknown}");
    // `train` has no section in the crate's readers.
    let unrun = read("targeting = \"none\"\nkind = \"train\"").unwrap_err();
    assert!(
        unrun.to_string().contains("no action of the kind `train`"),
        "{unrun}"
    );
    // The kind's numbers count its ranks.
    assert!(read_most.check_ranks(2) && !read_most.check_ranks(1));
    // A unit's targeting is one filter alone, or a list of two or more, which writes back as it
    // reads; a list of one or none is refused, as one filter has one spelling.
    let filter = |text| FilterData::parse(text).unwrap();
    let targeting =
        |text: &str| read(&format!("targeting = {text}")).map(|data| data.keys.targeting);
    let one = Targeting::Unit(vec![filter("enemies:air_target")]);
    assert_eq!(targeting(r#""enemies:air_target""#), Ok(one.clone()));
    let several = Targeting::Unit(vec![
        filter("enemies:air_target"),
        filter("enemies:projectile:ballistic_missile"),
    ]);
    let listed = r#"["enemies:air_target", "enemies:projectile:ballistic_missile"]"#;
    assert_eq!(targeting(listed), Ok(several.clone()));
    for targeting in [one, several] {
        let text = Toml::write(&Written {
            targeting: targeting.clone(),
        });
        assert_eq!(read(&text).map(|data| data.keys.targeting), Ok(targeting));
    }
    for refused in [r#"["enemies"]"#, "[]"] {
        let error = targeting(refused).unwrap_err();
        assert!(
            error.to_string().contains("two filters or more"),
            "{refused}: {error}"
        );
    }
}

#[test]
fn the_pipeline_fields_are_the_keys_of_every_kind_but_the_name_the_targeting_and_the_when() {
    // The keys' fields but the name, the targeting and the `when`, every action's, and the
    // delivery and the lists, which read apart: one field each, in the keys' order.
    let mut keys: Vec<&str> = StructFields::of::<ActionKeys>()
        .iter()
        .copied()
        .filter(|&key| key != "name" && key != "targeting" && key != "when")
        .collect();
    keys.push(ActionKeys::DELIVERY);
    keys.extend(ListHook::ALL.map(ListHook::name));
    let mut fields = PipelineField::NAMES.to_vec();
    keys.sort_unstable();
    fields.sort_unstable();
    assert_eq!(fields, keys);
    // A kind takes a minimum range with any range.
    let takes = KindTakes::NONE.with(Takes::Must, &[PipelineField::Range]);
    assert_eq!(takes.of(PipelineField::MinRange), Takes::May);
    assert_eq!(takes.of(PipelineField::Passive), Takes::Never);
    assert!(takes.metered() && !KindTakes::ANY.metered());
    let passive = KindTakes::NONE.with(Takes::May, &[PipelineField::Passive]);
    assert_eq!(passive.of(PipelineField::Passive), Takes::May);
    assert_eq!(passive.of(PipelineField::MinRange), Takes::Never);
}

#[test]
fn a_passive_is_one_table_whose_modifier_it_must_name() {
    // The modifier and its hold only while ready are one table, so the hold cannot stand
    // without its modifier, and the two keys they were are no keys of an action.
    let passive = |table: &str| read(&format!("targeting = \"none\"\n{table}"));
    let held = |while_ready| {
        Some(ActionPassiveData {
            modifier: DeclaredName::new("guard").unwrap(),
            while_ready,
        })
    };
    let always = passive(r#"passive = { modifier = "guard" }"#).unwrap();
    assert_eq!(always.keys.passive, held(false));
    let ready = passive(r#"passive = { modifier = "guard", while_ready = true }"#).unwrap();
    assert_eq!(ready.keys.passive, held(true));
    assert_eq!(
        ready
            .modifiers()
            .map(DeclaredName::as_str)
            .collect::<Vec<_>>(),
        ["guard"]
    );
    // What the keys write is what they read.
    assert_eq!(TomlValue::of(&ready.keys).read(), Ok(ready.keys));
    let refused = |table: &str, names: &str| {
        let error = passive(table).unwrap_err().to_string();
        assert!(error.contains(names), "{table}: {error}");
    };
    refused(
        "passive = { while_ready = true }",
        "missing field `modifier`",
    );
    refused("passive_while_ready = true", "passive_while_ready");
    refused(r#"passive_modifier = "guard""#, "passive_modifier");
    refused(
        r#"passive = { modifier = "guard", ready = true }"#,
        "unknown field `ready`",
    );
}

#[test]
fn each_rank_holds_the_run_of_its_own_resource_costs() {
    // Costs in name order: gems 3 at both ranks, gold 50 then 75, and mana, a pool's, apart.
    let text = "targeting = \"none\"\ncost = { gold = [50, 75], gems = 3, mana = 10 }";
    let data = ActionData::read(Toml::parse(text).unwrap(), &TestKind::readers()).unwrap();
    let [gems, gold] = [0, 1].map(ResourceId::new);
    let target = |name: &DeclaredName| match name.as_str() {
        "gems" => Some(CostTarget::Resource(gems)),
        "gold" => Some(CostTarget::Resource(gold)),
        "mana" => PoolId::new(0).map(CostTarget::Pool),
        _ => None,
    };
    let rate = MatchRate::new(NonZeroU32::new(30).unwrap());
    let loaded = data.load_ranks(2, rate, target).unwrap();
    let cost = |resource, amount| ResourceAmount { resource, amount };
    let runs: Vec<&[ResourceAmount]> = (loaded.values.iter())
        .map(|values| &loaded.resource_costs[values.resource_cost.range()])
        .collect();
    assert_eq!(
        runs,
        [
            &[cost(gems, 3), cost(gold, 50)][..],
            &[cost(gems, 3), cost(gold, 75)][..],
        ]
    );
}
