use crate::zero_hour::format::map::chunk_reader::samples::ChunkWriter;

/// The fixture install's skirmish scripts: America's list of a script `Top` of version 2, every 5
/// seconds, which holds when its counter `Count` is at least 3 or always and its team `USA Team`
/// has units, then marks a power plant and else moves to a point with two sciences, two upgrades,
/// a boolean, a real, two paths and two special powers, and of a group `Group`, active and a subroutine, of a script
/// `Inner` of version 1, inactive and on hard alone; China's list, empty; their sides, America's
/// with a dictionary; and America's team `USA Team`, of two to four rangers, a tank of no count,
/// a third's count of no type and one Humvee at most, whose idle script is `Inner`.
pub(crate) fn skirmish_scripts() -> Vec<u8> {
    skirmish_scripts_of(&[b"SkirmishAmerica", b"SkirmishChina"])
}

/// The fixture's skirmish scripts with `sides` for their sides' names, the first with a
/// dictionary.
pub(crate) fn skirmish_scripts_of(sides: &[&[u8]]) -> Vec<u8> {
    let mut writer = ChunkWriter::default();
    let typed = |kind: i32, int: i32, text: &[u8]| {
        [
            &kind.to_le_bytes()[..],
            &int.to_le_bytes(),
            &0_f32.to_le_bytes(),
            &ChunkWriter::text(text),
        ]
        .concat()
    };
    let call =
        |writer: &mut ChunkWriter, chunk: &str, version: u16, name: &str, params: &[Vec<u8>]| {
            let key = writer.id(name) << 8;
            let body = [
                &7_i32.to_le_bytes()[..],
                &key.to_le_bytes(),
                &i32::try_from(params.len()).unwrap().to_le_bytes(),
                &params.concat(),
            ]
            .concat();
            writer.chunk(chunk, version, &body)
        };
    let counter = call(
        &mut writer,
        "Condition",
        4,
        "COUNTER",
        &[typed(4, 0, b"Count"), typed(6, 3, b""), typed(0, 3, b"")],
    );
    let always = call(&mut writer, "Condition", 4, "CONDITION_TRUE", &[]);
    let units = call(
        &mut writer,
        "Condition",
        4,
        "TEAM_HAS_UNITS",
        &[typed(3, 0, b"USA Team")],
    );
    let first = writer.chunk("OrCondition", 1, &counter);
    let second = writer.chunk("OrCondition", 1, &[always, units].concat());
    let build = call(
        &mut writer,
        "ScriptAction",
        2,
        "SKIRMISH_BUILD_BUILDING",
        &[typed(15, 0, b"AmericaPowerPlant")],
    );
    let point = [
        &16_i32.to_le_bytes()[..],
        &1.5_f32.to_le_bytes(),
        &(-2.0_f32).to_le_bytes(),
        &0.25_f32.to_le_bytes(),
    ]
    .concat();
    let real = [
        &1_i32.to_le_bytes()[..],
        &0_i32.to_le_bytes(),
        &2.5_f32.to_le_bytes(),
        &ChunkWriter::text(b""),
    ]
    .concat();
    let move_to = call(
        &mut writer,
        "ScriptActionFalse",
        2,
        "MOVE_TO",
        &[
            point,
            typed(31, 0, b"SCIENCE_Paradrop1"),
            typed(31, 0, b"SCIENCE_Gone"),
            typed(32, 0, b"Upgrade_AmericaTOWMissile"),
            typed(32, 0, b"Upgrade_Gone"),
            typed(8, 1, b""),
            real,
            typed(42, 0, b"Center"),
            typed(24, 0, b"Tank3 Path"),
            typed(30, 0, b"SuperweaponClusterMines"),
            typed(30, 0, b"SuperweaponGone"),
            typed(38, 0, b"Command_UpgradeControlRods"),
            typed(33, 0, b"Command_Gone"),
        ],
    );
    let script = |name: &[u8], flags: [u8; 6], delay: Option<i32>| {
        let comments = [b"comment", b"if this", b"then do"].map(|text| ChunkWriter::text(text));
        [
            ChunkWriter::text(name),
            comments.concat(),
            flags.to_vec(),
            delay.map_or_else(Vec::new, |delay| delay.to_le_bytes().to_vec()),
        ]
        .concat()
    };
    let top = [
        script(b"Top", [1, 0, 1, 1, 1, 0], Some(5)),
        first,
        second,
        build,
        move_to,
    ]
    .concat();
    let top = writer.chunk("Script", 2, &top);
    let inner = writer.chunk("Script", 1, &script(b"Inner", [0, 1, 0, 0, 1, 0], None));
    let group = [ChunkWriter::text(b"Group"), vec![1, 1], inner].concat();
    let group = writer.chunk("ScriptGroup", 2, &group);
    let america = writer.chunk("ScriptList", 1, &[top, group].concat());
    let china = writer.chunk("ScriptList", 1, &[]);
    let lists = writer.chunk("PlayerScriptsList", 5, &[america, china].concat());
    let faction = writer.entry("playerFaction", 3, &ChunkWriter::text(b"FactionAmerica"));
    let mut names = [
        1_i32.to_le_bytes(),
        i32::try_from(sides.len()).unwrap().to_le_bytes(),
    ]
    .concat();
    for (at, side) in sides.iter().enumerate() {
        names.extend(ChunkWriter::text(side));
        if at == 0 {
            names.extend([&1_u16.to_le_bytes()[..], &faction].concat());
        } else {
            names.extend(0_u16.to_le_bytes());
        }
    }
    let sides = names;
    let sides = writer.chunk("ScriptsPlayers", 2, &sides);
    let text = |writer: &mut ChunkWriter, key: &str, value: &[u8]| {
        writer.entry(key, 3, &ChunkWriter::text(value))
    };
    let entries = [
        text(&mut writer, "teamName", b"USA Team"),
        text(&mut writer, "teamOwner", b"SkirmishAmerica"),
        text(&mut writer, "teamUnitType1", b"AmericaInfantryRanger"),
        writer.entry("teamUnitMinCount1", 1, &2_i32.to_le_bytes()),
        writer.entry("teamUnitMaxCount1", 1, &4_i32.to_le_bytes()),
        text(&mut writer, "teamUnitType2", b"AmericaTankCrusader"),
        writer.entry("teamUnitMinCount3", 1, &9_i32.to_le_bytes()),
        writer.entry("teamUnitMaxCount3", 1, &9_i32.to_le_bytes()),
        text(&mut writer, "teamUnitType4", b"<none>"),
        writer.entry("teamUnitMaxCount4", 1, &3_i32.to_le_bytes()),
        text(&mut writer, "teamUnitType5", b""),
        writer.entry("teamUnitMaxCount5", 1, &2_i32.to_le_bytes()),
        text(&mut writer, "teamUnitType7", b"AmericaVehicleHumvee"),
        writer.entry("teamUnitMaxCount7", 1, &1_i32.to_le_bytes()),
        writer.entry("teamProductionPriority", 1, &100_i32.to_le_bytes()),
        writer.entry(
            "teamProductionPrioritySuccessIncrease",
            1,
            &5_i32.to_le_bytes(),
        ),
        writer.entry(
            "teamProductionPriorityFailureDecrease",
            1,
            &10_i32.to_le_bytes(),
        ),
        writer.entry("teamMaxInstances", 1, &2_i32.to_le_bytes()),
        text(&mut writer, "teamProductionCondition", b"Top"),
        text(&mut writer, "teamOnIdleScript", b"Inner"),
        text(&mut writer, "teamGenericScriptHook1", b"Hook"),
        writer.entry("teamIsAIRecruitable", 0, &[1]),
        text(&mut writer, "teamHome", b"Base"),
        writer.entry("teamAggressiveness", 1, &2_i32.to_le_bytes()),
        writer.entry("teamInitialIdleFrames", 1, &60_i32.to_le_bytes()),
        writer.entry("teamDestroyedThreshold", 2, &0.5_f32.to_le_bytes()),
        writer.entry("teamAttackCommonTarget", 0, &[1]),
        writer.entry("teamAutoReinforce", 0, &[1]),
        writer.entry("teamIsSingleton", 0, &[1]),
        text(&mut writer, "teamTransport", b"AmericaVehicleChinook"),
        text(&mut writer, "teamReinforcementOrigin", b"Landing"),
        writer.entry("teamStartsFull", 0, &[1]),
        writer.entry("teamTransportsExit", 0, &[1]),
        writer.entry("teamDescription", 4, &[1, 0, b'x', 0]),
    ];
    let team = [
        &u16::try_from(entries.len()).unwrap().to_le_bytes()[..],
        &entries.concat(),
    ]
    .concat();
    let teams = writer.chunk("ScriptTeams", 1, &team);
    writer.file(&[lists, sides, teams])
}
