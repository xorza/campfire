use super::*;
use crate::zero_hour::format::look_conditions::LookConditions;
use crate::zero_hour::format::map::chunk_reader::samples::ChunkWriter;
use crate::zero_hour::format::map::map_object::object_state::PanelFlag;
use crate::zero_hour::format::map::map_object::samples::body;
use crate::zero_hour::format::map::mood::Mood;

#[test]
fn an_angle_turns_to_degrees_as_the_game_normalizes_it() {
    // 180/π · 2²⁴ = 961,263,668.78…; π/2 in `f32` is 1.57079637…, past the true 1.57079632…,
    // so 90.0000025… degrees, 1,509,949,482.02… in steps of 2⁻²⁴.
    let degrees = |radians: f32| MapObject::degrees(radians).unwrap().to_bits();
    assert_eq!(degrees(1.0), 961_263_669);
    assert_eq!(degrees(-1.0), -961_263_669);
    assert_eq!(degrees(PI / 2.0), 1_509_949_482);
    assert_eq!(degrees(0.0), 0);
    // 2⁻³⁰ radians is 57.3 · 2⁻³⁰ degrees, 0.89 of a step; 2⁻³¹ is 0.45, rounded to 0.
    assert_eq!(degrees(2.0_f32.powi(-30)), 1);
    assert_eq!(degrees(2.0_f32.powi(-31)), 0);
    assert_eq!(degrees(f32::from_bits(1)), 0);

    // 4.729842 is past π by less than a turn: one step of 2π in `f32`, as the game takes it.
    let past = 4.729_842_f32;
    assert_eq!(MapObject::normalized(past), Some(past - 2.0 * PI));
    assert_eq!(MapObject::normalized(-PI), Some(PI));
    assert_eq!(MapObject::normalized(PI), Some(PI));
    assert_eq!(MapObject::normalized(f32::NAN), Some(0.0));
    assert_eq!(MapObject::normalized(f32::INFINITY), None);
    assert_eq!(MapObject::normalized(f32::NEG_INFINITY), None);
    assert_eq!(MapObject::normalized(1e30), None);
    // At most 32 turns either way: 31.25 turns takes 31 steps of 2π in `f32`, to a quarter
    // turn; 32 turns, the most, takes 32, and the next angle past it is none.
    let turn = 2.0 * PI;
    let stepped = |from: f32, steps: u32| (0..steps).fold(from, |angle, _| angle - turn);
    let quarter = MapObject::normalized(31.25 * turn).unwrap();
    assert_eq!(quarter, stepped(31.25 * turn, 31));
    assert!((quarter - PI / 2.0).abs() < 1e-4, "{quarter}");
    assert_eq!(
        MapObject::normalized(-31.25 * turn),
        Some(-stepped(31.25 * turn, 31))
    );
    let most = 32.0 * turn;
    assert_eq!(MapObject::normalized(most), Some(stepped(most, 32)));
    assert_eq!(MapObject::normalized(most.next_up()), None);
    assert_eq!(MapObject::normalized(33.0 * turn), None);
    assert_eq!(MapObject::normalized(-33.0 * turn), None);
}

