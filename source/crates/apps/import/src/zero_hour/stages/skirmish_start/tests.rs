use super::*;
use crate::zero_hour::format::ini::locomotor_ini::samples::LOCOMOTORS;
use crate::zero_hour::format::ini::object_ini::ObjectIni;
use crate::zero_hour::format::ini::object_ini::samples::{DEFAULT_OBJECTS, MORE_OBJECTS, OBJECTS};
use crate::zero_hour::format::ini::player_template_ini::samples::PLAYER_TEMPLATES;
use crate::zero_hour::samples::declared;

#[test]
fn a_skirmish_starts_each_playable_faction_with_its_objects_and_offset() {
    let start_of = |templates: &str, challenge: &str| {
        let mut rules = ZeroHourRules {
            ..ZeroHourRules::of_objects(ObjectIni::of(&[DEFAULT_OBJECTS, MORE_OBJECTS, OBJECTS]))
        };
        rules.locomotors.read(LOCOMOTORS.as_bytes()).unwrap();
        rules.templates.read(templates.as_bytes()).unwrap();
        rules.challenge.read(challenge.as_bytes()).unwrap();
        SkirmishStart::of(&rules, &mut ImportNames::default())
    };
    let start = |templates: &str| start_of(templates, "");
    // America's command center, turned to its −135°, of a sphere of radius 25, and its dozer,
    // 12.5 m along +z, on a ring of 25 × 0.7 and 25 × 1.3, 17.4999997 and 32.4999988, which
    // 32 bits round to 17.5 and 32.5; the observer, which no player plays, is no faction.
    let name = declared;
    let america = FactionStart {
        name: name("america"),
        building: name("americacommandcenter"),
        units: vec![name("americavehicledozer")],
        angle: Num::int(-135),
        offset: Num::int(25) / Num::int(2),
        inner: Num::int(35) / Num::int(2),
        outer: Num::int(65) / Num::int(2),
        side: Some("America".to_owned()),
        base_side: Some("USA".to_owned()),
        locked: false,
    };
    assert_eq!(
        start(PLAYER_TEMPLATES).unwrap(),
        SkirmishStart {
            factions: vec![america],
        }
    );
    // The factions in the order the files first define them, each named by its template's
    // name less its lead `Faction`, or whole when it has none.
    let more = format!(
        "{PLAYER_TEMPLATES}PlayerTemplate Rebels\n PlayableSide = Yes\n \
             StartingBuilding = AmericaCommandCenter\nEnd\n"
    );
    let factions = start(&more).unwrap().factions;
    let names: Vec<&str> = factions
        .iter()
        .map(|faction| faction.name.as_str())
        .collect();
    assert_eq!(names, ["america", "rebels"]);
    assert!(factions[1].units.is_empty());
    // A locked one is a faction, and none that a setup lists or a random pick draws; a game that
    // locks them all has none to pick.
    let locking = |names: &[&str]| {
        let personas = (names.iter().enumerate())
            .map(|(at, name)| format!(" GeneralPersona{at}\n PlayerTemplate = {name}\n END\n"));
        format!("ChallengeGenerals\n{}END\n", personas.collect::<String>())
    };
    let locked = start_of(&more, &locking(&["Rebels"])).unwrap();
    assert_eq!(locked.factions.len(), 2);
    let open: Vec<&str> = locked.open().map(|faction| faction.name.as_str()).collect();
    assert_eq!(open, ["america"]);
    let refused = start_of(&more, &locking(&["Rebels", "FactionAmerica"]));
    assert!(
        matches!(refused, Err(ZeroHourError::NoFaction)),
        "{refused:?}"
    );
    // No template a player plays, or one of no building, is refused.
    let refused = start("PlayerTemplate FactionChina\n StartingBuilding = Lost\nEnd\n");
    assert!(
        matches!(refused, Err(ZeroHourError::NoFaction)),
        "{refused:?}"
    );
    let refused = start("PlayerTemplate FactionAmerica\n PlayableSide = Yes\nEnd\n");
    assert!(
        matches!(&refused, Err(ZeroHourError::NoStart(name)) if name == "FactionAmerica"),
        "{refused:?}"
    );
    for templates in [
        "PlayerTemplate FactionAmerica\n PlayableSide = Yes\n StartingBuilding = Lost\nEnd\n",
        "PlayerTemplate FactionAmerica\n PlayableSide = Yes\n \
             StartingBuilding = AmericaCommandCenter\n StartingUnit0 = Lost\nEnd\n",
    ] {
        let refused = start(templates);
        assert!(
            matches!(&refused, Err(ZeroHourError::NoStartObject(name)) if name == "Lost"),
            "{refused:?}"
        );
    }
}
