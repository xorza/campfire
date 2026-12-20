use campfire_common::DeclaredName;
use campfire_mode::ListEntry;
use serde::Serialize;

use crate::zero_hour::format::map::map_object::object_state::PanelFlag;
use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::modifiers::mode_modifiers::{ModeModifiers, ModifierClash, ModifierSource};
use crate::zero_hour::rules::rules_names::RulesNames;

/// The modifier a unit holds while a panel flag of its own is `when` (campaign.md, A panel flag is
/// a modifier); and the one a script's `NAMED_SET_STEALTH_ENABLED` gives, which every stealth
/// requires the lack of (campaign.md, A script's stealth is a modifier).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct FlagModifier {
    pub(crate) modifier: &'static str,
    pub(crate) when: bool,
}

impl FlagModifier {
    const FLAGS: [PanelFlag; 6] = [
        PanelFlag::Enabled,
        PanelFlag::Powered,
        PanelFlag::Indestructible,
        PanelFlag::Selectable,
        PanelFlag::Targetable,
        PanelFlag::Recruitable,
    ];

    /// The modifier of `flag`; none of one the game reads nowhere, as a sale asks no
    /// `OBJECT_STATUS_SCRIPT_UNSELLABLE`.
    pub(crate) const fn of(flag: PanelFlag) -> Option<Self> {
        let (modifier, when) = match flag {
            PanelFlag::Enabled => ("script_disabled", false),
            PanelFlag::Powered => ("script_unpowered", false),
            PanelFlag::Indestructible => ("indestructible", true),
            PanelFlag::Selectable => ("unselectable", false),
            PanelFlag::Targetable => ("targetable", true),
            PanelFlag::Recruitable => ("unrecruitable", false),
            PanelFlag::Unsellable => return None,
        };
        Some(Self { modifier, when })
    }

    /// Its modifier's name.
    fn name(self) -> DeclaredName {
        DeclaredName::new(self.modifier).expect("a flag's modifier is a declared name")
    }

    /// The names of the modifiers a unit of `flags`, each with its value, holds as it spawns.
    pub(crate) fn held(flags: impl IntoIterator<Item = (PanelFlag, bool)>) -> Vec<ListEntry> {
        let held = flags
            .into_iter()
            .filter_map(|(flag, value)| Self::of(flag).filter(|modifier| modifier.when == value));
        held.map(|held| ListEntry::Name(held.name())).collect()
    }

    /// Gives the mode each flag's modifier, of a tag of its own, or of `names`' of a disabled unit
    /// for one that is off or has no power, and the stealth's, of `names`' tag of its name.
    pub(crate) fn declare(
        modifiers: &mut ModeModifiers,
        names: &RulesNames,
    ) -> Result<(), ModifierClash> {
        for flag in Self::FLAGS {
            let held = Self::of(flag).expect("a flag of a modifier").name();
            let tag = match flag {
                PanelFlag::Enabled | PanelFlag::Powered => &names.disabled,
                _ => &held,
            };
            let modifier = ImportedModifier::tagged(tag);
            modifiers.insert(ModifierSource::MapScript, held, modifier)?;
        }
        let unstealthed = ImportedModifier::tagged(&names.unstealthed);
        modifiers.insert(
            ModifierSource::MapScript,
            names.unstealthed.clone(),
            unstealthed,
        )?;
        Ok(())
    }
}
