use std::collections::BTreeMap;

use campfire_values::RelationSet;

use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::{BlockKinds, FlagSet, IniText};
use crate::zero_hour::format::ini::weapon_slot::WeaponSlot;

/// The command buttons of Zero Hour's `CommandButton.ini` files, as `ControlBar` reads them, by
/// their names, of their case.
#[derive(Debug, Default)]
pub(crate) struct CommandButtonIni {
    buttons: BTreeMap<String, CommandButton>,
}

/// What the import reads of a button: its command, the object it makes, the upgrade it
/// researches, or under its `Options`' `NEED_UPGRADE` needs, the label of its text in the string
/// table, the label of its tooltip's description, `DescriptLabel`, its `ButtonImage`, a mapped image's name, the sciences of its `Science` line: those it
/// needs, or for a purchase the one it buys, the special power it fires, `SpecialPower`, the
/// slot it switches to, `WeaponSlot`, its first token as `INI::parseLookupList` reads it, the
/// shots a fire of its weapon ends after, `MaxShotsToFire`, when it names them, and whether its
/// `RadiusCursorType` sizes its cursor by its power's `RadiusCursorRadius`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct CommandButton {
    pub(crate) command: ButtonCommand,
    pub(crate) object: Option<String>,
    pub(crate) upgrade: Option<String>,
    pub(crate) options: ButtonOptions,
    pub(crate) slot: Option<WeaponSlot>,
    pub(crate) label: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) image: Option<String>,
    pub(crate) sciences: Vec<String>,
    pub(crate) power: Option<String>,
    pub(crate) shots: Option<i32>,
    pub(crate) power_cursor: bool,
}

/// A button's `Command`, of those the import converts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum ButtonCommand {
    /// `UNIT_BUILD`: its producer trains its object.
    UnitBuild,
    /// `DOZER_CONSTRUCT`: its builder places its object to build it.
    DozerConstruct,
    /// `PLAYER_UPGRADE`: its producer researches its upgrade for its player.
    PlayerUpgrade,
    /// `OBJECT_UPGRADE`: its producer researches its upgrade for itself.
    ObjectUpgrade,
    /// `SELL`: its building is sold.
    Sell,
    /// `STOP`: its units stop.
    Stop,
    /// `ATTACK_MOVE`: its units attack-move to the point the next click picks.
    AttackMove,
    /// `SET_RALLY_POINT`: its producers rally to the point the next click picks.
    SetRallyPoint,
    /// `EXIT_CONTAINER`: its container lets out the rider its place shows.
    ExitContainer,
    /// `EVACUATE`: its containers let out every rider.
    Evacuate,
    /// `GUARD` and `GUARD_FLYING_UNITS_ONLY`: its units guard the point the next click picks,
    /// against every target or against aircraft alone.
    Guard,
    GuardFlyingUnitsOnly,
    /// `PURCHASE_SCIENCE`: its player buys its science.
    PurchaseScience,
    /// `SPECIAL_POWER`: its building fires its power.
    SpecialPower,
    /// `SPECIAL_POWER_CONSTRUCT`: its building places its power's object as a build is placed,
    /// then fires the power there.
    SpecialPowerConstruct,
    /// `SPECIAL_POWER_FROM_SHORTCUT`: the shortcut bar fires its power from the most ready of its
    /// player's objects of it.
    SpecialPowerFromShortcut,
    /// `TOGGLE_OVERCHARGE`: its plant turns its overcharge on or off.
    ToggleOvercharge,
    /// `SWITCH_WEAPON`: its units fire its slot alone until another switch.
    SwitchWeapon,
    /// `SABOTAGE_BUILDING`: its units walk into the enemy building the next click picks and
    /// sabotage it.
    SabotageBuilding,
    /// `HIJACK_VEHICLE`: its units walk into the enemy vehicle the next click picks and take it.
    HijackVehicle,
    /// `CONVERT_TO_CARBOMB`: its units walk into the allied or neutral vehicle the next click
    /// picks and make it a car bomb.
    ConvertToCarBomb,
    /// `FIRE_WEAPON`: its units fire their weapon of its slot at what the next click picks.
    FireWeapon,
    /// Any other, which the import leaves.
    #[default]
    Other,
}

