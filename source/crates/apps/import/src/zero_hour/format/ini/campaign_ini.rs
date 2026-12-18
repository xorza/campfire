use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniText;

/// What the import reads of Zero Hour's `Campaign.ini`: each `Campaign` block, by its name folded
/// to lowercase, as `CampaignManager::setCampaign` finds one, the first of a name kept, with the
/// maps of its missions in the order its `FirstMission` and each `NextMission` chain them, as
/// `gotoNextMission` moves through them, to the first that names no mission; a mission's other
/// fields, as its movie, are not read.
#[derive(Debug, Default)]
pub(crate) struct CampaignIni {
    campaigns: Vec<IniCampaign>,
}

/// A campaign: its name, lowercase, and the maps of its missions, as `Map` names each.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct IniCampaign {
    pub(crate) name: String,
    pub(crate) maps: Vec<String>,
}

/// A `Campaign` block as it reads: its first mission's name, and its missions.
#[derive(Debug)]
struct OpenCampaign {
    name: String,
    first: Option<String>,
    missions: Vec<IniMission>,
}

/// A `Mission` block: its name, its map, and its next mission's name.
#[derive(Debug)]
struct IniMission {
    name: String,
    line: usize,
    map: Option<String>,
    next: Option<String>,
}

impl CampaignIni {
    /// Reads one INI file, adding its campaigns to those read before; an error for a line outside
    /// a campaign, a campaign or a mission of no name, a stray `End` or an unclosed block, and a
    /// mission its chain plays of no `Map`.
    pub(crate) fn read(&mut self, bytes: &[u8]) -> Result<(), IniError> {
        let text = IniText::of(bytes);
        let lines = text.lines();
        let mut campaign: Option<OpenCampaign> = None;
        let mut mission: Option<IniMission> = None;
        for line in lines.iter() {
            let number = line.number;
            match (line.word(), campaign.as_mut(), mission.as_mut()) {
                ("end", Some(_), Some(_)) => {
                    let ended = mission.take().expect("a mission is read");
                    campaign
                        .as_mut()
                        .expect("its campaign")
                        .missions
                        .push(ended);
                }
                ("map", Some(_), Some(open)) => open.map = Some(line.value()?.to_owned()),
                ("nextmission", Some(_), Some(open)) => open.next = Some(line.value()?.to_owned()),
                (_, Some(_), Some(_)) => {}
                ("end", Some(_), None) => {
                    let ended = campaign.take().expect("a campaign is read");
                    self.close(ended)?;
                }
                ("firstmission", Some(open), None) => open.first = Some(line.value()?.to_owned()),
                ("mission", Some(_), None) => {
                    mission = Some(IniMission {
                        name: line
                            .value()
                            .map_err(|_| IniError::NoName { line: number })?
                            .to_owned(),
                        line: number,
                        map: None,
                        next: None,
                    });
                }
                (_, Some(_), None) => {}
                ("end", None, _) => return Err(IniError::StrayEnd { line: number }),
                ("campaign", None, _) => {
                    let name = line
                        .value()
                        .map_err(|_| IniError::NoName { line: number })?;
                    campaign = Some(OpenCampaign {
                        name: name.to_ascii_lowercase(),
                        first: None,
                        missions: Vec::new(),
                    });
                }
                (_, None, _) => return Err(IniError::NotBlock { line: number }),
            }
        }
        if campaign.is_some() {
            return Err(IniError::Unclosed);
        }
        Ok(())
    }

    /// The campaign of the name `name`, lowercase; none of a name no block holds.
    pub(crate) fn campaign(&self, name: &str) -> Option<&IniCampaign> {
        self.campaigns.iter().find(|campaign| campaign.name == name)
    }

    /// Keeps `campaign`, its missions chained, unless one of its name was read before.
    fn close(&mut self, campaign: OpenCampaign) -> Result<(), IniError> {
        if self.campaign(&campaign.name).is_some() {
            return Ok(());
        }
        let named = |name: &str| {
            campaign
                .missions
                .iter()
                .find(|mission| mission.name == name)
        };
        let mut maps = Vec::new();
        let mut next = campaign.first.as_deref().and_then(named);
        // A chain that comes back to a mission would play on without end; it stops at the count
        // of the missions, each once.
        while let Some(mission) = next
            && maps.len() < campaign.missions.len()
        {
            let map = mission
                .map
                .as_ref()
                .ok_or(IniError::NoValue { line: mission.line })?;
            maps.push(map.clone());
            next = mission.next.as_deref().and_then(named);
        }
        self.campaigns.push(IniCampaign {
            name: campaign.name,
            maps,
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_campaign_chains_its_missions_from_its_first() {
        // USA's missions stand out of order, Two of no `Map` past the chain's end; Gla's first
        // names no mission; a second Usa is dropped.
        let mut ini = CampaignIni::default();
        ini.read(
            b"Campaign USA\r\n  CampaignNameLabel CAMPAIGN:USA\r\n  FirstMission One\r\n  \
              Mission Three\r\n    Map Maps\\C\\C.map\r\n  END\r\n  Mission One\r\n    \
              Map Maps\\A\\A.map\r\n    IntroMovie A\r\n    NextMission Four\r\n  END\r\n  \
              Mission Four\r\n    Map Maps\\B\\B.map\r\n    NextMission Three\r\n END\r\n  \
              Mission Two\r\n  END\r\nEND\r\nCampaign Gla\r\n  FirstMission None\r\nEND\r\n\
              Campaign usa\r\n  FirstMission One\r\n  Mission One\r\n    Map X.map\r\n  END\r\n\
              END\r\n",
        )
        .unwrap();
        let usa = ini.campaign("usa").unwrap();
        assert_eq!(
            usa.maps,
            ["Maps\\A\\A.map", "Maps\\B\\B.map", "Maps\\C\\C.map"]
        );
        assert_eq!(ini.campaign("gla").unwrap().maps, Vec::<String>::new());
        assert_eq!(ini.campaign("USA"), None);
        // A loop stops at the count of the missions.
        let mut looped = CampaignIni::default();
        looped
            .read(
                b"Campaign C\nFirstMission A\nMission A\nMap a\nNextMission B\nEND\n\
                  Mission B\nMap b\nNextMission A\nEND\nEND\n",
            )
            .unwrap();
        assert_eq!(looped.campaign("c").unwrap().maps, ["a", "b"]);
        let fails = |text: &str| CampaignIni::default().read(text.as_bytes()).unwrap_err();
        assert_eq!(fails("End\n"), IniError::StrayEnd { line: 1 });
        assert_eq!(fails("Mission A\nEnd\n"), IniError::NotBlock { line: 1 });
        assert_eq!(fails("Campaign\nEnd\n"), IniError::NoName { line: 1 });
        assert_eq!(
            fails("Campaign C\n Mission\n End\nEnd\n"),
            IniError::NoName { line: 2 }
        );
        assert_eq!(fails("Campaign C\n Mission A\n End\n"), IniError::Unclosed);
        assert_eq!(
            fails("Campaign C\n FirstMission A\n Mission A\n End\nEnd\n"),
            IniError::NoValue { line: 3 }
        );
    }
}
