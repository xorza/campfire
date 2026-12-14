use campfire_common::DeclaredName;
use campfire_values::Number;
use campfire_vision::SpyData;

use crate::zero_hour::error::NameError;
use crate::zero_hour::format::ini::object_ini::ini_spy_vision::IniSpyVision;
use crate::zero_hour::loss::upgrade_drop_cause::UpgradeDropCause;
use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::rules::game_time;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::stages::upgrade_import::{
    AppliedModifier, NamedModifier, NamedStart, StartEffect, UpgradeImport,
};
use crate::zero_hour::types::spy_filters;

/// A `SpyVisionUpdate` its upgrade turns on (other-powers.md, A satellite hack is its upgrade's
/// spy): its object spies while it holds the tag `<first trigger>_spy`, which its upgrade's
/// modifier gives for good, or its start gives for a time by the modifier `<tag>_on`, and, of a
/// `SelfPowered` one, the modifier `<tag>_off` for a time once that runs out, whose own end gives
/// `<tag>_on` again, each by a start action of its modifier's name, as `upgradeImplementation`
/// turns it on for its `SelfPoweredDuration` and `update` sleeps its `SelfPoweredInterval` off.
#[derive(Debug, Clone)]
pub(super) struct UpgradeSpy {
    tag: DeclaredName,
    on: DeclaredName,
    off: DeclaredName,
    timed: Option<SpyTimes>,
}

/// How long a timed spy stays on, and off before it turns on again, none for once.
#[derive(Debug, Clone, Copy)]
struct SpyTimes {
    on_ms: u64,
    off_ms: Option<u64>,
}

impl UpgradeSpy {
    /// The spy of `spy`, an upgrade's module of the first trigger `first`: for good of a
    /// `SelfPoweredDuration` of 0, which `activateSpyVision` holds forever, or of a `SelfPowered`
    /// one of a `SelfPoweredInterval` of 0, which turns on again the frame it turns off.
    pub(super) fn of(spy: &IniSpyVision, first: &str) -> Result<Self, UpgradeDropCause> {
        let named =
            |name: Result<DeclaredName, NameError>| name.map_err(|_| UpgradeDropCause::LongName);
        let tag = named(ImportName::latin(first).suffixed("spy"))?;
        let suffixed = |suffix| named(ImportName::of(tag.as_str().as_bytes()).suffixed(suffix));
        let (on, off) = (suffixed("on")?, suffixed("off")?);
        let ms = |ms| game_time::of_duration(ms).map_err(|_| UpgradeDropCause::BadNumber);
        let (on_ms, off_ms) = (ms(spy.duration_ms)?, ms(spy.interval_ms)?);
        let forever = on_ms == 0 || (spy.self_powered && off_ms == 0);
        let timed = (!forever).then(|| SpyTimes {
            on_ms,
            off_ms: spy.self_powered.then_some(off_ms),
        });
        Ok(Self {
            tag,
            on,
            off,
            timed,
        })
    }

    /// The spies its object holds by its tag, of `spy`'s kinds; `Kinds` for a kind the import does
    /// not read or of no tag.
    pub(super) fn spies(
        &self,
        names: &RulesNames,
        spy: &IniSpyVision,
    ) -> Result<Vec<SpyData>, UpgradeDropCause> {
        spy_filters::of(names, spy.kinds, &self.tag).ok_or(UpgradeDropCause::Kinds)
    }

    /// Its upgrade's modifier: of its tag for good, else of nothing, its start giving it.
    pub(super) fn effect(&self) -> ImportedModifier {
        match self.timed {
            None => ImportedModifier::tagged(&self.tag),
            Some(_) => ImportedModifier::default(),
        }
    }

    /// The effect of its upgrade's start: of a timed spy, its modifier on, for its time.
    pub(super) fn start(&self) -> Option<StartEffect> {
        let times = self.timed?;
        Some(self.turn_on(times))
    }

    /// The start actions its modifiers cast as they run out: of a timed spy that turns itself on
    /// again, the one that turns it off, and the one that turns it on.
    pub(super) fn starts(&self) -> Vec<NamedStart> {
        let Some(
            times @ SpyTimes {
                off_ms: Some(off_ms),
                ..
            },
        ) = self.timed
        else {
            return Vec::new();
        };
        let off = StartEffect::Modifier(AppliedModifier {
            id: self.off.clone(),
            duration_ms: Some(Self::ms(off_ms)),
        });
        vec![
            NamedStart {
                id: self.off.clone(),
                table: UpgradeImport::start(&[off]),
            },
            NamedStart {
                id: self.on.clone(),
                table: UpgradeImport::start(&[self.turn_on(times)]),
            },
        ]
    }

    /// The modifiers of a timed spy: on, of its tag, which turns it off as it runs out when it
    /// turns itself on again, and off, which turns it on as it runs out.
    pub(super) fn modifiers(&self) -> Vec<NamedModifier> {
        let Some(SpyTimes { off_ms, .. }) = self.timed else {
            return Vec::new();
        };
        let on = NamedModifier {
            name: self.on.clone(),
            effect: ImportedModifier {
                expire_action: off_ms.map(|_| self.off.clone()),
                ..ImportedModifier::tagged(&self.tag)
            },
        };
        let off = NamedModifier {
            name: self.off.clone(),
            effect: ImportedModifier {
                expire_action: Some(self.on.clone()),
                ..ImportedModifier::default()
            },
        };
        match off_ms {
            Some(_) => vec![on, off],
            None => vec![on],
        }
    }

    /// The effect that turns it on for its time.
    fn turn_on(&self, times: SpyTimes) -> StartEffect {
        StartEffect::Modifier(AppliedModifier {
            id: self.on.clone(),
            duration_ms: Some(Self::ms(times.on_ms)),
        })
    }

    /// The number of `ms`, a time the game counts in its frames.
    fn ms(ms: u64) -> Number {
        Number::from(i64::try_from(ms).expect("a time of the game's frames"))
    }
}
