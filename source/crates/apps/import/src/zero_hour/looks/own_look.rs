use campfire_client_files::OwnCondition;
use campfire_common::DeclaredName;

use crate::zero_hour::format::look_conditions::LookConditions;
use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::modifiers::mode_modifiers::{ModeModifiers, ModifierClash, ModifierSource};
use crate::zero_hour::rules::rules_names::RulesNames;

/// A placed unit's own night and snow, which its look draws in whatever the map's, by a modifier
/// of a tag of each way it departs from the map's: its own night, its own day, its own snow and
/// its own clear weather (campaign.md, A map's object draws its own night and snow).
#[derive(Debug)]
pub(crate) struct OwnLook;

impl OwnLook {
    /// The tags of a unit's own night, which its look's `night` holds whatever the map holds,
    /// and of its own day, which it lacks.
    pub(crate) fn night(names: &RulesNames) -> OwnCondition {
        OwnCondition {
            held: names.own_night.clone(),
            lacked: names.own_day.clone(),
        }
    }

    /// The tags of a unit's own snow and of its own clear weather.
    pub(crate) fn snow(names: &RulesNames) -> OwnCondition {
        OwnCondition {
            held: names.own_snow.clone(),
            lacked: names.own_clear.clone(),
        }
    }

    /// The modifiers of a unit that draws in `own` on a map of `map`, each of a way they differ.
    pub(crate) fn modifiers(
        own: LookConditions,
        map: LookConditions,
        names: &RulesNames,
    ) -> impl Iterator<Item = DeclaredName> {
        let ways = [
            (own.night, map.night, Self::night(names)),
            (own.snow, map.snow, Self::snow(names)),
        ];
        let differs = ways.into_iter().filter(|&(own, map, _)| own != map);
        differs.map(|(own, _, condition)| {
            if own {
                condition.held
            } else {
                condition.lacked
            }
        })
    }

    /// Gives the mode the modifier of each tag, of the tag's name.
    pub(crate) fn declare(
        modifiers: &mut ModeModifiers,
        names: &RulesNames,
    ) -> Result<(), ModifierClash> {
        for tag in [
            &names.own_night,
            &names.own_day,
            &names.own_snow,
            &names.own_clear,
        ] {
            let modifier = ImportedModifier::tagged(tag);
            modifiers.insert(ModifierSource::MapScript, tag.clone(), modifier)?;
        }
        Ok(())
    }
}
