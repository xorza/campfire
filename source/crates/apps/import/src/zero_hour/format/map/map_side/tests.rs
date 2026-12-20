use std::collections::BTreeSet;

use super::*;
use crate::zero_hour::format::map::chunk_reader::samples::ChunkWriter;

#[test]
fn a_sides_list_reads_each_side_s_human_flag_and_relations_and_each_team_s_owner() {
    let mut writer = ChunkWriter::default();
    let text = |writer: &mut ChunkWriter, key: &str, value: &[u8]| {
        writer.entry(key, 3, &ChunkWriter::text(value))
    };
    let dict = |entries: &[Vec<u8>]| {
        let count = u16::try_from(entries.len()).unwrap().to_le_bytes();
        [&count[..], &entries.concat()].concat()
    };
    let count = |count: i32| count.to_le_bytes().to_vec();
    // The neutral side; The_Player, whom a person plays, in blue, `0x004368fe`, its enemies
    // between spaces and a tab, and its allies' list of no name; and GLA, whose human flag is an
    // integer, which the game's `Dict` reads as false, as it reads a list or a color of another
    // type as empty, and whose build list
    // holds a barracks standing at the start, named, at half its health and unsellable, and a
    // power plant of unlimited rebuilds, its script `<none>`.
    let neutral = [text(&mut writer, "playerName", b"")];
    let player = [
        text(&mut writer, "playerName", b"The_Player"),
        text(&mut writer, "playerFaction", b"FactionAmerica"),
        writer.entry("playerColor", 1, &0x0043_68fe_i32.to_le_bytes()),
        writer.entry("playerIsHuman", 0, &[1]),
        text(&mut writer, "playerEnemies", b" GLA  Capturables\t"),
        text(&mut writer, "playerAllies", b""),
    ];
    let gla = [
        text(&mut writer, "playerName", b"GLA"),
        writer.entry("playerIsHuman", 1, &1_i32.to_le_bytes()),
        text(&mut writer, "playerColor", b"red"),
        text(&mut writer, "playerAllies", b"China"),
        writer.entry("playerEnemies", 1, &2_i32.to_le_bytes()),
    ];
    let mut builds = count(2);
    let entry = |name: &[u8], kind: &[u8], numbers: [f32; 4]| {
        let mut bytes = [ChunkWriter::text(name), ChunkWriter::text(kind)].concat();
        for number in numbers {
            bytes.extend(number.to_le_bytes());
        }
        bytes
    };
    builds.extend(entry(b"GB01", b"GLABarracks", [100.5, -20.0, 7.0, 1.5]));
    builds.extend([1]);
    builds.extend(3_u32.to_le_bytes());
    builds.extend(ChunkWriter::text(b""));
    builds.extend(50_i32.to_le_bytes());
    builds.extend([1, 1, 1]);
    builds.extend(entry(b"", b"GLAPowerPlant", [0.0, 8.25, 0.0, -0.5]));
    builds.extend([0]);
    builds.extend(u32::MAX.to_le_bytes());
    builds.extend(ChunkWriter::text(b"<none>"));
    builds.extend(100_i32.to_le_bytes());
    builds.extend([0, 0, 1]);
    let mut body = count(3);
    for (side, build_list) in [
        (&neutral[..], count(0)),
        (&player, count(0)),
        (&gla, builds),
    ] {
        body.extend(dict(side));
        body.extend(build_list);
    }
    // The teams: the neutral side's default, The_Player's, and one of GLA's own.
    let teams = [
        ("team", ""),
        ("teamThe_Player", "The_Player"),
        ("Squad", "GLA"),
    ];
    body.extend(count(3));
    for (name, owner) in teams {
        let entries = [
            text(&mut writer, "teamName", name.as_bytes()),
            text(&mut writer, "teamOwner", owner.as_bytes()),
        ];
        body.extend(dict(&entries));
    }
    let chunk = writer.chunk("SidesList", 3, &body);
    let raw = ChunkReader::new(&chunk).chunk().unwrap();
    let read = MapSide::read_all(raw, &writer.table()).unwrap();
    let names = |names: &[&str]| {
        names
            .iter()
            .map(|&name| name.to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        read.sides,
        [
            MapSide::default(),
            MapSide {
                name: "The_Player".to_owned(),
                faction: "FactionAmerica".to_owned(),
                color: Some([0x43, 0x68, 0xfe]),
                is_human: true,
                enemies: names(&["GLA", "Capturables"]),
                ..MapSide::default()
            },
            MapSide {
                name: "GLA".to_owned(),
                allies: names(&["China"]),
                build_list: vec![
                    MapBuild {
                        name: "GB01".to_owned(),
                        kind: "GLABarracks".to_owned(),
                        point: [100.5, -20.0],
                        angle: 1.5,
                        initially_built: true,
                        rebuilds: 3,
                        script: String::new(),
                        health_percent: 50,
                        unsellable: true,
                    },
                    MapBuild {
                        name: String::new(),
                        kind: "GLAPowerPlant".to_owned(),
                        point: [0.0, 8.25],
                        angle: -0.5,
                        initially_built: false,
                        rebuilds: MapBuild::UNLIMITED,
                        script: "<none>".to_owned(),
                        health_percent: 100,
                        unsellable: false,
                    },
                ],
                ..MapSide::default()
            },
        ]
    );
    let team = |(name, owner): (&str, &str)| TeamTemplate {
        name: name.to_owned(),
        owner: owner.to_owned(),
        ..TeamTemplate::default()
    };
    assert_eq!(read.teams, teams.map(team));
    // The barracks keeps its health and its flag, and the power plant's `<none>` names no script.
    let [barracks, plant] = [0, 1].map(|at| read.sides[2].build_list[at].state());
    assert_eq!(barracks.health_percent, Some(50));
    assert_eq!(
        barracks.flags,
        BTreeMap::from([(PanelFlag::Unsellable, true)])
    );
    assert!(barracks.others.is_empty());
    assert_eq!(plant.health_percent, Some(100));
    assert!(plant.others.is_empty());
    let scripted = MapBuild {
        script: "Rebuild".to_owned(),
        ..read.sides[2].build_list[1].clone()
    };
    assert_eq!(
        scripted.state().others,
        BTreeSet::from([ObjectProperty::Script])
    );
    assert_eq!(
        read.sides[2].build_list[0].ground(),
        Some([Num::int(201) / Num::int(2), Num::int(-20)])
    );
}
