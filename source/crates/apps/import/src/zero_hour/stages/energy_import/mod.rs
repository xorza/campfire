use std::collections::BTreeSet;

use campfire_actions::ActionKind;
use campfire_common::DeclaredName;
use campfire_production::{EmptyPower, ModePowerPatch, PowerSpeed, PowerSpeedData};
use campfire_values::{FilterData, FilterTag, RelationSet, Share};

use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::game_float;
use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::modifiers::mode_modifiers::ModifierSource;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::types::import_names::ProjectileNames;
use crate::zero_hour::types::stores::Stores;

/// Zero Hour's power (04-capabilities/production.md, Power is production's): the mode's `[power]`
/// of the speed of a short player's production, of `GameData.ini`'s low-energy fields, over the
/// rules package's stat and shortage, as `ThingTemplate::calcTimeToBuild` slows a unit's and a
/// structure's time and not an upgrade's, and a player of no power and no use has a share of none
/// (`Energy::getEnergySupplyRatio`); and the types whose objects give power, which its bots build
/// while short. It gives the mode the modifier a short player holds, on its powered units, which
/// gives them the tag `disabled`, as `Player::onPowerBrownOutChange` disables each object of
/// `KindOf = POWERED` (09-zero-hour.md, A disabled unit is the rules package's), the mode's own
/// as a rules package holds no modifier.
#[derive(Debug, Default)]
pub(crate) struct EnergyImport {
    pub(crate) power: ModePowerPatch,
    pub(crate) plants: BTreeSet<DeclaredName>,
}

impl EnergyImport {
    /// The original's speed of a short player whose rate is none: 0.01.
    const FLOOR: Share = Share::billionths(10_000_000).expect("0.01 is a share");

    /// The power of the low-energy speed of `rules`' game data, of its names' tags, and of the
    /// types of `names`, the shortage's modifier given to the modifiers of `stores`; an error for
    /// a speed the engine holds none of.
    pub(crate) fn of(
        rules: &ZeroHourRules,
        names: &ProjectileNames<'_>,
        stores: &mut Stores,
    ) -> Result<Self, ZeroHourError> {
        let low = rules.game_data.low_energy;
        let types = names.types();
        let names = &rules.names;
        let share = |value: f32| game_float::to_share(value).ok_or(ZeroHourError::LowEnergy);
        // A speed of none is the original's floor of 0.01 (`calcTimeToBuild`), and a `min` past
        // the `max` is the `max`, which `min` then gives every short player, as the original's.
        let floor = |share: Share| if share.is_zero() { Self::FLOOR } else { share };
        let max = floor(share(low.max)?);
        let min = floor(share(low.min)?).min(max);
        let speed = PowerSpeedData {
            penalty: share(low.penalty)?,
            min,
            max,
            empty: EmptyPower::None,
            slows: vec![ActionKind::Train, ActionKind::Build],
        };
        PowerSpeed::new(&speed).map_err(|_| ZeroHourError::LowEnergy)?;
        let plants = types
            .filter(|named| named.object.energy() > 0)
            .map(|named| named.name.declared().clone())
            .collect();
        let powered = FilterTag {
            name: names.powered.clone(),
            negated: false,
        };
        let shortage = ImportedModifier {
            affects: Some(FilterData {
                relations: RelationSet::Allies,
                tags: vec![powered],
            }),
            ..ImportedModifier::tagged(&names.disabled)
        };
        let short = names.underpowered.clone();
        (stores.modifiers).insert(ModifierSource::Shortage, short, shortage)?;
        Ok(Self {
            power: ModePowerPatch {
                stat: None,
                short: Some(names.underpowered.clone()),
                speed: Some(speed),
            },
            plants,
        })
    }
}

#[cfg(test)]
mod tests;
