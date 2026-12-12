use std::collections::BTreeMap;

use campfire_actions::{ActionKeys, Targeting};
use campfire_codec::{TomlTable, TomlValue};
use campfire_common::DeclaredName;
use campfire_navigation::{CrushActionData, CrushData};
use campfire_values::{FilterData, FilterTag, Number, RelationSet};
use serde::Serialize;

use crate::zero_hour::error::TypeError;
use crate::zero_hour::format::ini::damage_type::DamageType;
use crate::zero_hour::format::ini::object_ini::ini_crush::IniCrush;
use crate::zero_hour::rules::rules_names::RulesNames;

/// The import's crush (crush-and-topple.md, The levels become tags): Zero Hour's levels as tags,
/// and the one action every crusher runs, by its id, which the mode holds when a type crushes.
#[derive(Debug, Default)]
pub(crate) struct CrushImport {
    pub(crate) actions: BTreeMap<DeclaredName, TomlTable>,
}

/// The action's one effect, as the mode's data writes it: `damage = { amount, kind }` to the
/// unit it reached.
#[derive(Debug, Serialize)]
struct CrushEffect {
    damage: CrushDamage,
}

/// The crush's damage: `HUGE_DAMAGE_AMOUNT` of `DAMAGE_CRUSH`.
#[derive(Debug, Serialize)]
struct CrushDamage {
    amount: Number,
    kind: DeclaredName,
}

impl CrushImport {
    /// `HUGE_DAMAGE_AMOUNT`, the damage of a crush and of a squish.
    const HUGE_DAMAGE: i64 = 999_999;

    /// The crush of a game whose types crush: its action.
    pub(crate) fn held() -> Self {
        Self {
            actions: BTreeMap::from([(Self::action_id(), Self::action())]),
        }
    }

    /// The id of the action every crusher runs.
    fn action_id() -> DeclaredName {
        DeclaredName::new("crush").expect("a name")
    }

    /// The tags of `crush`'s object that `names` gives: `crushable_<n>` for each level `n` of a
    /// crusher that crushes or squishes it.
    pub(crate) fn tags(crush: IniCrush, names: &RulesNames) -> impl Iterator<Item = &DeclaredName> {
        (1..=IniCrush::LEVELS)
            .filter(move |&level| crush.crushed_by(u8::try_from(level).expect("a level is a byte")))
            .map(|level| &names.crushable[level - 1])
    }

    /// The `crush` of `crush`'s object, of a crusher level above 0: it crushes the units its team
    /// may attack that hold its level's tag, as `canCrushOrSquish` refuses an ally, by the action
    /// `action_id` names; none of level 0, and an error for a level past `IniCrush::LEVELS`, which
    /// no tag says.
    pub(crate) fn crush(
        crush: IniCrush,
        names: &RulesNames,
    ) -> Result<Option<CrushData>, TypeError> {
        let level = usize::from(crush.crusher);
        if level == 0 {
            return Ok(None);
        }
        let tag = names
            .crushable
            .get(level - 1)
            .ok_or(TypeError::CrushLevel)?;
        Ok(Some(CrushData {
            crushes: FilterData {
                relations: RelationSet::Enemies,
                tags: vec![FilterTag {
                    name: tag.clone(),
                    negated: false,
                }],
            },
            action: Self::action_id(),
        }))
    }

    /// The table of the action `action_id` names: at the unit it drives over, `HUGE_DAMAGE` of
    /// `CRUSH`, as both a crush and a squish deal.
    fn action() -> TomlTable {
        let keys = ActionKeys::new(Targeting::Unit(FilterData::all()));
        let mut table = keys.table(&CrushActionData {});
        let effect = CrushEffect {
            damage: CrushDamage {
                amount: Number::from(Self::HUGE_DAMAGE),
                kind: DamageType::Crush.kind(),
            },
        };
        table.insert("on_resolve".to_owned(), TomlValue::of(&[effect]));
        table
    }
}
