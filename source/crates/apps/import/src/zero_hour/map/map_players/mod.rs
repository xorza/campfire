use std::collections::BTreeMap;

use campfire_common::DeclaredName;
use campfire_mode::{MapPlayerData, MapPlays, RelationData};
use campfire_values::Relation;

use crate::zero_hour::error::MapError;
use crate::zero_hour::format::ini::player_template_ini::PlayerTemplateIni;
use crate::zero_hour::format::map::map_side::MapSide;
use crate::zero_hour::format::map::team_template::TeamTemplate;
use crate::zero_hour::stages::skirmish_start::FactionStart;
use crate::zero_hour::types::import_team::{ImportTeam, SIDES};

/// The players of a map no skirmish plays, as `PlayerList::newGame` makes a player of each of its
/// named sides, each of a team of its own, in their order: the first human side's played by a
/// person, or the first side's when none is human, and every other's by no one; each side's
/// faction its pick when a player may play its template, and the color each wears; how each pair
/// of their teams regard each other; and the owner of each of the map's teams, by its name
/// (campaign.md, A side is a player of its own team; campaign.md, A map's player wears its side's
/// color).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct MapPlayers {
    pub(crate) players: Vec<MapPlayerData>,
    pub(crate) colors: Vec<[u8; 3]>,
    pub(crate) relations: Vec<RelationData>,
    owners: BTreeMap<String, SideOwner>,
}

/// The player a map's team stands for: its place among the map's players, and its team.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SideOwner {
    pub(crate) owner: u32,
    pub(crate) team: DeclaredName,
}

impl MapPlayers {
    /// The players of `sides` and their `teams`, each side's faction a pick when `templates`
    /// lists it as one a player plays; an error for more named sides than a game's players.
    pub(crate) fn of(
        sides: &[MapSide],
        teams: &[TeamTemplate],
        templates: &PlayerTemplateIni,
    ) -> Result<Self, MapError> {
        let named: Vec<&MapSide> = sides.iter().filter(|side| !side.name.is_empty()).collect();
        if named.len() > usize::from(SIDES) {
            return Err(MapError::Sides(named.len()));
        }
        // The first human side is the person's, or the first side when none is.
        let person = named.iter().position(|side| side.is_human).unwrap_or(0);
        let team = |at: usize| {
            let slot = u8::try_from(at + 1).expect("at most `SIDES` sides");
            ImportTeam::Player(slot).name()
        };
        let mut players = Vec::with_capacity(named.len());
        let mut colors = Vec::with_capacity(named.len());
        for (at, side) in named.iter().enumerate() {
            // `Player::init` gives the template's `PreferredColor`, black when it gives none, and
            // the neutral player's white for a faction of no template; `initFromDict` then the
            // side's own.
            let template = templates.named(&side.faction);
            let preferred =
                template.map_or([u8::MAX; 3], |template| template.color.unwrap_or([0; 3]));
            colors.push(side.color.unwrap_or(preferred));
            let playable = templates.playable().any(|(name, _)| name == side.faction);
            let faction = playable.then(|| FactionStart::name_of(&side.faction));
            let faction = faction.transpose()?;
            players.push(MapPlayerData {
                name: side.name.clone(),
                team: team(at),
                plays: if at == person {
                    MapPlays::Person
                } else {
                    MapPlays::Nobody
                },
                picks: faction
                    .into_iter()
                    .map(|faction| (FactionStart::choice(), faction))
                    .collect(),
            });
        }
        let mut relations = Vec::new();
        for (at, side) in named.iter().enumerate() {
            for (other_at, other) in named.iter().enumerate().skip(at + 1) {
                let relation = Self::regard(side, other);
                let back = Self::regard(other, side);
                relations.push(RelationData {
                    teams: [team(at), team(other_at)],
                    relation,
                    back: (back != relation).then_some(back),
                    vision: true,
                });
            }
        }
        let owners = (teams.iter())
            .filter_map(|map_team| {
                let at = named.iter().position(|side| side.name == map_team.owner)?;
                let owner = SideOwner {
                    owner: u32::try_from(at).expect("at most `SIDES` sides"),
                    team: team(at),
                };
                Some((map_team.name.clone(), owner))
            })
            .collect();
        Ok(Self {
            players,
            colors,
            relations,
            owners,
        })
    }

    /// The player that owns an object placed on the team or the side `name`, none for the
    /// neutral side's and for a name no team holds, which the game places on the neutral
    /// side's team (`PlayerList::validateTeam`).
    pub(crate) fn owner_of(&self, name: &str) -> Option<&SideOwner> {
        self.owners.get(name)
    }

    /// How `side` regards `other`, as `PlayerList::newGame` sets its relation: an enemy when its
    /// enemies name it, after its allies, an ally when its allies do, and neutral else.
    pub(crate) fn regard(side: &MapSide, other: &MapSide) -> Relation {
        let names = |names: &[String]| names.contains(&other.name);
        if names(&side.enemies) {
            Relation::Hostile
        } else if names(&side.allies) {
            Relation::Friendly
        } else {
            Relation::Neutral
        }
    }
}

#[cfg(test)]
mod tests;
