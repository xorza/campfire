use std::collections::BTreeMap;

use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::{BlockKinds, IniLine, IniText};

/// The player templates of Zero Hour's `PlayerTemplate.ini` files, as `PlayerTemplateStore`
/// reads them, by their names, of their case, as `NAMEKEY` finds them, and their names in the
/// order the files first define them, the store's order, which its lobby lists them in.
#[derive(Debug, Default)]
pub(crate) struct PlayerTemplateIni {
    templates: BTreeMap<String, PlayerTemplate>,
    order: Vec<String>,
}

/// What the import reads of a player template: whether a player may play it, its
/// `PlayableSide`, its `Side`, whose skill sets its skirmish AI buys, its `BaseSide`, its `PreferredColor`, the objects a skirmish starts its player
/// with, its `StartingBuilding` and its `StartingUnit0` to `StartingUnit9`, the sciences its
/// player holds from the start, `IntrinsicSciences`, and the command sets of the sciences it buys,
/// `PurchaseScienceCommandSetRank1`, `Rank3` and `Rank8`, its faction's icon, its
/// `SideIconImage`, the backdrop of its single player's score screen, `ScoreScreenImage`, its
/// powers' shortcut bar, and the object its player's beacon is, `BeaconName`, each none or no
/// when absent, as the template starts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct PlayerTemplate {
    pub(crate) playable: bool,
    pub(crate) side: Option<String>,
    pub(crate) base_side: Option<String>,
    pub(crate) color: Option<[u8; 3]>,
    pub(crate) building: Option<String>,
    units: [Option<String>; Self::UNITS],
    pub(crate) intrinsic: Vec<String>,
    pub(crate) purchases: [Option<String>; 3],
    pub(crate) side_icon: Option<String>,
    pub(crate) score_image: Option<String>,
    pub(crate) shortcuts: ShortcutFields,
    pub(crate) beacon: Option<String>,
}

/// A template's powers' shortcut bar: its command set, `SpecialPowerShortcutCommandSet`, its
/// layout, `SpecialPowerShortcutWinName`, and the count of its buttons,
/// `SpecialPowerShortcutButtonCount`, of which `ControlBar::initSpecialPowershortcutBar` makes no
/// bar for a count of 0 or no layout.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ShortcutFields {
    pub(crate) set: Option<String>,
    pub(crate) window: Option<String>,
    pub(crate) count: u8,
}

impl PlayerTemplateIni {
    /// Reads one INI file, adding its templates to those read before: one read again keeps its
    /// fields and takes the new ones, as a template found again is read into.
    pub(crate) fn read(&mut self, bytes: &[u8]) -> Result<(), IniError> {
        for block in IniText::of(bytes)
            .lines()
            .blocks(BlockKinds::One("playertemplate"))
        {
            let block = block?;
            let name = block.name()?;
            if !self.templates.contains_key(name) {
                self.order.push(name.to_owned());
            }
            let template = self.templates.entry(name.to_owned()).or_default();
            for line in &block.fields {
                template.field(line.word(), line)?;
            }
        }
        Ok(())
    }

    /// The template `name`, of its case; none for one no file defines.
    pub(crate) fn named(&self, name: &str) -> Option<&PlayerTemplate> {
        self.templates.get(name)
    }

    /// The name of the first template a player may play of the side `side`, of its case, as
    /// `OCLUpdate::update` compares a player's side; none for a side no player plays.
    pub(crate) fn playing(&self, side: &str) -> Option<&str> {
        let mut playable = self.playable();
        let named = playable.find(|(_, template)| template.side.as_deref() == Some(side));
        named.map(|(name, _)| name)
    }

    /// The templates a player may play, by name, in the store's order.
    pub(crate) fn playable(&self) -> impl Iterator<Item = (&str, &PlayerTemplate)> {
        self.order
            .iter()
            .map(|name| (name.as_str(), &self.templates[name]))
            .filter(|(_, template)| template.playable)
    }
}

impl PlayerTemplate {
    /// `MAX_MP_STARTING_UNITS`.
    const UNITS: usize = 10;

