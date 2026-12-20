use super::*;
use crate::zero_hour::format::ini::player_template_ini::samples::PLAYER_TEMPLATES;

fn side(name: &str, faction: &str, allies: &[&str], enemies: &[&str]) -> MapSide {
    let names = |names: &[&str]| names.iter().map(|&name| name.to_owned()).collect();
    MapSide {
        name: name.to_owned(),
        faction: faction.to_owned(),
        allies: names(allies),
        enemies: names(enemies),
        ..MapSide::default()
    }
}

fn templates() -> PlayerTemplateIni {
    let mut templates = PlayerTemplateIni::default();
    templates.read(PLAYER_TEMPLATES.as_bytes()).unwrap();
    templates
}

#[test]
fn each_named_side_is_a_player_of_its_own_team_and_each_pair_regards_as_its_sides_do() {
    // The neutral side; Civ, of the observer's template, which no player plays; The_Player, of
    // America's, whom a person plays; GLA, of a template the install lacks; and Ally, of
    // America's, in a color of its own. GLA calls The_Player and Ally enemies and Civ an ally; The_Player calls GLA an
    // enemy; Ally calls The_Player and GLA allies.
    let mut player = side("The_Player", "FactionAmerica", &[], &["GLA"]);
    player.is_human = true;
    let sides = [
        MapSide::default(),
        side("Civ", "FactionObserver", &[], &[]),
        player,
        side("GLA", "FactionGLA", &["Civ"], &["The_Player", "Ally"]),
        MapSide {
            color: Some([1, 2, 3]),
            ..side("Ally", "FactionAmerica", &["The_Player", "GLA"], &[])
        },
    ];
    let team = |name: &str, owner: &str| TeamTemplate {
        name: name.to_owned(),
        owner: owner.to_owned(),
        ..TeamTemplate::default()
    };
    let teams = [
        team("team", ""),
        team("teamThe_Player", "The_Player"),
        team("Raiders", "GLA"),
        team("Ghosts", "Nobody"),
    ];
    let read = MapPlayers::of(&sides, &teams, &templates()).unwrap();
    let declared = |name: &str| DeclaredName::new(name).unwrap();
    let america = BTreeMap::from([(declared("faction"), declared("america"))]);
    let player = |name: &str, team: &str, plays, picks: &BTreeMap<_, _>| MapPlayerData {
        name: name.to_owned(),
        team: declared(team),
        plays,
        picks: picks.clone(),
    };
    let none = BTreeMap::new();
    assert_eq!(
        read.players,
        [
            player("Civ", "player_1", MapPlays::Nobody, &none),
            player("The_Player", "player_2", MapPlays::Person, &america),
            player("GLA", "player_3", MapPlays::Nobody, &none),
            player("Ally", "player_4", MapPlays::Nobody, &america),
        ]
    );
    // Civ wears its template's color, of none, black; The_Player America's blue; GLA, of no
    // template, the neutral player's white; and Ally its side's own.
    assert_eq!(
        read.colors,
        [[0, 0, 0], [0, 0, 255], [255, 255, 255], [1, 2, 3]]
    );
    // Each pair once, the earlier side first: how it regards the other, and, where the other
    // regards it otherwise, how that does.
    let pair = |a: &str, b: &str, relation, back| RelationData {
        teams: [declared(a), declared(b)],
        relation,
        back,
        vision: true,
    };
    assert_eq!(
        read.relations,
        [
            pair("player_1", "player_2", Relation::Neutral, None),
            pair(
                "player_1",
                "player_3",
                Relation::Neutral,
                Some(Relation::Friendly)
            ),
            pair("player_1", "player_4", Relation::Neutral, None),
            pair("player_2", "player_3", Relation::Hostile, None),
            pair(
                "player_2",
                "player_4",
                Relation::Neutral,
                Some(Relation::Friendly)
            ),
            pair(
                "player_3",
                "player_4",
                Relation::Hostile,
                Some(Relation::Friendly)
            ),
        ]
    );
    // A team of a side is its player's, and the neutral side's team, a team of a side the map
    // lacks and a name of no team are no player's.
    assert_eq!(
        read.owner_of("teamThe_Player"),
        Some(&SideOwner {
            owner: 1,
            team: declared("player_2"),
        })
    );
    assert_eq!(
        read.owner_of("Raiders"),
        Some(&SideOwner {
            owner: 2,
            team: declared("player_3"),
        })
    );
    for name in ["team", "Ghosts", "teamGhost", ""] {
        assert_eq!(read.owner_of(name), None);
    }

    // With no human side, the first side's player is the person's; a map of no named side has
    // no player.
    let mut unplayed = sides.clone();
    unplayed[2].is_human = false;
    let read = MapPlayers::of(&unplayed, &teams, &templates()).unwrap();
    let plays: Vec<MapPlays> = read.players.iter().map(|player| player.plays).collect();
    assert_eq!(
        plays,
        [
            MapPlays::Person,
            MapPlays::Nobody,
            MapPlays::Nobody,
            MapPlays::Nobody
        ]
    );
    let neutral = MapPlayers::of(&sides[..1], &teams, &templates()).unwrap();
    assert_eq!(neutral, MapPlayers::default());
    // Fifteen named sides beside the neutral one make fifteen players; a sixteenth is refused.
    let named = |count: usize| {
        let named = (0..count).map(|at| side(&format!("S{at}"), "", &[], &[]));
        [MapSide::default()]
            .into_iter()
            .chain(named)
            .collect::<Vec<_>>()
    };
    let fifteen = MapPlayers::of(&named(15), &[], &templates()).unwrap();
    assert_eq!(fifteen.players.len(), 15);
    assert_eq!(fifteen.players[14].team, declared("player_15"));
    assert_eq!(
        MapPlayers::of(&named(16), &[], &templates()),
        Err(MapError::Sides(16))
    );
}
