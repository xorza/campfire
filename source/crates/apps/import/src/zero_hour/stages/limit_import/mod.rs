use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use campfire_common::DeclaredName;
use campfire_production::{LimitData, TypeLimitData};

use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::ini::object_ini::ini_build::IniLimit;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::types::import_names::ProjectileNames;
use crate::zero_hour::types::stores::Stores;

/// Zero Hour's limits of how many units of a type a player holds at once
/// (04-capabilities/production.md, A type may be limited): the mode's `[limits]`, one for each
/// `MaxSimultaneousLinkKey` and one for each other type of a `MaxSimultaneousOfType`, which counts
/// it alone, as `Player::canBuildMoreOfType` counts the objects of its template or of its link key;
/// and each type's `limit`, given to the additions. A `DeterminedBySuperweaponRestriction` is the
/// option `superweapon_limit`, of 0, no limit, or 1, the session's `getSuperweaponRestriction`,
/// which skirmish sets to 0.
#[derive(Debug, Default)]
pub(crate) struct LimitImport {
    pub(crate) limits: BTreeMap<DeclaredName, LimitData>,
}

impl LimitImport {
    /// The option of a `DeterminedBySuperweaponRestriction`.
    pub(crate) const SUPERWEAPONS: &str = "superweapon_limit";

    /// The limits of the types of `names`, each type's given to the additions of `stores`; an
    /// error for a key whose types' limits differ, as the engine holds one limit a key, and for a
    /// link key that is no declared name.
    pub(crate) fn of(
        names: &ProjectileNames<'_>,
        stores: &mut Stores,
    ) -> Result<Self, ZeroHourError> {
        let mut limits = BTreeMap::new();
        for named in names.types() {
            let build = named.object.build();
            let key = match &build.link_key {
                Some(link) => ImportName::latin(link).declared()?,
                None if build.limit.is_some() => named.name.declared().clone(),
                None => continue,
            };
            let limit = build.limit.map(|limit| match limit {
                IniLimit::Count(count) => LimitData::Count(count),
                IniLimit::Superweapons => LimitData::Option(
                    DeclaredName::new(Self::SUPERWEAPONS).expect("the option's name is a name"),
                ),
            });
            // A type of a link key and no limit of its own would count against its key's and
            // build past it, which no key of the engine's holds.
            let limit = limit.ok_or_else(|| ZeroHourError::Limit(key.clone()))?;
            match limits.entry(key.clone()) {
                Entry::Vacant(vacant) => {
                    vacant.insert(limit);
                }
                Entry::Occupied(held) if *held.get() == limit => {}
                Entry::Occupied(_) => return Err(ZeroHourError::Limit(key)),
            }
            stores.additions.type_mut(named.name).limit = Some(TypeLimitData(key));
        }
        Ok(Self { limits })
    }

    /// Whether a limit is the option `SUPERWEAPONS`, which the mode then offers.
    pub(crate) fn optioned(&self) -> bool {
        (self.limits.values()).any(|limit| matches!(limit, LimitData::Option(_)))
    }
}

#[cfg(test)]
mod tests;