    /// The objects it starts its player with beside its building, in the order of their fields.
    pub(crate) fn units(&self) -> impl Iterator<Item = &str> {
        self.units.iter().flatten().map(String::as_str)
    }

    /// Takes the line of `word`, a field the import reads or another.
    fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<(), IniError> {
        // `StartingUnit0` to `StartingUnit9`: one digit for each of the ten.
        let unit = word
            .strip_prefix("startingunit")
            .filter(|digit| digit.len() == 1)
            .and_then(|digit| digit.parse::<usize>().ok());
        match (word, unit) {
            ("playableside", _) => self.playable = at.yes()?,
            ("side", _) => self.side = Some(at.value()?.to_owned()),
            ("baseside", _) => self.base_side = Some(at.value()?.to_owned()),
            ("preferredcolor", _) => {
                let channels = at.int_coord(["R", "G", "B"])?;
                let byte = |value: i32| {
                    u8::try_from(value).map_err(|_| IniError::Range { line: at.number })
                };
                let [r, g, b] = channels.map(byte);
                self.color = Some([r?, g?, b?]);
            }
            ("startingbuilding", _) => self.building = Some(at.value()?.to_owned()),
            ("intrinsicsciences", _) => {
                let named = at.tokens[1..].iter().copied();
                let named = named.filter(|name| !name.eq_ignore_ascii_case("none"));
                self.intrinsic = named.map(str::to_owned).collect();
            }
            ("purchasesciencecommandsetrank1", _) => {
                self.purchases[0] = Some(at.value()?.to_owned());
            }
            ("purchasesciencecommandsetrank3", _) => {
                self.purchases[1] = Some(at.value()?.to_owned());
            }
            ("purchasesciencecommandsetrank8", _) => {
                self.purchases[2] = Some(at.value()?.to_owned());
            }
            ("sideiconimage", _) => self.side_icon = Some(at.value()?.to_owned()),
            ("scorescreenimage", _) => self.score_image = Some(at.value()?.to_owned()),
            ("beaconname", _) => self.beacon = Some(at.value()?.to_owned()),
            ("specialpowershortcutcommandset", _) => {
                self.shortcuts.set = Some(at.value()?.to_owned());
            }
            ("specialpowershortcutwinname", _) => {
                self.shortcuts.window = Some(at.value()?.to_owned());
            }
            ("specialpowershortcutbuttoncount", _) => {
                let count = at.int()?;
                self.shortcuts.count =
                    u8::try_from(count).map_err(|_| IniError::Range { line: at.number })?;
            }
            (_, Some(index)) => self.units[index] = Some(at.value()?.to_owned()),
            _ => {}
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod samples {
    /// `Data\INI\PlayerTemplate.ini` of the fixture install: the observer's, which no player
    /// plays and starts with nothing, and America's, in blue, whose skirmish starts it with a
    /// command center and a dozer.
    pub(crate) const PLAYER_TEMPLATES: &str = "PlayerTemplate FactionObserver\r
  Side = Observer\r
  PlayableSide = No\r
End\r
PlayerTemplate FactionAmerica\r
  Side = America\r
  BaseSide = USA\r
  PreferredColor = R:0 G:0 B:255\r
  PlayableSide = Yes\r
  StartingBuilding = AmericaCommandCenter\r
  StartingUnit0 = AmericaVehicleDozer ; the builder\r
  IntrinsicSciences = SCIENCE_AMERICA\r
  PurchaseScienceCommandSetRank3 = SCIENCE_AMERICA_CommandSetRank3\r
  SideIconImage = SSUSA\r
  ScoreScreenImage = America_ScoreScreen\r
  SpecialPowerShortcutCommandSet  = SpecialPowerShortcutUSA\r
  SpecialPowerShortcutWinName     = GenPowersShortcutBarUS.wnd\r
  SpecialPowerShortcutButtonCount = 3\r
End\r
";
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zero_hour::format::ini::player_template_ini::samples::PLAYER_TEMPLATES;

    #[test]
    fn a_template_takes_its_start_objects_a_later_file_last() {
        let mut ini = PlayerTemplateIni::default();
        ini.read(PLAYER_TEMPLATES.as_bytes()).unwrap();
        let america = &ini.templates["FactionAmerica"];
        assert_eq!(america.building.as_deref(), Some("AmericaCommandCenter"));
        assert_eq!(america.units().collect::<Vec<_>>(), ["AmericaVehicleDozer"]);
        assert_eq!(america.base_side.as_deref(), Some("USA"));
        assert_eq!(america.intrinsic, ["SCIENCE_AMERICA"]);
        assert_eq!(
            america.purchases,
            [
                None,
                Some("SCIENCE_AMERICA_CommandSetRank3".to_owned()),
                None
            ]
        );
        assert_eq!(america.side.as_deref(), Some("America"));
        assert_eq!(america.side_icon.as_deref(), Some("SSUSA"));
        assert_eq!(america.score_image.as_deref(), Some("America_ScoreScreen"));
        assert_eq!(
            america.shortcuts,
            ShortcutFields {
                set: Some("SpecialPowerShortcutUSA".to_owned()),
                window: Some("GenPowersShortcutBarUS.wnd".to_owned()),
                count: 3,
            }
        );
        assert_eq!(
            ini.templates["FactionObserver"],
            PlayerTemplate {
                side: Some("Observer".to_owned()),
                ..PlayerTemplate::default()
            }
        );
        // Only America is played, so only its side, of its case, names a template.
        let played: Vec<&str> = ini.playable().map(|(name, _)| name).collect();
        assert_eq!(played, ["FactionAmerica"]);
        assert_eq!(ini.playing("America"), Some("FactionAmerica"));
        assert_eq!(ini.playing("america"), None);
        assert_eq!(ini.playing("Observer"), None);
        // A later file keeps the fields it does not name, and fills a unit's place by its
        // number; a field past the tenth unit, or of another case's template, is none of them.
        ini.read(
            b"PlayerTemplate FactionAmerica\n startingunit3 = Ranger\n StartingUnit10 = Tank\nEnd\n",
        )
        .unwrap();
        let america = &ini.templates["FactionAmerica"];
        assert_eq!(america.building.as_deref(), Some("AmericaCommandCenter"));
        assert_eq!(
            america.units().collect::<Vec<_>>(),
            ["AmericaVehicleDozer", "Ranger"]
        );
        assert!(!ini.templates.contains_key("factionamerica"));
        // The civilians' color, by name, and no science of `None`; a channel past a byte is
        // refused.
        ini.read(
            b"PlayerTemplate FactionCivilian\n PreferredColor = R:255 G:255 B:255\n \
              IntrinsicSciences = None\nEnd\n",
        )
        .unwrap();
        let civilian = ini.named("FactionCivilian").unwrap();
        assert_eq!(civilian.color, Some([255; 3]));
        assert!(civilian.intrinsic.is_empty());
        assert_eq!(
            ini.named("FactionAmerica").unwrap().color,
            Some([0, 0, 255])
        );
        assert_eq!(ini.named("FactionObserver").unwrap().color, None);
        let wrong = b"PlayerTemplate A\n PreferredColor = R:256 G:0 B:0\nEnd\n";
        let refused = PlayerTemplateIni::default().read(wrong);
        assert_eq!(refused, Err(IniError::Range { line: 2 }));

        let fails = |text: &[u8]| PlayerTemplateIni::default().read(text).unwrap_err();
        assert_eq!(
            fails(b"PlayerTemplate A\n StartingBuilding\nEnd\n"),
            IniError::NoValue { line: 2 }
        );
        assert_eq!(fails(b"Side = America\n"), IniError::NotBlock { line: 1 });
        assert_eq!(
            fails(b"PlayerTemplate A\n SpecialPowerShortcutButtonCount = 256\nEnd\n"),
            IniError::Range { line: 2 }
        );
        assert_eq!(fails(b"End\n"), IniError::StrayEnd { line: 1 });
        assert_eq!(
            fails(b"PlayerTemplate\nEnd\n"),
            IniError::NoName { line: 1 }
        );
        assert_eq!(fails(b"PlayerTemplate A\n"), IniError::Unclosed);
    }
}