#[test]
fn an_object_keeps_each_keys_last_value_and_its_height_unless_past_the_games_bounds() {
    let mut writer = ChunkWriter::default();
    let read = |writer: &ChunkWriter, entries: &[Vec<u8>]| {
        let bytes = body([1.0, 2.0, 0.0], 0.0, 0, "Rock", entries);
        MapObject::read(&mut ChunkReader::new(&bytes), &writer.table()).unwrap()
    };
    let id = writer.entry("waypointID", 1, &7_i32.to_le_bytes());
    let name = writer.entry("waypointName", 3, &ChunkWriter::text(b"Start"));
    let as_real = writer.entry("waypointID", 2, &1.0_f32.to_le_bytes());
    let mut label = |at: u8, text: &[u8]| {
        let key = format!("waypointPathLabel{at}");
        writer.entry(&key, 3, &ChunkWriter::text(text))
    };
    // The labels keep their order, past an empty one, and a third set twice keeps its last.
    let labels = [
        label(3, b"Lost"),
        label(1, b"Center1"),
        label(2, b""),
        label(3, b"Flank1"),
    ];
    let both_ways = writer.entry("waypointPathBiDirectional", 0, &[1]);
    let mut entries = vec![id.clone(), name.clone(), both_ways];
    entries.extend(labels);
    let waypoint = read(&writer, &entries);
    assert_eq!(waypoint.name, None);
    // An object's name keeps its case and reads its bytes as Latin-1; one set again as a number
    // names none, as does an empty one.
    let mut object_name = |text: &[u8]| writer.entry("objectName", 3, &ChunkWriter::text(text));
    let garrison = object_name(b"Player1 Garrison1");
    let accented = object_name(b"Caf\xe9 1");
    let empty = object_name(b"");
    let as_int = writer.entry("objectName", 1, &3_i32.to_le_bytes());
    let named = |entries: &[Vec<u8>]| read(&writer, entries).name;
    assert_eq!(
        named(std::slice::from_ref(&garrison)),
        Some("Player1 Garrison1".to_owned())
    );
    assert_eq!(named(&[accented]), Some("Café 1".to_owned()));
    assert_eq!(named(&[garrison.clone(), as_int]), None);
    assert_eq!(named(&[garrison, empty]), None);
    // Its owner names its team as the file writes it, and none of another type, as the game's
    // `Dict` gives an empty text for one.
    let owner = writer.entry("originalOwner", 3, &ChunkWriter::text(b"teamThe_Player"));
    let as_bool = writer.entry("originalOwner", 0, &[1]);
    assert_eq!(
        read(&writer, std::slice::from_ref(&owner)).owner,
        "teamThe_Player"
    );
    assert_eq!(read(&writer, &[owner, as_bool]).owner, "");
    assert_eq!(waypoint.owner, "");
    assert_eq!(
        waypoint.waypoint,
        Some(Waypoint {
            id: 7,
            name: b"Start".to_vec(),
            labels: vec![b"Center1".to_vec(), b"Flank1".to_vec()],
            both_ways: true,
        })
    );
    // An id set again as a real makes no waypoint, as the game's `Dict` keeps the last type.
    assert_eq!(read(&writer, &[id, as_real, name]).waypoint, None);
    // `handleNameChange` renames two templates, each matched of its case alone.
    let template = |name: &str| {
        let bytes = body([0.0; 3], 0.0, 0, name, &[]);
        let object = MapObject::read(&mut ChunkReader::new(&bytes), &writer.table());
        object.unwrap().template
    };
    assert_eq!(template("AmericaTankLeopard"), "AmericaTankCrusader");
    assert_eq!(template("AmericaVehicleHumVee"), "AmericaVehicleHumvee");
    assert_eq!(template("AmericaVehicleHumvee"), "AmericaVehicleHumvee");
    assert_eq!(template("americatankleopard"), "americatankleopard");

    // The game drops an object past −1,000 or 1,593.75, not one at either, nor a NaN height,
    // whose placement the engine cannot hold.
    let at = |z: f32| MapObject {
        position: [0.0, 0.0, z],
        ..waypoint.clone()
    };
    assert!(at(-1000.0).is_kept() && at(1593.75).is_kept() && at(f32::NAN).is_kept());
    assert!(!at(-1000.1).is_kept() && !at(1594.0).is_kept());
    assert_eq!(at(f32::NAN).placement(), None);
}

