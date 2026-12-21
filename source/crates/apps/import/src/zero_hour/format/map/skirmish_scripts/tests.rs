use super::*;
use crate::zero_hour::format::map::map_script_list::ScriptGroup;
use crate::zero_hour::format::map::map_script_list::map_script::{MapScript, MapScriptCall};
use crate::zero_hour::format::map::map_script_list::script_kind::CallKind;
use crate::zero_hour::format::map::map_script_list::script_param::{ParamType, ScriptParam};
use crate::zero_hour::format::map::skirmish_scripts::samples::{
    skirmish_scripts, skirmish_scripts_of,
};
use crate::zero_hour::format::map::team_template::{TeamScripts, TeamUnits};

#[test]
fn a_side_keeps_its_scripts_its_groups_and_its_teams() {
    let read = SkirmishScripts::read(&skirmish_scripts()).unwrap();
    let value = |kind, int, text: &str| ScriptParam::Value {
        kind,
        int,
        real: 0.0,
        text: text.to_owned(),
    };
    let top = MapScript {
        name: "Top".to_owned(),
        active: true,
        one_shot: false,
        easy: true,
        normal: true,
        hard: true,
        subroutine: false,
        delay_s: 5,
        conditions: vec![
            vec![MapScriptCall {
                kind: CallKind::named("COUNTER"),
                params: vec![
                    value(ParamType::Counter, 0, "Count"),
                    value(ParamType::Comparison, 3, ""),
                    value(ParamType::Int, 3, ""),
                ],
            }],
            vec![
                MapScriptCall {
                    kind: CallKind::named("CONDITION_TRUE"),
                    params: Vec::new(),
                },
                MapScriptCall {
                    kind: CallKind::named("TEAM_HAS_UNITS"),
                    params: vec![value(ParamType::Team, 0, "USA Team")],
                },
            ],
        ],
        actions: vec![MapScriptCall {
            kind: CallKind::named("SKIRMISH_BUILD_BUILDING"),
            params: vec![value(ParamType::ObjectType, 0, "AmericaPowerPlant")],
        }],
        actions_false: vec![MapScriptCall {
            kind: CallKind::named("MOVE_TO"),
            params: vec![
                ScriptParam::Point([1.5, -2.0, 0.25]),
                value(ParamType::Science, 0, "SCIENCE_Paradrop1"),
                value(ParamType::Science, 0, "SCIENCE_Gone"),
                value(ParamType::Upgrade, 0, "Upgrade_AmericaTOWMissile"),
                value(ParamType::Upgrade, 0, "Upgrade_Gone"),
                value(ParamType::Boolean, 1, ""),
                ScriptParam::Value {
                    kind: ParamType::Real,
                    int: 0,
                    real: 2.5,
                    text: String::new(),
                },
                value(ParamType::SkirmishWaypointPath, 0, "Center"),
                value(ParamType::WaypointPath, 0, "Tank3 Path"),
                value(ParamType::SpecialPower, 0, "SuperweaponClusterMines"),
                value(ParamType::SpecialPower, 0, "SuperweaponGone"),
                value(ParamType::CommandButton, 0, "Command_UpgradeControlRods"),
                value(ParamType::CommandButtonAbility, 0, "Command_Gone"),
            ],
        }],
        unnamed: None,
    };
    // A script of version 1 waits no delay.
    let inner = MapScript {
        name: "Inner".to_owned(),
        active: false,
        one_shot: true,
        easy: false,
        normal: false,
        hard: true,
        subroutine: false,
        delay_s: 0,
        conditions: Vec::new(),
        actions: Vec::new(),
        actions_false: Vec::new(),
        unnamed: None,
    };
    let america = MapScriptList {
        scripts: vec![top],
        groups: vec![ScriptGroup {
            name: "Group".to_owned(),
            active: true,
            subroutine: true,
            scripts: vec![inner],
        }],
    };
    assert_eq!(
        read.sides,
        [
            ScriptSide {
                name: "SkirmishAmerica".to_owned(),
                scripts: america,
            },
            ScriptSide {
                name: "SkirmishChina".to_owned(),
                scripts: MapScriptList::default(),
            },
        ]
    );
    // A unit type of no count is no unit, nor a count of no type, nor one of a name of no
    // template, `<none>` or empty; a value of no entry is the game's default.
    assert_eq!(
        read.teams,
        [TeamTemplate {
            name: "USA Team".to_owned(),
            owner: "SkirmishAmerica".to_owned(),
            units: vec![
                TeamUnits {
                    kind: "AmericaInfantryRanger".to_owned(),
                    least: 2,
                    most: 4,
                },
                TeamUnits {
                    kind: "AmericaVehicleHumvee".to_owned(),
                    least: 0,
                    most: 1,
                },
            ],
            priority: 100,
            priority_rise: 5,
            priority_fall: 10,
            most_instances: 2,
            production_condition: "Top".to_owned(),
            scripts: TeamScripts {
                on_idle: "Inner".to_owned(),
                hooks: vec!["Hook".to_owned()],
                ..TeamScripts::default()
            },
            executes_actions_on_create: false,
            recruitable: true,
            home: "Base".to_owned(),
            aggressiveness: 2,
            initial_idle_frames: 60,
            destroyed_threshold: 0.5,
            attack_common_target: true,
            auto_reinforce: true,
            singleton: true,
            transport: "AmericaVehicleChinook".to_owned(),
            origin: "Landing".to_owned(),
            starts_full: true,
            transports_exit: true,
        }]
    );
}

#[test]
fn a_scripts_file_that_breaks_its_format_is_refused() {
    let file = skirmish_scripts();
    // Not a chunk file.
    assert_eq!(
        SkirmishScripts::read(b"Ck").unwrap_err(),
        MapReadError::NotChunks
    );
    // A parameter's type past the game's, at the `SKIRMISH_BUILD_BUILDING`'s object type.
    let at = |needle: &[u8]| {
        file.windows(needle.len())
            .position(|window| window == needle)
            .unwrap()
    };
    let mut wrong = file.clone();
    let object = at(b"AmericaPowerPlant") - 2 - 4 - 4 - 4;
    wrong[object..object + 4].copy_from_slice(&52_i32.to_le_bytes());
    assert_eq!(
        SkirmishScripts::read(&wrong).unwrap_err(),
        MapReadError::ParamType(52)
    );
    // An action of version 1, which names no kind.
    let mut old = file;
    let action = object - 4 - 4 - 4 - 4 - 2;
    assert_eq!(old[action..action + 2], 2_u16.to_le_bytes());
    old[action..action + 2].copy_from_slice(&1_u16.to_le_bytes());
    assert_eq!(
        SkirmishScripts::read(&old).unwrap_err(),
        MapReadError::Unnamed(Chunk::ScriptAction, 1)
    );
    // One side named for two lists.
    assert_eq!(
        SkirmishScripts::read(&skirmish_scripts_of(&[b"SkirmishAmerica"])).unwrap_err(),
        MapReadError::Sides { names: 1, lists: 2 }
    );
}
