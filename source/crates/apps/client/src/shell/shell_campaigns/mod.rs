use bevy::ecs::resource::Resource;
use campfire_client_files::ShellCampaign;
use campfire_common::MapName;
use campfire_mode::{ModeData, OptionValue};

use crate::error::{SetupBindError, ShellLoadError};
use crate::shell::campaign_run::CampaignRun;

/// The campaigns of the shell's file, each mission's map one of the mode's, and the place of the
/// one its menu picked, none before a pick (campaign.md, A campaign is the shell's list of
/// missions).
#[derive(Resource, Debug)]
pub(crate) struct ShellCampaigns {
    campaigns: Vec<ShellCampaign>,
    picked: Option<usize>,
}

impl ShellCampaigns {
    /// The `campaigns` of a mode of the maps `maps` and the data `data`, which its buttons play at
    /// the options' values `plays`; an error for a mission of a map the mode lacks, and for an
    /// option of `plays`, or its value, the mode does not offer.
    pub(crate) fn of(
        campaigns: &[ShellCampaign],
        plays: &[OptionValue],
        maps: &[MapName],
        data: &ModeData,
    ) -> Result<Self, ShellLoadError> {
        let missions = campaigns.iter().flat_map(|campaign| &campaign.missions);
        if let Some(lost) = missions.into_iter().find(|mission| !maps.contains(mission)) {
            return Err(ShellLoadError::CampaignMap(lost.clone()));
        }
        for OptionValue { name, value } in plays {
            let offered = (data.options.get(name))
                .ok_or_else(|| ShellLoadError::Campaign(SetupBindError::Option(name.clone())))?;
            if !offered.values().contains(value) {
                return Err(ShellLoadError::Campaign(SetupBindError::OptionValue {
                    option: name.clone(),
                    value: *value,
                }));
            }
        }
        Ok(Self {
            campaigns: campaigns.to_vec(),
            picked: None,
        })
    }

    /// Picks the campaign at `at`.
    pub(crate) fn pick(&mut self, at: usize) {
        assert!(
            at < self.campaigns.len(),
            "a pick of one of the shell's campaigns"
        );
        self.picked = Some(at);
    }

    /// The run of the picked campaign from its first mission at `option`; none before a pick.
    pub(crate) fn run(&self, option: OptionValue) -> Option<CampaignRun> {
        let campaign = &self.campaigns[self.picked?];
        Some(CampaignRun::new(campaign.missions.clone(), option))
    }
}

#[cfg(test)]
mod tests;
