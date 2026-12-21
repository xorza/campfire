use campfire_abilities::CastData;
use campfire_actions::{ActionKeys, ListHook, Targeting};
use campfire_codec::{TomlTable, TomlValue};
use campfire_common::DeclaredName;
use campfire_values::{FilterTag, TagFilterData, TextId};
use serde::Serialize;

use crate::zero_hour::format::ini::battle_plan::BattlePlan;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::stages::production_import::plan_names::PlanNames;

/// A plan button's cast (09-zero-hour.md, A battle plan is a cast and a chain of
/// modifiers): an instant action of its center on itself, whose first case that holds runs. A
/// center that holds another plan, `packs`, ends the plan it holds, of the tag `active`, gives
/// `paralysis` when the module paralyzes, and packs that plan to unpack this one; one that holds
/// none unpacks this one, `unpacking`, as `BattlePlanUpdate::update` steps from its status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PlanCast {
    packs: Vec<PlanPack>,
    active: DeclaredName,
    paralysis: Option<DeclaredName>,
    unpacking: DeclaredName,
}

/// A case of a plan's cast at a center that holds another plan: the tag of the plan it holds, and
/// the modifier that packs it to unpack the cast's plan.
#[derive(Debug, Clone, PartialEq, Eq)]
struct PlanPack {
    held: TagFilterData,
    packing: DeclaredName,
}

impl PlanCast {
    /// The cast of `plan`, by `names`' tags, which gives the paralysis when `paralyzes`.
    pub(crate) fn of(plan: BattlePlan, names: &RulesNames, paralyzes: bool) -> Self {
        let others = BattlePlan::ALL.into_iter().filter(|&from| from != plan);
        Self {
            packs: others
                .map(|from| PlanPack {
                    held: TagFilterData::new([FilterTag {
                        name: names.plans[from.index()].clone(),
                        negated: false,
                    }]),
                    packing: PlanNames::packing(from, plan),
                })
                .collect(),
            active: names.plan_active.clone(),
            paralysis: paralyzes.then(PlanNames::paralysis),
            unpacking: PlanNames::of(plan).unpacking,
        }
    }

    /// Its keys: no target, its name `message`, and the tags its center must hold, `when`.
    pub(crate) fn keys(when: TagFilterData, message: &TextId) -> ActionKeys {
        ActionKeys {
            name: Some(message.clone()),
            when: Some(when),
            ..ActionKeys::new(Targeting::None)
        }
    }

    /// Its table under `[actions]`, of `keys`: a cast's section, and its one `first` on its
    /// center.
    pub(crate) fn table(&self, keys: &ActionKeys) -> TomlTable {
        #[derive(Debug, Serialize)]
        #[serde(rename_all = "snake_case")]
        enum Effect<'a> {
            Purge { tag: &'a DeclaredName },
            Modifier { id: &'a DeclaredName },
            First(Vec<Case<'a>>),
        }
        #[derive(Debug, Serialize)]
        struct Case<'a> {
            #[serde(skip_serializing_if = "Option::is_none")]
            when: Option<&'a TagFilterData>,
            then: Vec<OnSource<'a>>,
        }
        #[derive(Debug, Serialize)]
        struct OnSource<'a> {
            #[serde(flatten)]
            effect: Effect<'a>,
            to: &'static str,
        }
        let on_source = |effect| OnSource {
            effect,
            to: "source",
        };
        let packs = self.packs.iter().map(|pack| {
            let purge = Effect::Purge { tag: &self.active };
            let paralysis = (self.paralysis.iter()).map(|id| Effect::Modifier { id });
            let packing = Effect::Modifier { id: &pack.packing };
            let then = [purge].into_iter().chain(paralysis).chain([packing]);
            Case {
                when: Some(&pack.held),
                then: then.map(on_source).collect(),
            }
        });
        let unpack = Case {
            when: None,
            then: vec![on_source(Effect::Modifier {
                id: &self.unpacking,
            })],
        };
        let first = on_source(Effect::First(packs.chain([unpack]).collect()));
        let mut table = keys.table(&CastData {});
        ListHook::OnResolve.insert(&mut table, TomlValue::of(&[first]));
        table
    }
}
