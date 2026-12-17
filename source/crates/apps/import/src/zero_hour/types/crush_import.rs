use std::collections::BTreeMap;

use campfire_actions::{ActionKeys, Targeting};
use campfire_codec::TomlTable;
use campfire_common::DeclaredName;
use campfire_navigation::{CrushActionData, CrushData};
use campfire_values::{FilterData, FilterTag, Number, RelationSet};

use crate::zero_hour::error::TypeError;
use crate::zero_hour::format::ini::damage_type::DamageType;
use crate::zero_hour::format::ini::death_type::DeathType;
use crate::zero_hour::format::ini::object_ini::ini_crush::IniCrush;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::types::damage_effect::DamageEffect;

/// The import's crush (09-zero-hour.md, The levels become tags): Zero Hour's levels as tags,
/// and the one action every crusher runs, by its id, which the mode holds when a type crushes.
#[derive(Debug, Default)]
pub(crate) struct CrushImport {
    pub(crate) actions: BTreeMap<DeclaredName, TomlTable>,
}

impl CrushImport {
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

    /// The tags of `object` that `names` gives: `crushable_<n>` for each level `n` of a crusher
    /// that crushes or squishes it, or fells it, of a level above 1, as `ToppleUpdate::onCollide`
    /// topples its object whatever its `CrushableLevel` (09-zero-hour.md, `ToppleUpdate` fells for
    /// a crusher above 1).
    pub(crate) fn tags<'a>(
        object: &IniObject,
        names: &'a RulesNames,
    ) -> impl Iterator<Item = &'a DeclaredName> + use<'a> {
        let crush = object.crush();
        let felled = object.felled().is_some();
        (1..=IniCrush::LEVELS)
            .filter(move |&level| {
                let level = u8::try_from(level).expect("a level is a byte");
                crush.crushed_by(level) || (felled && level > 1)
            })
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

    /// The table of the action `action_id` names: at the unit it drives over, `DamageEffect::HUGE` of
    /// `CRUSH`, as both a crush and a squish deal.
    fn action() -> TomlTable {
        let keys = ActionKeys::new(Targeting::Unit(vec![FilterData::all()]));
        let mut table = keys.table(&CrushActionData {});
        let effect = DamageEffect::new(
            Number::from(DamageEffect::HUGE),
            DamageType::Crush,
            DeathType::Crushed,
        );
        table.insert("on_resolve".to_owned(), effect.list());
        table
    }
}