#[test]
fn an_object_keeps_the_properties_that_make_it_other_than_its_template() {
    let mut writer = ChunkWriter::default();
    let int = |value: i32| value.to_le_bytes().to_vec();
    let mut entry = |key: &str, kind: u8, value: Vec<u8>| writer.entry(key, kind, &value);
    // Each flag is kept at its last value, at its default too; as another type it is none.
    let flags = [
        entry("objectEnabled", 0, vec![0]),
        entry("objectPowered", 0, vec![1]),
        entry("objectIndestructible", 0, vec![0]),
        entry("objectIndestructible", 0, vec![1]),
        entry("objectUnsellable", 0, vec![1]),
        entry("objectSelectable", 0, vec![0]),
        entry("objectRecruitableAI", 0, vec![0]),
        entry("objectTargetable", 0, vec![1]),
        entry("objectTargetable", 1, int(1)),
    ];
    // The editor's own values change nothing but the mood, normal over its team's: a most health
    // of -1, and a mood, a time and a weather of 0.
    let defaults = [
        entry("objectMaxHPs", 1, int(-1)),
        entry("objectAggressiveness", 1, int(0)),
        entry("objectTime", 1, int(0)),
        entry("objectWeather", 1, int(0)),
        entry("objectGrantUpgrade0", 3, ChunkWriter::text(b"")),
        entry("objectStoppingDistance", 2, 1.0_f32.to_le_bytes().to_vec()),
    ];
    let given = [
        entry("objectInitialHealth", 1, int(25)),
        entry("objectVeterancy", 1, int(2)),
        entry("objectMaxHPs", 1, int(500)),
        entry("objectAggressiveness", 1, int(-2)),
        entry("objectVisualRange", 1, int(300)),
        entry("objectShroudClearingDistance", 1, int(300)),
        entry("objectGrantUpgrade1", 3, ChunkWriter::text(b"Upgrade_X")),
        entry("objectWeather", 1, int(2)),
        entry("objectTime", 1, int(1)),
    ];
    // A most health of another type, or the editor's −1 after one, is none; of 0, one.
    let mosts = [
        entry("objectMaxHPs", 2, 1.0_f32.to_le_bytes().to_vec()),
        entry("objectMaxHPs", 1, int(0)),
    ];
    let sights = [
        entry("objectShroudClearingDistance", 1, int(-5)),
        entry(
            "objectShroudClearingDistance",
            2,
            1.0_f32.to_le_bytes().to_vec(),
        ),
    ];
    let watches = [
        entry("objectVisualRange", 1, int(-5)),
        entry("objectVisualRange", 2, 1.0_f32.to_le_bytes().to_vec()),
    ];
    let moods = [
        entry("objectAggressiveness", 1, int(7)),
        entry("objectAggressiveness", 2, 1.0_f32.to_le_bytes().to_vec()),
    ];
    let owns = [
        entry("objectTime", 1, int(2)),
        entry("objectWeather", 1, int(1)),
        entry("objectTime", 1, int(3)),
        entry("objectWeather", 2, 1.0_f32.to_le_bytes().to_vec()),
    ];
    let mut grant = |place: &str, upgrade: &str| {
        let key = format!("objectGrantUpgrade{place}");
        entry(&key, 3, ChunkWriter::text(upgrade.as_bytes()))
    };
    let granted = [
        grant("1", "Upgrade_B"),
        grant("0", "Upgrade_A"),
        grant("3", "Upgrade_D"),
        grant("01", "Upgrade_X"),
        grant("+2", "Upgrade_X"),
    ];
    let unset = grant("1", "");
    let retyped = [granted[1].clone(), entry("objectGrantUpgrade0", 1, int(3))];
    let state = |entries: &[Vec<u8>]| {
        let bytes = body([0.0; 3], 0.0, 0, "Rock", entries);
        let object = MapObject::read(&mut ChunkReader::new(&bytes), &writer.table());
        object.unwrap().state
    };
    assert_eq!(
        state(&flags).flags,
        BTreeMap::from([
            (PanelFlag::Enabled, false),
            (PanelFlag::Powered, true),
            (PanelFlag::Indestructible, true),
            (PanelFlag::Unsellable, true),
            (PanelFlag::Selectable, false),
            (PanelFlag::Recruitable, false),
        ])
    );
    let empty = ObjectState {
        grants: BTreeMap::from([(0, String::new())]),
        mood: Some(Mood::Normal),
        ..ObjectState::default()
    };
    assert_eq!(state(&defaults), empty);
    assert_eq!(state(&defaults).upgrades().count(), 0);
    let held = state(&given);
    assert_eq!((held.health_percent, held.veterancy), (Some(25), 2));
    assert_eq!(held.most_health, Some(500));
    // Its own sight of 300; one below 0 is 0, and of another type none.
    assert_eq!(held.sight, Some(300));
    assert_eq!(empty.sight, None);
    assert_eq!(state(std::slice::from_ref(&sights[0])).sight, Some(0));
    assert_eq!(state(&[given[5].clone(), sights[1].clone()]).sight, None);
    // Its own watch of 300, of `objectVisualRange` apart from its sight; one below 0 is 0, and of
    // another type none.
    let watch = |entry: &Vec<u8>| state(std::slice::from_ref(entry)).watch;
    assert_eq!((held.watch, empty.watch), (Some(300), None));
    assert_eq!(watches.each_ref().map(watch), [Some(0), None]);
    let most = |value: &Vec<u8>| state(&[given[2].clone(), value.clone()]).most_health;
    assert_eq!(most(&mosts[0]), None);
    assert_eq!(most(&defaults[0]), None);
    assert_eq!(most(&mosts[1]), Some(0));
    assert!(held.others.is_empty());
    // Its own snow of a weather of 2 and its own day of a time of 1; the editor's 0, of
    // neither, and a value past 2 or of another type, of neither too.
    assert_eq!((held.snow, held.night), (Some(true), Some(false)));
    assert_eq!((empty.snow, empty.night), (None, None));
    let own = |entry: &Vec<u8>| {
        let state = state(std::slice::from_ref(entry));
        [state.night, state.snow]
    };
    assert_eq!(own(&owns[0]), [Some(true), None]);
    assert_eq!(own(&owns[1]), [None, Some(false)]);
    assert_eq!(own(&owns[2]), [None, None]);
    assert_eq!(own(&owns[3]), [None, None]);
    // A later default takes an earlier value back.
    let back = [given[7].clone(), defaults[3].clone()];
    assert_eq!(state(&back).snow, None);
    // The conditions a look draws in: the map's, but its own.
    let map = LookConditions {
        night: true,
        snow: false,
    };
    let drawn = held.look(map);
    assert_eq!((drawn.night, drawn.snow), (false, true));
    assert_eq!(empty.look(map), map);
    // Its mood of −2 sleeps; a later 0 is normal, a value past the moods normal too, and one of
    // another type none.
    assert_eq!(held.mood, Some(Mood::Sleep));
    let mood = |value: Vec<u8>| state(&[given[3].clone(), value]).mood;
    assert_eq!(mood(defaults[1].clone()), Some(Mood::Normal));
    assert_eq!(mood(moods[0].clone()), Some(Mood::Normal));
    assert_eq!(mood(moods[1].clone()), None);
    let moods = (-3..=3).map(Mood::of).collect::<Vec<_>>();
    let all = [
        Mood::Normal,
        Mood::Sleep,
        Mood::Passive,
        Mood::Normal,
        Mood::Alert,
        Mood::Aggressive,
        Mood::Normal,
    ];
    assert_eq!(moods, all);
    // The upgrades given are those from `objectGrantUpgrade0` on, up to the first missing or
    // empty, in the order of their places, whatever the map's order; a key of a leading 0 or a
    // sign is no place, and a value of another type takes a place's upgrade back. The given
    // upgrade of place 1 alone, with no 0, is none.
    assert_eq!(held.upgrades().count(), 0);
    let upgrades = |entries: &[Vec<u8>]| {
        let state = state(entries);
        state.upgrades().map(str::to_owned).collect::<Vec<_>>()
    };
    assert_eq!(upgrades(&granted), ["Upgrade_A", "Upgrade_B"]);
    let gap = [granted[1].clone(), unset, granted[2].clone()];
    assert_eq!(upgrades(&gap), ["Upgrade_A"]);
    assert_eq!(upgrades(&retyped), Vec::<String>::new());

    // A script's name of a flag is whole and of its case.
    assert_eq!(
        PanelFlag::named("Player Targetable"),
        Some(PanelFlag::Targetable)
    );
    assert_eq!(
        PanelFlag::named("AI Recruitable"),
        Some(PanelFlag::Recruitable)
    );
    assert_eq!(PanelFlag::named("enabled"), None);
}