/// The options of a button's `Options` the import reads, as `INI::parseBitString32` sets them:
/// whether it needs its `Upgrade`, `NEED_UPGRADE`, and whether it targets an enemy object,
/// `NEED_TARGET_ENEMY_OBJECT`, a neutral one, `NEED_TARGET_NEUTRAL_OBJECT`, and an allied one,
/// `NEED_TARGET_ALLY_OBJECT`, whether it targets a point, `NEED_TARGET_POS`, whether its weapon is
/// of the set that clears mines, `USES_MINE_CLEARING_WEAPONSET`, and which of `OPTION_ONE`,
/// `OPTION_TWO` and `OPTION_THREE` it sets, which a battle plan's button chooses its plan by;
/// another passes over.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct ButtonOptions {
    pub(crate) need_upgrade: bool,
    pub(crate) enemies: bool,
    pub(crate) neutrals: bool,
    pub(crate) allies: bool,
    pub(crate) point: bool,
    pub(crate) clears_mines: bool,
    pub(crate) numbered: [bool; 3],
}

impl ButtonOptions {
    /// The relations of the objects it targets, in the engine's order; none for a button that
    /// targets no object.
    pub(crate) fn relations(self) -> Vec<RelationSet> {
        [
            (self.allies, RelationSet::Allies),
            (self.enemies, RelationSet::Hostiles),
            (self.neutrals, RelationSet::Neutrals),
        ]
        .into_iter()
        .filter_map(|(on, relations)| on.then_some(relations))
        .collect()
    }
}

impl FlagSet for ButtonOptions {
    fn clear(&mut self) {
        *self = Self::default();
    }

    fn set(&mut self, name: &str, on: bool) -> bool {
        let option = match name.to_ascii_lowercase().as_str() {
            "need_upgrade" => &mut self.need_upgrade,
            "need_target_enemy_object" => &mut self.enemies,
            "need_target_neutral_object" => &mut self.neutrals,
            "need_target_ally_object" => &mut self.allies,
            "need_target_pos" => &mut self.point,
            "uses_mine_clearing_weaponset" => &mut self.clears_mines,
            "option_one" => &mut self.numbered[0],
            "option_two" => &mut self.numbered[1],
            "option_three" => &mut self.numbered[2],
            _ => return true,
        };
        *option = on;
        true
    }
}

impl CommandButton {
    /// The upgrade it needs, under `NEED_UPGRADE`; none for a button that needs none.
    pub(crate) fn needed_upgrade(&self) -> Option<&str> {
        self.upgrade
            .as_deref()
            .filter(|_| self.options.need_upgrade)
    }
}

