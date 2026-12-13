use campfire_values::Number;

use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::stages::upgrade_import::{
    AppliedModifier, NamedModifier, NamedStart, StartEffect, UpgradeImport,
};
use crate::zero_hour::types::upgrade_tag;

/// A plant's rods, which extend as its `PowerPlantUpgrade` comes, for its `RodsExtendTime` in
/// milliseconds (upgrades-left.md, The rods extend for a time): its upgrade's start gives the
/// modifier of the extending tag for that time, whose expiry gives the modifier of the extended
/// tag for good, each modifier and the expiry's action named after its tag, as
/// `PowerPlantUpdate::extendRods` sets `POWER_PLANT_UPGRADING` and its `update` swaps it for
/// `POWER_PLANT_UPGRADED`.
#[derive(Debug, Clone, Copy)]
pub(super) struct PlantRods {
    ms: u32,
}

impl PlantRods {
    pub(super) const fn new(ms: u32) -> Self {
        Self { ms }
    }

    /// The effect of its upgrade's start: the extending modifier, for its time.
    pub(super) fn extend(self) -> StartEffect<'static> {
        StartEffect::Modifier(AppliedModifier {
            id: upgrade_tag::extending(),
            duration_ms: Some(Number::from(i64::from(self.ms))),
        })
    }

    /// The action the extending modifier casts as it runs out: the extended modifier, for good.
    pub(super) fn expire() -> NamedStart {
        let extended = AppliedModifier {
            id: upgrade_tag::extended(),
            duration_ms: None,
        };
        NamedStart {
            id: upgrade_tag::extended(),
            table: UpgradeImport::start(&[StartEffect::Modifier(extended)]),
        }
    }

    /// The extending modifier, of its tag, which casts the expiry's action as it runs out, and
    /// the extended modifier, of its tag.
    pub(super) fn modifiers() -> [NamedModifier; 2] {
        let [extending, extended] = [upgrade_tag::extending(), upgrade_tag::extended()];
        [
            NamedModifier {
                name: extending.clone(),
                effect: ImportedModifier {
                    expire_action: Some(extended.clone()),
                    ..ImportedModifier::tagged(&extending)
                },
            },
            NamedModifier {
                name: extended.clone(),
                effect: ImportedModifier::tagged(&extended),
            },
        ]
    }
}
