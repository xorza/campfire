use super::*;
use crate::zero_hour::loss::import_loss::ImportLoss;
use crate::zero_hour::samples::declared;

/// America's template, of a bar of 4 buttons, China's, of a bar of none, the GLA's, of a set no
/// file gives, and the civilians', whom no player plays; America's set's
/// places, a paradrop's, a selection's, a power no building fires, a button no file gives and a
/// fourth past the count; and the paradrop's building's button.
const TEMPLATES: &str = "PlayerTemplate FactionAmerica\n\
  Side = America\n PlayableSide = Yes\n\
  SpecialPowerShortcutCommandSet = SpecialPowerShortcutUSA\n\
  SpecialPowerShortcutWinName = GenPowersShortcutBarUS.wnd\n\
  SpecialPowerShortcutButtonCount = 4\nEnd\n\
PlayerTemplate FactionChina\n\
  Side = China\n PlayableSide = Yes\n\
  SpecialPowerShortcutWinName = GenPowersShortcutBarChina.wnd\n\
  SpecialPowerShortcutButtonCount = 0\nEnd\n\
PlayerTemplate FactionGLA\n\
  Side = GLA\n PlayableSide = Yes\n\
  SpecialPowerShortcutCommandSet = SpecialPowerShortcutGLA\n\
  SpecialPowerShortcutWinName = GenPowersShortcutBarGLA.wnd\n\
  SpecialPowerShortcutButtonCount = 2\nEnd\n\
PlayerTemplate FactionCivilian\n\
  Side = Civilian\n PlayableSide = No\n\
  SpecialPowerShortcutWinName = GenPowersShortcutBarUS.wnd\n\
  SpecialPowerShortcutButtonCount = 4\nEnd\n";

const SETS: &str = "CommandSet SpecialPowerShortcutUSA\n\
  1 = Command_ParadropFromShortcut\n\
  2 = Command_SelectCarriersFromShortcut\n\
  3 = Command_StormFromShortcut\n\
  4 = Command_Missing\n\
  5 = Command_ParadropFromShortcut\nEnd\n";

const BUTTONS: &str = "CommandButton Command_ParadropFromShortcut\n\
  Command = SPECIAL_POWER_FROM_SHORTCUT\n SpecialPower = SuperweaponParadrop\nEnd\n\
CommandButton Command_SelectCarriersFromShortcut\n\
  Command = SELECT_ALL_UNITS_OF_TYPE\nEnd\n\
CommandButton Command_StormFromShortcut\n\
  Command = SPECIAL_POWER_FROM_SHORTCUT\n SpecialPower = SuperweaponStorm\nEnd\n\
CommandButton Command_Paradrop\n\
  Command = SPECIAL_POWER\n SpecialPower = SuperweaponParadrop\nEnd\n\
CommandButton Command_Storm\n\
  Command = SPECIAL_POWER_CONSTRUCT\n SpecialPower = SuperweaponStorm\nEnd\n";

fn face(button: &str) -> ButtonFace {
    ButtonFace {
        button: button.to_owned(),
        image: None,
        key: None,
        cursor_power: None,
        description: None,
    }
}

#[test]
fn a_faction_s_bar_takes_each_power_a_building_fires_in_its_set_s_order_up_to_its_count() {
    let mut rules = ZeroHourRules::default();
    rules.templates.read(TEMPLATES.as_bytes()).unwrap();
    rules.sets.read(SETS.as_bytes()).unwrap();
    rules.buttons.read(BUTTONS.as_bytes()).unwrap();
    // The storm's one button constructs, which fires no power from the shortcut.
    let made = BTreeMap::from([
        (declared("paradrop_power"), face("Command_Paradrop")),
        (declared("storm_power"), face("Command_Storm")),
    ]);
    let mut losses = LossLog::default();
    let import = ShortcutImport::of(&rules, &made, &mut losses).unwrap();
    // China's bar of no button, the GLA's of no action and the civilians', whom no player plays,
    // are none; America's counts 4 places, so the fifth's paradrop is not among them.
    assert_eq!(
        import.bars,
        BTreeMap::from([(
            declared("america"),
            FactionShortcuts {
                window: "GenPowersShortcutBarUS.wnd".to_owned(),
                count: 4,
                actions: vec![declared("paradrop_power")],
            },
        )])
    );
    let dropped: Vec<_> = (losses.finish().into_iter())
        .map(|loss| match loss {
            ImportLoss::Panel(dropped) => (dropped.name, dropped.cause),
            other => panic!("a shortcut's loss is the panel's: {other:?}"),
        })
        .collect();
    assert_eq!(
        dropped,
        [
            (
                "Command_SelectCarriersFromShortcut".to_owned(),
                PanelDropCause::ShortcutCommand
            ),
            (
                "Command_StormFromShortcut".to_owned(),
                PanelDropCause::NoShortcutPower
            ),
            (
                "Command_Missing".to_owned(),
                PanelDropCause::NoShortcutPower
            ),
        ]
    );
}
