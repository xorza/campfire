use std::num::NonZeroU32;

use campfire_actions::{ActionKeys, ListHook, Targeting};
use campfire_codec::{TomlTable, TomlValue};
use campfire_common::DeclaredName;
use campfire_stats::{StartActionData, UpgradeData};
use campfire_values::{FilterData, Share};
use serde::Serialize;

use crate::zero_hour::format::game_float;
use crate::zero_hour::loss::power_drop_cause::PowerDropCause;
use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::stages::production_import::{ImportedAction, MadeSection};

/// The start action of a `CashBountyPower`'s modifier, which raises its player's bounty share to
/// `share` (04-capabilities/games.md, A bounty is its center's upgrade).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct CashBounty {
    pub(super) share: Share,
}

/// A `CashBountyPower` converted: the start action that raises its player's share, by its id;
/// the modifier that runs it, and the entry of its center's type that holds that modifier, both
/// of the action's name; and the science whose perk triggers the entry.
#[derive(Debug)]
pub(super) struct ConvertedBounty {
    pub(super) id: DeclaredName,
    pub(super) action: ImportedAction,
    pub(super) modifier: ImportedModifier,
    pub(super) entry: UpgradeData,
    pub(super) science: String,
}

impl CashBounty {
    /// Its table under `[actions]`: `keys`, a start action's section, and its raise of its
    /// carrier's player's share.
    pub(super) fn table(self, keys: &ActionKeys) -> TomlTable {
        #[derive(Debug, Serialize)]
        struct Raised {
            bounty_share: Raise,
        }
        #[derive(Debug, Serialize)]
        struct Raise {
            share: Share,
        }
        let mut table = keys.table(&StartActionData {});
        let raised = Raised {
            bounty_share: Raise { share: self.share },
        };
        ListHook::OnResolve.insert(&mut table, TomlValue::of(&[raised]));
        table
    }

    /// Converts the `CashBountyPower` of the power `power` and the bounty `share` to an entry of
    /// its center's type, `bounty_<power>`, triggered by the perk of the power's science, whose
    /// modifier's start raises its player's share to the decimal its data wrote, as
    /// `onObjectCreated` raises it for a center of a player of the science and
    /// `onSpecialPowerCreation` for each center of a player who learns it; none for a power of no
    /// science, which raises nothing. `NoPower` for a power no file defines, `Bounty` for a share
    /// below 0 %, past 100 % or of more than seven decimals, and `LongName` for a name past a declared
    /// name's bytes.
    pub(super) fn convert(
        rules: &ZeroHourRules,
        power: &str,
        share: f32,
    ) -> Result<Option<ConvertedBounty>, PowerDropCause> {
        let template = rules.powers.named(power).ok_or(PowerDropCause::NoPower)?;
        let Some(science) = template.science.as_deref() else {
            return Ok(None);
        };
        let share = game_float::to_written_share(share).ok_or(PowerDropCause::Bounty)?;
        let long = |_| PowerDropCause::LongName;
        let id = ImportName::latin(power).id("bounty").map_err(long)?;
        let perk = ImportName::latin(science).declared().map_err(long)?;
        Ok(Some(ConvertedBounty {
            action: ImportedAction {
                keys: ActionKeys::new(Targeting::Unit(vec![FilterData::all()])),
                made: MadeSection::Bounty(Self { share }),
            },
            modifier: ImportedModifier {
                start_action: Some(id.clone()),
                ..ImportedModifier::default()
            },
            entry: UpgradeData {
                triggers: vec![perk],
                all: false,
                sources: NonZeroU32::MIN,
                conflicts: Vec::new(),
                when: None,
                below: None,
                stays: false,
                modifier: id.clone(),
            },
            science: science.to_owned(),
            id,
        }))
    }
}