impl ButtonCommand {
    /// Each command the import converts by its name, of `TheCommandNames`.
    const NAMED: [(&'static str, Self); 22] = [
        ("UNIT_BUILD", Self::UnitBuild),
        ("DOZER_CONSTRUCT", Self::DozerConstruct),
        ("PLAYER_UPGRADE", Self::PlayerUpgrade),
        ("OBJECT_UPGRADE", Self::ObjectUpgrade),
        ("SELL", Self::Sell),
        ("STOP", Self::Stop),
        ("ATTACK_MOVE", Self::AttackMove),
        ("SET_RALLY_POINT", Self::SetRallyPoint),
        ("EXIT_CONTAINER", Self::ExitContainer),
        ("EVACUATE", Self::Evacuate),
        ("GUARD", Self::Guard),
        ("GUARD_FLYING_UNITS_ONLY", Self::GuardFlyingUnitsOnly),
        ("PURCHASE_SCIENCE", Self::PurchaseScience),
        ("SPECIAL_POWER", Self::SpecialPower),
        ("SPECIAL_POWER_CONSTRUCT", Self::SpecialPowerConstruct),
        (
            "SPECIAL_POWER_FROM_SHORTCUT",
            Self::SpecialPowerFromShortcut,
        ),
        ("TOGGLE_OVERCHARGE", Self::ToggleOvercharge),
        ("SWITCH_WEAPON", Self::SwitchWeapon),
        ("SABOTAGE_BUILDING", Self::SabotageBuilding),
        ("HIJACK_VEHICLE", Self::HijackVehicle),
        ("CONVERT_TO_CARBOMB", Self::ConvertToCarBomb),
        ("FIRE_WEAPON", Self::FireWeapon),
    ];

    /// Whether its button makes an action of its producer: a train, a build, an upgrade, a power,
    /// an overcharge, a switch, a sabotage, a hijack, a car bomb or a weapon's fire.
    pub(crate) const fn makes_action(self) -> bool {
        matches!(
            self,
            Self::UnitBuild
                | Self::DozerConstruct
                | Self::PlayerUpgrade
                | Self::ObjectUpgrade
                | Self::SpecialPower
                | Self::SpecialPowerConstruct
                | Self::ToggleOvercharge
                | Self::SwitchWeapon
                | Self::SabotageBuilding
                | Self::HijackVehicle
                | Self::ConvertToCarBomb
                | Self::FireWeapon
        )
    }
}

/// The `RadiusCursorType`s `InGameUI::setRadiusCursor` sizes by the button's power's
/// `RadiusCursorRadius`; the others size by a weapon or a guard.
const POWER_CURSORS: [&str; 24] = [
    "FRIENDLY_SPECIALPOWER",
    "OFFENSIVE_SPECIALPOWER",
    "SUPERWEAPON_SCATTER_AREA",
    "EMERGENCY_REPAIR",
    "PARTICLECANNON",
    "A10STRIKE",
    "SPECTREGUNSHIP",
    "HELIX_NAPALM_BOMB",
    "DAISYCUTTER",
    "CARPETBOMB",
    "PARADROP",
    "SPYSATELLITE",
    "NUCLEARMISSILE",
    "EMPPULSE",
    "ARTILLERYBARRAGE",
    "FRENZY",
    "NAPALMSTRIKE",
    "CLUSTERMINES",
    "SCUDSTORM",
    "ANTHRAXBOMB",
    "AMBUSH",
    "RADAR",
    "SPYDRONE",
    "AMBULANCE",
];

impl CommandButtonIni {
    /// Reads one INI file, adding its buttons to those read before: a button read again keeps
    /// the fields it does not name and takes the new ones, as an override does.
    pub(crate) fn read(&mut self, bytes: &[u8]) -> Result<(), IniError> {
        for block in IniText::of(bytes)
            .lines()
            .blocks(BlockKinds::One("commandbutton"))
        {
            let block = block?;
            let button = self.buttons.entry(block.name()?.to_owned()).or_default();
            for line in &block.fields {
                match line.word() {
                    "command" => {
                        button.command =
                            line.listed_or(&ButtonCommand::NAMED, ButtonCommand::Other)?;
                    }
                    "object" => button.object = Some(line.value()?.to_owned()),
                    "upgrade" => button.upgrade = Some(line.value()?.to_owned()),
                    // `parseScienceVector` starts the list again, and a `NONE` anywhere in it
                    // empties it.
                    "science" => {
                        let sciences = &line.tokens[1..];
                        let none = sciences
                            .iter()
                            .any(|token| token.eq_ignore_ascii_case("none"));
                        button.sciences.clear();
                        if !none {
                            button
                                .sciences
                                .extend(sciences.iter().map(|&token| token.to_owned()));
                        }
                    }
                    "specialpower" => button.power = Some(line.value()?.to_owned()),
                    "maxshotstofire" => button.shots = Some(line.int()?),
                    "weaponslot" => button.slot = WeaponSlot::of(line.value()?),
                    "options" => line.set_flags(&mut button.options)?,
                    "textlabel" => button.label = Some(line.value()?.to_owned()),
                    "descriptlabel" => button.description = Some(line.value()?.to_owned()),
                    "buttonimage" => button.image = Some(line.value()?.to_owned()),
                    "radiuscursortype" => {
                        let cursor = line.value()?;
                        button.power_cursor =
                            (POWER_CURSORS.iter()).any(|power| power.eq_ignore_ascii_case(cursor));
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }

    /// The button `name`; none for a name no file defines.
    pub(crate) fn get(&self, name: &str) -> Option<&CommandButton> {
        self.buttons.get(name)
    }
}

#[cfg(test)]
pub(crate) mod samples {
    /// `Data\INI\CommandButton.ini` of the fixture install: the buttons of the fixture's command
    /// sets.
    pub(crate) const COMMAND_BUTTONS: &str = "CommandButton Command_ConstructAmericaDozer\r
  Command = UNIT_BUILD\r
  Object = AmericaVehicleDozer\r
  TextLabel = CONTROLBAR:ConstructAmericaDozer\r
  DescriptLabel = CONTROLBAR:ToolTipUSABuildDozer\r
  ButtonImage = SACDozer\r
End\r
CommandButton Command_SetRallyPoint\r
  Command = SET_RALLY_POINT\r
  TextLabel = CONTROLBAR:SetRallyPoint\r
End\r
CommandButton Command_ConstructAmericaBarracks\r
  Command = DOZER_CONSTRUCT\r
  Object = AmericaBarracks\r
  TextLabel = CONTROLBAR:ConstructAmericaBarracks\r
End\r
CommandButton Command_ConstructAmericaPowerPlant\r
  Command = DOZER_CONSTRUCT\r
  Object = AmericaPowerPlant\r
  TextLabel = CONTROLBAR:ConstructAmericaPowerPlant\r
End\r
CommandButton Command_ConstructAmericaFireBase\r
  Command = DOZER_CONSTRUCT\r
  Object = AmericaFireBase\r
  TextLabel = CONTROLBAR:ConstructAmericaFireBase\r
End\r
CommandButton Command_ConstructAmericaInfantryRanger\r
  Command = UNIT_BUILD\r
  Object = AmericaInfantryRanger\r
  TextLabel = CONTROLBAR:ConstructAmericaInfantryRanger\r
End\r
CommandButton Command_ConstructAmericaInfantryPathfinder\r
  Command = UNIT_BUILD\r
  Object = AmericaInfantryPathfinder\r
  TextLabel = CONTROLBAR:ConstructAmericaInfantryPathfinder\r
End\r
CommandButton Command_ConstructFortressWall\r
  Command = UNIT_BUILD\r
  Object = FortressWall\r
  TextLabel = CONTROLBAR:ConstructFortressWall\r
End\r
CommandButton Command_ConstructGhost\r
  Command = UNIT_BUILD\r
  Object = Lost\r
End\r
CommandButton Command_UpgradeAmericaCompositeArmor\r
  Command = PLAYER_UPGRADE\r
  Upgrade = Upgrade_AmericaCompositeArmor\r
  TextLabel = CONTROLBAR:UpgradeCompositeArmor\r
End\r
CommandButton Command_UpgradeAmericaRangerFlashBang\r
  Command = PLAYER_UPGRADE\r
  Upgrade = Upgrade_AmericaRangerFlashBang\r
End\r
CommandButton Command_UpgradeAmericaBarracksWalls\r
  Command = OBJECT_UPGRADE\r
  Upgrade = Upgrade_AmericaBarracksWalls\r
  Science = None\r
End\r
CommandButton Command_UpgradeAmericaLaserMissiles\r
  Command = PLAYER_UPGRADE\r
  Upgrade = Upgrade_AmericaCompositeArmor\r
  Science = SCIENCE_AMERICA\r
End\r
CommandButton Command_PurchaseScienceParadrop1\r
  Command = PURCHASE_SCIENCE\r
  Science = SCIENCE_Paradrop1\r
  ButtonImage = SAParadrop\r
End\r
CommandButton Command_PurchaseScienceParadrop2\r
  Command = PURCHASE_SCIENCE\r
  Science = SCIENCE_Paradrop2\r
  ButtonImage = SAParadrop\r
End\r
CommandButton Command_UpgradeLost\r
  Command = OBJECT_UPGRADE\r
  Upgrade = Upgrade_Lost\r
End\r
";
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zero_hour::format::ini::command_button_ini::samples::COMMAND_BUTTONS;

    #[test]
    fn a_button_takes_its_command_object_and_label_a_later_file_over_the_fields_it_names() {
        let mut ini = CommandButtonIni::default();
        ini.read(COMMAND_BUTTONS.as_bytes()).unwrap();
        let dozer = CommandButton {
            command: ButtonCommand::UnitBuild,
            object: Some("AmericaVehicleDozer".to_owned()),
            upgrade: None,
            options: ButtonOptions::default(),
            slot: None,
            label: Some("CONTROLBAR:ConstructAmericaDozer".to_owned()),
            description: Some("CONTROLBAR:ToolTipUSABuildDozer".to_owned()),
            image: Some("SACDozer".to_owned()),
            sciences: Vec::new(),
            power: None,
            shots: None,
            power_cursor: false,
        };
        assert_eq!(ini.get("Command_ConstructAmericaDozer"), Some(&dozer));
        let rally = ini.get("Command_SetRallyPoint").unwrap();
        assert_eq!(
            (rally.command, &rally.object),
            (ButtonCommand::SetRallyPoint, &None)
        );
        assert_eq!(
            ini.get("Command_ConstructAmericaBarracks").unwrap().command,
            ButtonCommand::DozerConstruct
        );
        assert!(ini.get("command_constructamericadozer").is_none());
        // An upgrade's button names it; a science of `NONE` is none.
        let armor = ini.get("Command_UpgradeAmericaCompositeArmor").unwrap();
        assert_eq!(
            (
                armor.command,
                armor.upgrade.as_deref(),
                armor.sciences.is_empty()
            ),
            (
                ButtonCommand::PlayerUpgrade,
                Some("Upgrade_AmericaCompositeArmor"),
                true
            )
        );
        let walls = ini.get("Command_UpgradeAmericaBarracksWalls").unwrap();
        assert_eq!(
            (walls.command, walls.sciences.is_empty()),
            (ButtonCommand::ObjectUpgrade, true)
        );
        let laser = ini.get("Command_UpgradeAmericaLaserMissiles").unwrap();
        assert_eq!(laser.sciences, ["SCIENCE_AMERICA"]);
        // A purchase names the science it buys.
        let paradrop = ini.get("Command_PurchaseScienceParadrop2").unwrap();
        assert_eq!(paradrop.command, ButtonCommand::PurchaseScience);
        assert_eq!(paradrop.sciences, ["SCIENCE_Paradrop2"]);
        // A later file keeps the fields it does not name; a command of either case is read.
        ini.read(b"CommandButton Command_ConstructAmericaDozer\n Command = dozer_construct\nEnd\n")
            .unwrap();
        let again = ini.get("Command_ConstructAmericaDozer").unwrap();
        assert_eq!(
            again,
            &CommandButton {
                command: ButtonCommand::DozerConstruct,
                ..dozer
            }
        );
        // A switch names its slot by its first token, and needs its upgrade under `NEED_UPGRADE`
        // alone; a list of `+` and `-` changes the options the button held.
        ini.read(
            b"CommandButton Neutron\n Command = SWITCH_WEAPON\n WeaponSlot = SECONDARY TERTIARY\n \
              Options = CHECK_LIKE NEED_UPGRADE\n Upgrade = Upgrade_Neutron\nEnd\n\
              CommandButton Nuke\n Command = SWITCH_WEAPON\n WeaponSlot = PRIMARY\n \
              Upgrade = Upgrade_Nuke\nEnd\n",
        )
        .unwrap();
        let switch = |ini: &CommandButtonIni, name: &str| {
            let button = ini.get(name).unwrap().clone();
            let needed = button.needed_upgrade().map(str::to_owned);
            (button.command, button.slot, needed)
        };
        assert_eq!(
            switch(&ini, "Neutron"),
            (
                ButtonCommand::SwitchWeapon,
                Some(WeaponSlot::Secondary),
                Some("Upgrade_Neutron".to_owned())
            )
        );
        assert_eq!(
            switch(&ini, "Nuke"),
            (ButtonCommand::SwitchWeapon, Some(WeaponSlot::Primary), None)
        );
        ini.read(b"CommandButton Neutron\n Options = -NEED_UPGRADE\nEnd\n")
            .unwrap();
        assert_eq!(switch(&ini, "Neutron").2, None);
        // A fire at a point reads its point and its set that clears mines, and its count of shots.
        ini.read(
            b"CommandButton Wall\n Command = FIRE_WEAPON\n WeaponSlot = SECONDARY\n \
              Options = NEED_TARGET_POS USES_MINE_CLEARING_WEAPONSET\n MaxShotsToFire = 3\nEnd\n",
        )
        .unwrap();
        let wall = ini.get("Wall").unwrap();
        let options = ButtonOptions {
            point: true,
            clears_mines: true,
            ..ButtonOptions::default()
        };
        assert_eq!(
            (wall.command, wall.options, wall.shots),
            (ButtonCommand::FireWeapon, options, Some(3))
        );
        // A cursor of a power's type, of either case, sizes by its power, one of a weapon's or
        // of none does not, and a later file's type replaces the one before.
        ini.read(
            b"CommandButton Bomb
 RadiusCursorType = daisycutter
End
              CommandButton Shell
 RadiusCursorType = ATTACK_SCATTER_AREA
End
              CommandButton Drop
 RadiusCursorType = PARADROP
End
              CommandButton Drop
 RadiusCursorType = NONE
End
",
        )
        .unwrap();
        let sized =
            ["Bomb", "Shell", "Drop", "Nuke"].map(|name| ini.get(name).unwrap().power_cursor);
        assert_eq!(sized, [true, false, false, false]);
        let fails = |text: &[u8]| CommandButtonIni::default().read(text).unwrap_err();
        assert_eq!(
            fails(b"CommandButton A\n Object\nEnd\n"),
            IniError::NoValue { line: 2 }
        );
        assert_eq!(
            fails(b"Command = UNIT_BUILD\n"),
            IniError::NotBlock { line: 1 }
        );
    }
}
