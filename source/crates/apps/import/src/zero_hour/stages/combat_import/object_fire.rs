use campfire_actions::{ActionKeys, ListHook, Targeting};
use campfire_codec::{TomlTable, TomlValue};
use campfire_combat::ResponseData;
use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_stats::IntervalActionData;
use campfire_values::{FilterData, Number};
use serde::Serialize;

use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::damage_type::DamageType;
use crate::zero_hour::format::ini::death_type::DeathType;
use crate::zero_hour::format::ini::object_ini::ini_fire_spread::IniFireSpread;
use crate::zero_hour::format::ini::object_ini::ini_flammable::IniFlammable;
use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::rules::game_time;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::stages::combat_import::fire_error::FireError;
use crate::zero_hour::stages::combat_import::fire_spread::FireSpread;
use crate::zero_hour::types::damage_effect::DamageEffect;

/// How an object of a `FlammableUpdate` burns, its times in milliseconds of whole frames: the
/// `FLAME` and `PARTICLE_BEAM` that ignite it, and the time with none after which that limit is
/// whole again; how long it burns, the damage it takes as it burns, when it is burned, which it
/// stays, and how its burning spreads (04-capabilities/combat.md, A type answers the damage it
/// takes; 09-zero-hour.md, Aflame is a modifier, burned a tag).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ObjectFire {
    limit: Num,
    window_ms: u64,
    duration_ms: u64,
    damage: Option<FireDamage>,
    burned_ms: Option<u64>,
    spread: Option<FireSpread>,
}

/// The `FLAME` a burning object takes, above 0, each `every_ms`, above 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FireDamage {
    amount: i32,
    every_ms: u64,
}

/// `modifier = { id }`, as data writes it.
#[derive(Debug, Serialize)]
struct ModifierEffect<'a> {
    modifier: ModifierRef<'a>,
}

#[derive(Debug, Serialize)]
struct ModifierRef<'a> {
    id: &'a DeclaredName,
}

impl ObjectFire {
    /// How the object of `flammable` and `spread` burns; none for one that burns for no time,
    /// which `FlammableUpdate::update` puts out as it ignites, so it is never burned either, nor
    /// spreads. A damage or a delay of 0 deals none, and a burned delay past the burning never
    /// comes, as the update sleeps once its object is out.
    pub(crate) fn of(
        flammable: IniFlammable,
        spread: Option<IniFireSpread>,
    ) -> Result<Option<Self>, FireError> {
        let ms = |ms: f32| game_time::of_duration(ms).map_err(|_| FireError);
        let duration_ms = ms(flammable.duration_ms)?;
        if duration_ms == 0 {
            return Ok(None);
        }
        let every_ms = ms(flammable.damage_ms)?;
        let burned_ms = ms(flammable.burned_ms)?;
        let fire = Self {
            limit: game_float::to_num(flammable.limit).map_err(|_| FireError)?,
            window_ms: ms(flammable.window_ms)?,
            duration_ms,
            damage: (flammable.damage > 0 && every_ms > 0).then_some(FireDamage {
                amount: flammable.damage,
                every_ms,
            }),
            burned_ms: (burned_ms > 0 && burned_ms <= duration_ms).then_some(burned_ms),
            spread: spread.map(FireSpread::of).transpose()?.flatten(),
        };
        DeclaredName::new(&fire.aflame_name()).ok_or(FireError)?;
        Ok(Some(fire))
    }

    /// Its response: `FLAME` and `PARTICLE_BEAM` past its limit apply its burning, and, to an
    /// object of both a damage and a burned delay, `burned` at once, as its burning's interval
    /// casts its damage alone; an object its interval burns out answers no more once `burned`
    /// (04-capabilities/combat.md, A response may be spent for good).
    pub(crate) fn response(self, names: &RulesNames) -> ResponseData {
        let burned_at_once = self.damage.is_some() && self.burned_ms.is_some();
        ResponseData {
            kinds: vec![DamageType::Flame.kind(), DamageType::ParticleBeam.kind()],
            limit: self.limit,
            window_ms: self.window_ms,
            modifiers: [
                Some(self.aflame_id()),
                burned_at_once.then(|| names.burned.clone()),
            ]
            .into_iter()
            .flatten()
            .collect(),
            spent_by: (self.burns_out() && !burned_at_once)
                .then(|| names.burned.clone())
                .into_iter()
                .collect(),
        }
    }

