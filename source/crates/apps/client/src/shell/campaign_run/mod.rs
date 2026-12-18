use std::ffi::OsString;

use campfire_common::MapName;
use campfire_mode::OptionValue;

use crate::command_line::ShellArgs;
use crate::own_result::OwnResult;

/// A campaign the shell plays: the maps of its missions, the place of the one it plays, and the
/// mode's option at the value the player picked it at (campaign.md, A campaign is the shell's list
/// of missions).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CampaignRun {
    missions: Vec<MapName>,
    at: usize,
    option: OptionValue,
}

impl CampaignRun {
    /// The run of `missions` from the first, at `option`.
    pub(crate) fn new(missions: Vec<MapName>, option: OptionValue) -> Self {
        assert!(!missions.is_empty(), "a campaign holds a mission");
        Self {
            missions,
            at: 0,
            option,
        }
    }

    /// The command line that plays its mission, of the mode and in the data directory of `args`:
    /// a local match on the mission's map at its option, which writes its outcome for the shell
    /// (02-engine-core.md, A session starts by its command line).
    pub(crate) fn line(&self, args: &ShellArgs) -> Vec<OsString> {
        let OptionValue { name, value } = &self.option;
        vec![
            "local".into(),
            "--data".into(),
            args.data.clone().into(),
            "--map".into(),
            self.missions[self.at].to_string().into(),
            "--option".into(),
            format!("{name}={value}").into(),
            "--outcome".into(),
            "stdout".into(),
            args.mode.clone().into(),
        ]
    }

    /// The run of its next mission once its own ended in `outcome`: none but of a victory, and
    /// none after its last, as the original's score screen continues to the next mission
    /// (`CampaignManager::gotoNextMission`).
    pub(crate) fn after(self, outcome: Option<OwnResult>) -> Option<Self> {
        let at = self.at + 1;
        (outcome == Some(OwnResult::Victory) && at < self.missions.len())
            .then_some(Self { at, ..self })
    }
}

#[cfg(test)]
mod tests;
