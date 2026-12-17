use std::num::NonZeroU8;

use campfire_orders::ModeBeaconPatch;

use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::ini::object_ini::ini_beacon_pulse::IniBeaconPulse;
use crate::zero_hour::loss::import_loss::ImportLoss;
use crate::zero_hour::loss::loss_log::LossLog;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::types::import_names::ImportNames;

/// The mode's beacons of the install (04-capabilities/control.md, Beacons): the mode's `[beacons]`,
/// the object the playable player templates name, `BeaconName`, a unit type of the mode, and
/// `MaxBeaconsPerPlayer`; and the radar pulse of that object, its `BeaconClientUpdate`, none of an
/// object of none.
#[derive(Debug)]
pub(crate) struct BeaconImport {
    pub(crate) patch: ModeBeaconPatch,
    pub(crate) pulse: Option<IniBeaconPulse>,
}

impl BeaconImport {
    /// The mode's beacons of `rules`, its beacon a unit type `names` takes: the first playable
    /// template's beacon, each other one a loss in `losses`, as the mode holds one; none when the
    /// install's most is 0 or no playable template names a beacon, as `onPlaceBeacon` places
    /// none. An error for a beacon that is no object, or that gives no unit type.
    pub(crate) fn of<'r>(
        rules: &'r ZeroHourRules,
        names: &mut ImportNames<'r>,
        losses: &mut LossLog,
    ) -> Result<Option<Self>, ZeroHourError> {
        let Some(most) = NonZeroU8::new(rules.multiplayer.max_beacons()) else {
            return Ok(None);
        };
        let mut named = (rules.templates.playable())
            .filter_map(|(template, read)| Some((template, read.beacon.as_deref()?)));
        let Some((_, beacon)) = named.next() else {
            return Ok(None);
        };
        // `findTemplate` finds an object by the name of its case.
        for (template, other) in named.filter(|&(_, other)| other != beacon) {
            losses.drop(ImportLoss::Beacon {
                template: template.to_owned(),
                beacon: other.to_owned(),
            });
        }
        let object = (rules.objects.named(beacon))
            .ok_or_else(|| ZeroHourError::NoBeaconObject(beacon.to_owned()))?;
        let typed = names
            .unit_type(object, rules)
            .map_err(|error| ZeroHourError::BeaconType {
                object: object.name.clone(),
                error,
            })?;
        let patch = ModeBeaconPatch {
            unit: Some(typed.name.declared().clone()),
            most: Some(most),
        };
        Ok(Some(Self {
            patch,
            pulse: object.beacon_pulse(),
        }))
    }
}

#[cfg(test)]
mod tests;