    /// The id of its burning.
    pub(crate) fn aflame_id(self) -> DeclaredName {
        DeclaredName::new(&self.aflame_name()).expect("its conversion checked its name")
    }

    /// The name of its burning, `aflame_<damage>_<every_ms>_<duration_ms>_<burned_ms>`, 0 for
    /// none, then `_` and its spread's name, if it spreads.
    fn aflame_name(self) -> String {
        let (amount, every_ms) = self
            .damage
            .map_or((0, 0), |damage| (damage.amount, damage.every_ms));
        let burned_ms = self.burned_ms.unwrap_or(0);
        let spread = self
            .spread
            .map_or_else(String::new, |spread| format!("_{}", spread.name()));
        format!(
            "aflame_{amount}_{every_ms}_{duration_ms}_{burned_ms}{spread}",
            duration_ms = self.duration_ms
        )
    }

    /// How its burning spreads, if it does.
    pub(crate) const fn spread(self) -> Option<FireSpread> {
        self.spread
    }

    /// Its burning: the tag `aflame` for its duration, whose interval casts its damage, or, for an
    /// object of no damage, `burned` once its burned delay passed, as `FlammableUpdate::update`
    /// burns an object then, and whose start starts its spread.
    pub(crate) fn aflame(self, names: &RulesNames) -> ImportedModifier {
        let ms = |ms: u64| Number::from(i64::try_from(ms).expect("a time of an `Int` of frames"));
        let interval = match (self.damage, self.burned_ms) {
            (Some(damage), _) => Some((damage.every_ms, Self::burn_id(damage.amount))),
            (None, Some(burned_ms)) => Some((burned_ms, Self::burn_out_id())),
            (None, None) => None,
        };
        ImportedModifier {
            duration_ms: Some(ms(self.duration_ms)),
            interval_ms: interval.as_ref().map(|&(every_ms, _)| ms(every_ms)),
            interval_action: interval.map(|(_, action)| action),
            start_action: self.spread.map(FireSpread::start_id),
            tags: vec![names.aflame.clone()],
            ..ImportedModifier::default()
        }
    }

    /// Whether it is ever burned, by its burning's interval or at once.
    pub(crate) const fn burns_out(self) -> bool {
        self.burned_ms.is_some()
    }

    /// The action its burning's interval casts and its table, if any: its damage of `FLAME`, at
    /// the burning unit, which its armor takes, as `FlammableUpdate::doAflameDamage` deals it; or,
    /// of no damage, `burned`, from the burning's source.
    pub(crate) fn interval_action(self, names: &RulesNames) -> Option<(DeclaredName, TomlTable)> {
        let keys = ActionKeys::new(Targeting::Unit(vec![FilterData::all()]));
        let mut table = keys.table(&IntervalActionData {});
        let (id, list) = match (self.damage, self.burned_ms) {
            (Some(damage), _) => {
                let amount = Number::from(i64::from(damage.amount));
                let effect = DamageEffect::new(amount, DamageType::Flame, DeathType::Burned);
                (Self::burn_id(damage.amount), effect.list())
            }
            (None, Some(_)) => {
                let effect = ModifierEffect {
                    modifier: ModifierRef { id: &names.burned },
                };
                (Self::burn_out_id(), TomlValue::of(&[effect]))
            }
            (None, None) => return None,
        };
        ListHook::OnResolve.insert(&mut table, list);
        Some((id, table))
    }

    /// The modifier that burns a unit out: the tag `burned`, for good.
    pub(crate) fn burned(names: &RulesNames) -> ImportedModifier {
        ImportedModifier::tagged(&names.burned)
    }

    /// The id of the action of a burning's damage of `amount`.
    fn burn_id(amount: i32) -> DeclaredName {
        DeclaredName::new(&format!("burn_{amount}")).expect("a short name")
    }

    /// The id of the action that burns a unit out.
    fn burn_out_id() -> DeclaredName {
        DeclaredName::new("burn_out").expect("a short name")
    }
}
