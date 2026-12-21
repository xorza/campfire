use std::collections::BTreeMap;

use campfire_actions::{ActionKeys, ListHook, Targeting};
use campfire_codec::TomlTable;
use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_navigation::{CrushActionData, CrushData, RailStrikeData};
use campfire_values::{FilterData, FilterTag, Number, RelationSet};

use crate::zero_hour::error::TypeError;
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::game_frames;
use crate::zero_hour::format::ini::damage_type::DamageType;
use crate::zero_hour::format::ini::death_type::DeathType;
use crate::zero_hour::format::ini::object_ini::ini_crush::IniCrush;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::format::ini::object_ini::ini_railroad::IniRailroad;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::types::damage_effect::DamageEffect;

/// The import's crush (09-zero-hour.md, The levels become tags): Zero Hour's levels as tags,
/// and the action every crusher runs and the one every train does, each by its id, which the mode
/// holds when a type crushes, and when one runs on rails.
#[derive(Debug, Default)]
pub(crate) struct CrushImport {
    pub(crate) actions: BTreeMap<DeclaredName, TomlTable>,
}

impl CrushImport {
    /// The actions of a game of a type that crushes, as `crushes` says, and of one that runs on
    /// rails, as `rails` does.
    pub(crate) fn of(crushes: bool, rails: bool) -> Self {
        let crush = (Self::action_id(), DamageType::Crush, DeathType::Crushed);
        // As `Object::kill` kills what a train meets.
        let run_over = (
            Self::run_over(),
            DamageType::Unresistable,
            DeathType::Normal,
        );
        let held = [(crushes, crush), (rails, run_over)].into_iter();
        let held = held.filter_map(|(held, action)| held.then_some(action));
        Self {
            actions: held
                .map(|(id, kind, death)| (id, Self::action(kind, death)))
                .collect(),
        }
    }

    /// The id of the action every crusher runs.
    fn action_id() -> DeclaredName {
        DeclaredName::new("crush").expect("a name")
    }

    /// The id of the action every engine and car of a train runs at what it runs over.
    fn run_over() -> DeclaredName {
        DeclaredName::new("run_over").expect("a name")
    }

    /// What the engine or the car of `railroad` runs over (campaign.md, A train kills what it runs
    /// over): each building of a faction at any speed, and, of an engine, all that is no building
    /// from its `KillSpeedMin` on, as `RailroadBehavior::onCollide` kills them; none for a speed
    /// the engine does not hold.
    pub(crate) fn strikes(
        railroad: &IniRailroad,
        names: &RulesNames,
    ) -> Option<Vec<RailStrikeData>> {
        let least = game_float::to_num(railroad.kill_speed * game_frames::PER_SECOND).ok()?;
        let strike = |name: &DeclaredName, negated: bool, speed: Num| RailStrikeData {
            units: vec![FilterData {
                relations: RelationSet::All,
                tags: vec![FilterTag {
                    name: name.clone(),
                    negated,
                }],
            }],
            speed,
            action: Self::run_over(),
        };
        let buildings = strike(&names.faction_structure, false, Num::ZERO);
        let others = (railroad.locomotive).then(|| strike(&names.structure, true, least));
        Some([buildings].into_iter().chain(others).collect())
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

    /// The table of an action of the `crush` kind: at the unit it drives over, `DamageEffect::HUGE`
    /// of `kind`, which kills by `death`, as both a crush and a squish deal it of `CRUSH`.
    fn action(kind: DamageType, death: DeathType) -> TomlTable {
        let keys = ActionKeys::new(Targeting::Unit(vec![FilterData::all()]));
        let mut table = keys.table(&CrushActionData {});
        let effect = DamageEffect::new(Number::from(DamageEffect::HUGE), kind, death);
        ListHook::OnResolve.insert(&mut table, effect.list());
        table
    }
}