#[test]
fn a_position_reads_exactly_in_the_game_s_frame() {
    let object = MapObject {
        position: [30.0, 20.0, -4.5],
        angle: PI / 2.0,
        flags: 0,
        template: "Rock".to_owned(),
        name: None,
        waypoint: None,
        owner: String::new(),
        state: ObjectState::default(),
    };
    let placement = object.placement().unwrap();
    assert_eq!(placement.ground, [Num::int(30), Num::int(20)]);
    assert_eq!(placement.height, Num::int(-9) / Num::int(2));
    assert_eq!(placement.degrees.to_bits(), 1_509_949_482);
    assert_eq!(placement.radians, PI / 2.0);
    // An angle past a half turn normalizes by a whole turn, as the game's: 3π/2 is −π/2 in
    // `f32` steps, 3π/2 − 2π.
    let turned = MapObject {
        angle: 3.0 * PI / 2.0,
        ..object.clone()
    };
    assert_eq!(
        turned.placement().unwrap().radians,
        3.0 * PI / 2.0 - 2.0 * PI
    );
    // The ends of a drawn bridge, apart from a road's.
    let flagged = |flags| MapObject {
        flags,
        ..object.clone()
    };
    let ends = |object: &MapObject| [object.is_bridge_start(), object.is_bridge_end()];
    assert_eq!(ends(&flagged(0x10)), [true, false]);
    assert_eq!(ends(&flagged(0x20)), [false, true]);
    assert_eq!(ends(&flagged(0x02 | 0x04)), [false, false]);
    assert!(flagged(0x10).is_road_or_bridge() && flagged(0x20).is_road_or_bridge());
    let far = MapObject {
        position: [f32::INFINITY, 0.0, 0.0],
        ..object
    };
    assert_eq!(far.placement(), None);
}
