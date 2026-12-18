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
    // The neutral side; The_Player, whom a person plays, its enemies between spaces and a tab,
    // and its allies' list of no name; and GLA, whose human flag is an integer, which the game's
    // `Dict` reads as false, as it reads a list of another type as empty. Each has no build list.
    let neutral = [text(&mut writer, "playerName", b"")];
    let player = [
        text(&mut writer, "playerName", b"The_Player"),
        text(&mut writer, "playerFaction", b"FactionAmerica"),
        writer.entry("playerIsHuman", 0, &[1]),
        text(&mut writer, "playerEnemies", b" GLA  Capturables\t"),
        text(&mut writer, "playerAllies", b""),
    ];
    let gla = [
        text(&mut writer, "playerName", b"GLA"),
        writer.entry("playerIsHuman", 1, &1_i32.to_le_bytes()),
        text(&mut writer, "playerAllies", b"China"),
        writer.entry("playerEnemies", 1, &2_i32.to_le_bytes()),
    ];
    let mut body = count(3);
    for side in [&neutral[..], &player, &gla] {
        body.extend(dict(side));
        body.extend(count(0));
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
                is_human: true,
                enemies: names(&["GLA", "Capturables"]),
                ..MapSide::default()
            },
            MapSide {
                name: "GLA".to_owned(),
                allies: names(&["China"]),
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
}
