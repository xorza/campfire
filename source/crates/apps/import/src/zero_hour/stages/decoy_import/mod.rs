use std::num::{NonZeroU8, NonZeroU32};

use campfire_common::DeclaredName;
use campfire_projectiles::DecoysData;
use campfire_values::{FilterTag, TagFilterData};

use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::object_ini::ini_countermeasures::IniCountermeasures;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::format::ini::object_ini::ini_upgrade_module::{
    IniUpgradeModule, UpgradeEffect,
};
use crate::zero_hour::loss::decoy_drop_cause::DecoyDropCause;
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::rules::game_time;
use crate::zero_hour::rules::type_name::TypeName;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::types::import_names::{NamedType, ProjectileNames};
use crate::zero_hour::types::stores::Stores;
use crate::zero_hour::types::upgrade_tag;

/// Zero Hour's countermeasures (projectiles-that-can-be-shot.md, A type may throw decoys). It
/// gives each type of a `CountermeasuresBehavior` its `decoys`, of its flare's type, which joins
/// the types, and writes the modules it drops, by their object's name, to the losses.
#[derive(Debug)]
pub(crate) struct DecoyImport;

impl DecoyImport {
    /// Converts the countermeasures of the types of `names`, the projectiles aside, into the
    /// additions of `stores`, the type of each flare they throw made in `names`. An error for a
    /// flare's name another object took.
    pub(crate) fn convert<'r>(
        rules: &'r ZeroHourRules,
        names: &mut ProjectileNames<'r>,
        stores: &mut Stores,
    ) -> Result<(), ZeroHourError> {
        let throwers: Vec<(TypeName, &'r IniObject)> = names
            .types()
            .filter(|named| !named.imported.is_projectile())
            .map(|NamedType { name, object, .. }| (name.clone(), object))
            .collect();
        for (name, object) in throwers {
            for module in object.upgrades() {
                let UpgradeEffect::Countermeasures(countermeasures) = &module.effect else {
                    continue;
                };
                let flare =
                    (countermeasures.flare.as_deref()).and_then(|flare| rules.objects.named(flare));
                let Some(flare) = flare else {
                    stores
                        .losses
                        .drop(Dropped::of(&object.name, DecoyDropCause::NoFlare));
                    continue;
                };
                match Self::decoys(rules, module, countermeasures, flare) {
                    Ok(decoys) => {
                        names.decoy(flare, &rules.names)?;
                        stores.additions.type_mut(&name).decoys = Some(decoys);
                    }
                    Err(cause) => stores.losses.drop(Dropped::of(&object.name, cause)),
                }
            }
        }
        Ok(())
    }

    /// The decoys of `countermeasures`, of `module`, which throw `flare`: of the flare's type,
    /// living its `LifetimeUpdate`'s one time; each time of the game's frames; those of a small
    /// missile drawn, while the tag of the module's first trigger holds, which its upgrade's
    /// module gives; thrown while their thrower is in the air, by the tags of `rules`
    /// (projectiles-that-can-be-shot.md, A type may throw decoys). Why the import drops it.
    fn decoys(
        rules: &ZeroHourRules,
        module: &IniUpgradeModule,
        countermeasures: &IniCountermeasures,
        flare: &IniObject,
    ) -> Result<DecoysData, DecoyDropCause> {
        let known = |name: &String| rules.upgrades.get(name).is_some();
        if module.triggers.is_empty() || !module.triggers.iter().all(known) {
            return Err(DecoyDropCause::Trigger);
        }
        let when = upgrade_tag::of(module)
            .ok()
            .flatten()
            .ok_or(DecoyDropCause::Trigger)?;
        let unit = TypeName::of(flare).map_err(|_| DecoyDropCause::NoFlare)?;
        let life = match flare.lifetime_ms() {
            Some([least, most]) if least == most => least,
            _ => return Err(DecoyDropCause::FlareLife),
        };
        let ms = |ms: f32| {
            (game_time::of_duration(ms).ok())
                .and_then(|ms| u32::try_from(ms).ok())
                .ok_or(DecoyDropCause::BadNumber)
        };
        let some_ms = |time: f32| NonZeroU32::new(ms(time)?).ok_or(DecoyDropCause::BadNumber);
        let count = |count: i32| {
            (u8::try_from(count).ok())
                .and_then(NonZeroU8::new)
                .ok_or(DecoyDropCause::BadNumber)
        };
        let evasion = countermeasures.evasion;
        let chance = ((0.0..=1.0).contains(&evasion))
            .then(|| game_float::to_num(evasion).ok())
            .flatten()
            .ok_or(DecoyDropCause::BadNumber)?;
        let names = &rules.names;
        Ok(DecoysData {
            unit: unit.declared().clone(),
            life_ms: some_ms(life)?.get(),
            volley: count(countermeasures.volley_size)?,
            volleys: count(countermeasures.volleys)?,
            every_ms: some_ms(countermeasures.between_ms)?.get(),
            latency_ms: ms(countermeasures.latency_ms)?,
            reload_ms: NonZeroU32::new(ms(countermeasures.reload_ms)?),
            chance,
            delay_ms: ms(countermeasures.decoy_delay_ms)?,
            fools: Self::tagged(names.small_missile.clone()),
            when: Some(Self::tagged(when)),
            throw_when: Some(Self::tagged(names.air_target.clone())),
        })
    }

    /// The filter of the units that hold `tag`.
    fn tagged(tag: DeclaredName) -> TagFilterData {
        TagFilterData::new([FilterTag {
            name: tag,
            negated: false,
        }])
    }
}

#[cfg(test)]
mod tests;
