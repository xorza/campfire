use campfire_actions::{ActionKeys, ActionRange, ListHook, RangeField, Targeting};
use campfire_codec::{TomlTable, TomlValue};
use campfire_common::DeclaredName;
use campfire_interaction::{UseActionData, UseData};
use campfire_values::{FilterData, FilterTag, Number, Ranked, RelationSet, TagFilterData};

use crate::zero_hour::format::ini::object_ini::ini_crate_collide::{CrateGift, IniCrateCollide};
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::format::ini::object_ini::object_kinds::{ObjectKind, ObjectKinds};
use crate::zero_hour::format::ini::object_ini::set_condition::{SetCondition, SetKind};
use crate::zero_hour::loss::crate_drop_cause::CrateDropCause;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::stages::crate_import::crate_effect::{CrateEffect, CrateOutcome, EffectCase};
use crate::zero_hour::stages::supply_import::DOCK_RANGE;

/// A pilot's entry, of its `VeterancyCrateCollide` of `IsPilot`: the kinds of the vehicles it
/// enters, every one of `required` and none of `forbidden` (09-zero-hour.md, A pilot's entry
/// is a use).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct PilotEntry {
    required: ObjectKinds,
    forbidden: ObjectKinds,
}

impl PilotEntry {
    /// The levels a pilot gives, each its level's set condition and its count of levels, as
    /// `getLevelsToGain` counts a pilot's own.
    const LEVELS: [(SetCondition, i64); 3] = [
        (SetCondition::Veteran, 1),
        (SetCondition::Elite, 2),
        (SetCondition::Hero, 3),
    ];

    /// The entry of `collide`, a pilot's: none for a crate of no pilot; the cause of one that
    /// reaches past the vehicle it enters, gives it other than the pilot's own levels, names a
    /// kind the import does not read, or tests its takers' players or a science, as no use's users
    /// do.
    pub(super) const fn of(collide: &IniCrateCollide) -> Option<Result<Self, CrateDropCause>> {
        let &CrateGift::Veterancy {
            range,
            adds_owner,
            pilot: true,
        } = &collide.gift
        else {
            return None;
        };
        if range != 0 || !adds_owner || collide.science.is_some() {
            return Some(Err(CrateDropCause::Pilot));
        }
        if collide.forbid_owner || collide.human_only || collide.multi_pickup {
            return Some(Err(CrateDropCause::Takers));
        }
        if collide.required.unread || collide.forbidden.unread {
            return Some(Err(CrateDropCause::Kinds));
        }
        Some(Ok(Self {
            required: collide.required.kinds,
            forbidden: collide.forbidden.kinds,
        }))
    }

    /// The name of the pilots' action.
    pub(super) fn action() -> DeclaredName {
        DeclaredName::new("pilot").expect("a declared name")
    }

    /// Whether it enters a vehicle of `object`: one of its kinds, on no airborne locomotor, as an
    /// aircraft is, and of a type that gains levels (`VeterancyCrateCollide::isValidToExecute`).
    pub(super) fn enters(self, object: &IniObject) -> bool {
        let kinds = object.kinds();
        kinds.intersection(self.required) == self.required
            && !kinds.any_of(self.forbidden)
            && !kinds.holds(ObjectKind::Aircraft)
            && object.experience().trainable
    }

    /// The tags of a vehicle a pilot enters while it may: neither unmanned, which any infantry
    /// crews first, nor heroic, which gains no level, by `names`.
    fn open(names: &RulesNames) -> TagFilterData {
        let hero = names.set_condition(SetKind::Weapon, SetCondition::Hero);
        TagFilterData::new([&names.unmanned, hero].map(|name| FilterTag {
            name: name.clone(),
            negated: true,
        }))
    }

    /// The use of each vehicle a pilot enters, by `names`: its allies' pilots use it while it is
    /// open.
    pub(super) fn used(names: &RulesNames) -> UseData {
        UseData {
            action: Self::action(),
            users: FilterData {
                relations: RelationSet::Allies,
                tags: vec![FilterTag {
                    name: names.pilot.clone(),
                    negated: false,
                }],
            },
            open: Some(Self::open(names)),
        }
    }

    /// The table of the pilots' action, by `names`: a use within touch of an open vehicle that
    /// gives it a level on `track` for each of its pilot's, by a case for each level's tag of the
    /// pilot, and spends the pilot, as `VeterancyCrateCollide::executeCrateBehavior` gives
    /// `getLevelsToGain` levels and the pilot goes.
    pub(super) fn table(names: &RulesNames, track: &DeclaredName) -> TomlTable {
        let keys = ActionKeys {
            range: Some(Ranked::One(RangeField::Range(ActionRange::meters(
                DOCK_RANGE,
            )))),
            ..ActionKeys::new(Targeting::Unit(vec![Self::open(names).filter().clone()]))
        };
        let cases = Self::LEVELS.map(|(level, levels)| EffectCase {
            when: Some(TagFilterData::new([FilterTag {
                name: names.set_condition(SetKind::Weapon, level).clone(),
                negated: false,
            }])),
            chance: None,
            then: vec![CrateEffect::on_reached(CrateOutcome::Xp {
                track: track.clone(),
                levels: Number::from(levels),
            })],
        });
        let on_resolve = [
            CrateEffect::on_source(CrateOutcome::First(cases.into())),
            CrateEffect::on_source(CrateOutcome::Remove {}),
        ];
        let mut table = keys.table(&UseActionData {});
        ListHook::OnResolve.insert(&mut table, TomlValue::of(&on_resolve));
        table
    }
}
