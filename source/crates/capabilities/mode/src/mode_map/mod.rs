use std::collections::BTreeMap;
use std::sync::Arc;

use campfire_common::{DeclaredName, PlayerSlot};
use campfire_declarations::{BookAt, BookCx, BookError, BookPlace, ById, Fact};
use campfire_math::Num;
use campfire_navigation::{MarkerPoint, NavigationBook, Paths, PlacedBody, RailBook, RailcarSpec};
use campfire_units::{BodyForm, MapPoint, MapRegion, RegionBook, Variation, Variations};
use campfire_values::{
    NameId, Names, NamesError, RegionId, Relations, Team, TypeScope, UnitType, VisionShare,
};

use crate::error::ModeError;
use crate::map_data::MapData;
use crate::map_markers::MapMarkers;
use crate::map_player::MapPlayer;
use crate::marker_spec::MarkerSpec;
use crate::mode_data::ModeData;
use crate::mode_teams::ModeTeams;
use crate::placed_unit::{PlacedPath, PlacedRailcar, PlacedUnit};
use crate::relation_data::RelationData;
use crate::team_manifest::TeamManifest;

/// What a mode's map resolves from: the map, the relations of the mode's teams, the teams' names,
/// the map's paths, when it has them, its rails with the railcars of the mode's unit types, when a
/// type is one, and the variations of the mode's unit types, when a type has some.
#[derive(Debug)]
pub struct MapInput<'a> {
    pub map: &'a MapData,
    pub relations: &'a [RelationData],
    pub teams: Arc<Names<Team>>,
    pub paths: Option<&'a Paths>,
    pub rails: Option<MapRails<'a>>,
    pub variations: Option<&'a ById<UnitType, Variations>>,
}

/// The map's rail lines, and the mode's unit types that run on them.
#[derive(Debug, Clone, Copy)]
pub struct MapRails<'a> {
    pub lines: &'a RailBook,
    pub railcars: &'a ById<UnitType, RailcarSpec>,
}

/// The line of railcars placed on a rail so far: its engine's place among the map's units, how many
/// cars stand behind it, and how far along the rail the last one's rear stands.
#[derive(Debug, Clone, Copy)]
struct Coupled {
    engine: u64,
    cars: u32,
    rear: Num,
}

/// The mode's map and the relations of its teams, every name resolved once: the teams' names, the
/// relations the match starts with, the mode's and then the map's, the units it places, its
/// markers, their regions and the players it declares.
#[derive(Debug)]
pub struct ModeMap {
    /// The mode's teams' names, by team: the declared table.
    pub teams: Arc<Names<Team>>,
    pub relations: Relations,
    pub placed: Vec<PlacedUnit>,
    pub markers: MapMarkers,
    pub regions: Vec<MapRegion>,
    pub players: Vec<MapPlayer>,
}

/// The map's markers, and their regions, in the markers' order.
#[derive(Debug, Default)]
struct Markers {
    specs: Vec<MarkerSpec>,
    regions: Vec<MapRegion>,
}

impl Fact for ModeMap {}

impl ModeMap {
    /// The names of `teams`; an error for two of one name, more than a team index counts, or a team
    /// whose most is below its player slots (04-capabilities/games.md, A team holds at most its
    /// most).
    pub fn team_names(teams: &[TeamManifest]) -> Result<Names<Team>, ModeError> {
        let mut names = Names::default();
        for team in teams {
            if team.most() < team.player_slots {
                return Err(ModeError::TeamMost(team.name.clone()));
            }
            match names.try_add(team.name.as_str()) {
                Ok(_) => {}
                Err(NamesError::Repeated) => {
                    return Err(ModeError::RepeatedTeam(team.name.clone()));
                }
                Err(NamesError::Full) => return Err(ModeError::TooManyTeams),
            }
        }
        Ok(names)
    }

    /// The map the load gives, its placed units' types among the mode's that stand and their
    /// paths among the map's, with the relations of the mode's teams; an error as `of` gives.
    pub fn build(cx: &BookCx<'_>) -> Result<Self, BookError> {
        let data = cx
            .given::<ModeData>()
            .expect("the load gives the mode's data");
        let map = cx
            .given::<MapData>()
            .expect("the load gives the mode's map");
        let input = MapInput {
            map,
            relations: &data.relations,
            teams: Arc::clone(cx.names::<Team>()?),
            paths: cx.book_if::<NavigationBook>()?.map(|book| &book.paths),
            rails: (cx.book_if::<RailBook>()?)
                .zip(cx.book_if::<ById<UnitType, RailcarSpec>>()?)
                .map(|(lines, railcars)| MapRails { lines, railcars }),
            variations: cx.book_if::<ById<UnitType, Variations>>()?,
        };
        let unit_type = |name: &str| {
            let unit_type = cx.type_named(TypeScope::Mode, name);
            unit_type.filter(|&unit_type| cx.type_of(unit_type).stands())
        };
        let map = Self::of(input, unit_type);
        map.map_err(|error| BookAt::mode(BookPlace::Map).rule(error))
    }

    /// The map of `input`, its placed units' types resolved by `unit_type`, which knows the mode's
    /// types that stand. An error for what it names that the mode does not have: a relation of a
    /// team to itself, of a team the mode lacks, or of a pair its list named before, the mode's
    /// and the map's each a list of its own; a player of a team it lacks; a placed unit of a type,
    /// team, path or variation it lacks, that walks from an end of no path, on a rail that is no
    /// railcar behind an engine of it, or of an owner past the map's players or of another team; a
    /// marker of another's name, a team it lacks, with a point and a region or a region outside the
    /// bounds, or watched with no region; and any point that does not fit its metric or its bounds.
    pub fn of(
        input: MapInput<'_>,
        unit_type: impl Fn(&str) -> Option<UnitType>,
    ) -> Result<Self, ModeError> {
        let MapInput {
            map,
            relations,
            teams,
            paths,
            rails,
            variations,
        } = input;
        let team = |name: &DeclaredName| {
            let team = teams.named(name.as_str());
            team.ok_or_else(|| ModeError::UnknownTeam(name.clone()))
        };
        let mut resolved = Relations::default();
        for relations in [relations, &map.relations] {
            for (at, relation) in relations.iter().enumerate() {
                let [a, b] = &relation.teams;
                let pair = [team(a)?, team(b)?];
                let named = |data: &RelationData| {
                    let [x, y] = &data.teams;
                    (x == a && y == b) || (x == b && y == a)
                };
                if a == b || relations[..at].iter().any(named) {
                    return Err(ModeError::RepeatedRelation(a.clone(), b.clone()));
                }
                let vision = if relation.vision {
                    VisionShare::Shared
                } else {
                    VisionShare::Apart
                };
                resolved.set(pair[0], pair[1], relation.relation, vision);
                if let Some(back) = relation.back {
                    resolved.regard(pair[1], pair[0], back);
                }
            }
        }
        let mut players = Vec::with_capacity(map.players.len());
        for player in &map.players {
            players.push(MapPlayer {
                name: player.name.as_str().into(),
                team: team(&player.team)?,
            });
        }
        let mut placed = Vec::with_capacity(map.units.len());
        let mut coupled = BTreeMap::new();
        for (at, unit) in (0..).zip(&map.units) {
            let of_type = unit_type(unit.unit_type.as_str())
                .ok_or_else(|| ModeError::UnknownUnitType(unit.unit_type.clone()))?;
            let path = match (&unit.path, unit.from) {
                (Some(path), from) => {
                    let id = paths.and_then(|paths| paths.names().named(path.as_str()));
                    let path = id.ok_or_else(|| ModeError::UnknownPath(path.clone()))?;
                    Some(PlacedPath { path, from })
                }
                (None, Some(_)) => return Err(ModeError::NoPathToWalk(unit.unit_type.clone())),
                (None, None) => None,
            };
            let rail = match unit.rail {
                None => None,
                Some(rail) => {
                    let railcar = rails
                        .filter(|_| path.is_none())
                        .and_then(|rails| rails.couple((at, of_type), rail, &mut coupled));
                    let no_railcar = || ModeError::Railcar {
                        unit_type: unit.unit_type.clone(),
                        rail,
                    };
                    Some(railcar.ok_or_else(no_railcar)?)
                }
            };
            let count = variations
                .and_then(|book| book.get(of_type))
                .map_or(0, Variations::len);
            let variation = match unit.variation {
                Some(place) if usize::from(place) < count => Some(Variation::new(place)),
                Some(variation) => {
                    return Err(ModeError::NoVariation {
                        unit_type: unit.unit_type.clone(),
                        variation,
                    });
                }
                None => None,
            };
            let unit_team = team(&unit.team)?;
            let owner = match unit.owner {
                None => None,
                Some(owner) => {
                    let player = usize::try_from(owner).ok().and_then(|at| players.get(at));
                    if player.is_none_or(|player: &MapPlayer| player.team != unit_team) {
                        return Err(ModeError::Owner(unit.unit_type.clone()));
                    }
                    Some(PlayerSlot::new(owner))
                }
            };
            placed.push(PlacedUnit {
                unit_type: of_type,
                team: unit_team,
                owner,
                path,
                rail,
                position: map.placed_at(&unit.position, unit.height)?,
                angle: unit.angle,
                variation,
                dead: unit.dead,
                name: unit.name.as_deref().map(Box::from),
                params: unit.params.clone(),
            });
        }
        let Markers { specs, regions } = Self::markers(map, team)?;
        Ok(Self {
            teams,
            relations: resolved,
            placed,
            markers: MapMarkers::new(specs),
            regions,
            players,
        })
    }

    /// The names of the match's teams, in the manifest's order the load gives; an error as
    /// `team_names` gives.
    pub(crate) fn team_table(cx: &BookCx<'_>) -> Result<Arc<Names<Team>>, BookError> {
        let teams = cx
            .given::<ModeTeams>()
            .expect("the load gives the mode's teams");
        let names = Self::team_names(&teams.0);
        let names = names.map_err(|error| BookAt::mode(BookPlace::Teams).rule(error))?;
        Ok(Arc::new(names))
    }

    /// The names of the map's regions, each its marker's, in the map's order; an error for two
    /// markers of a region of one name.
    pub(crate) fn region_names(cx: &BookCx<'_>) -> Result<Arc<Names<RegionId>>, BookError> {
        let map = cx
            .given::<MapData>()
            .expect("the load gives the mode's map");
        let mut names = Names::default();
        for marker in map.markers.iter().filter(|marker| marker.region.is_some()) {
            names.try_add(marker.name.as_str()).map_err(|_| {
                let error = ModeError::RepeatedMarker(marker.name.clone());
                BookAt::mode(BookPlace::Map).rule(error)
            })?;
        }
        Ok(Arc::new(names))
    }

    /// The map's regions, as the book each capability reads them by.
    pub(crate) fn region_book(cx: &BookCx<'_>) -> Result<RegionBook, BookError> {
        Ok(RegionBook::new(cx.fact::<Self>()?.regions.clone()))
    }

    /// The markers of `map`, each with its team as `team` resolves it, and their regions, in the
    /// markers' order; an error for two of one name, a team the mode lacks, a region that is no
    /// simple polygon within the bounds or beside a point, or one watched with no region.
    fn markers(
        map: &MapData,
        team: impl Fn(&DeclaredName) -> Result<Team, ModeError>,
    ) -> Result<Markers, ModeError> {
        let point = |point: &MapPoint| map.position(point);
        let mut markers = Markers::default();
        for (at, marker) in map.markers.iter().enumerate() {
            if map.markers[..at]
                .iter()
                .any(|other| other.name == marker.name)
            {
                return Err(ModeError::RepeatedMarker(marker.name.clone()));
            }
            let marker_team = marker.team.as_ref().map(&team).transpose()?;
            let region = marker.region.as_ref().map(|region| {
                region
                    .region(map.metric(), map.bounds())
                    .filter(|_| marker.position.is_none())
                    .ok_or_else(|| ModeError::Region(marker.name.clone()))
            });
            let region = region.transpose()?.map(|area| {
                let id = RegionId::at(markers.regions.len());
                markers.regions.push(MapRegion::new(area, marker.watched));
                id
            });
            if marker.watched && region.is_none() {
                return Err(ModeError::Watched(marker.name.clone()));
            }
            markers.specs.push(MarkerSpec {
                name: marker.name.clone(),
                tags: marker.tags.iter().cloned().collect(),
                position: marker.position.as_ref().map(point).transpose()?,
                region,
                team: marker_team,
                params: marker.params.clone(),
            });
        }
        Ok(markers)
    }

    /// The bodies of its placed units that do not walk or run on a rail, whose bodies `body_of`
    /// gives by unit type and variation, and none for a type that walks, each trampled as
    /// `trampled` says of its type: what a walk check takes of them.
    pub fn placed_bodies(
        &self,
        body_of: impl Fn(UnitType, Option<Variation>) -> Option<BodyForm>,
        trampled: impl Fn(UnitType) -> bool,
    ) -> Vec<PlacedBody> {
        let placed = self.placed.iter().enumerate();
        let placed = placed.filter(|(_, placed)| placed.rail.is_none());
        let bodies = placed.filter_map(|(unit, placed)| {
            Some(PlacedBody {
                unit,
                unit_type: placed.unit_type,
                position: placed.position,
                body: body_of(placed.unit_type, placed.variation)?.at(placed.angle),
                trampled: trampled(placed.unit_type),
            })
        });
        bodies.collect()
    }

    /// The points of its markers of a tag of `spawn_tags`, where its mode's units spawn: what a
    /// walk check takes of them.
    pub fn spawn_points(&self, spawn_tags: &[DeclaredName]) -> Vec<MarkerPoint> {
        let spawns = self
            .markers
            .iter()
            .filter(|marker| marker.tags.iter().any(|tag| spawn_tags.contains(tag)));
        let points = spawns.filter_map(|marker| {
            Some(MarkerPoint {
                name: marker.name.clone(),
                position: marker.position?,
            })
        });
        points.collect()
    }
}

impl MapRails<'_> {
    /// The unit of type `unit_type`, the map's at `at`, on the line `rail`, coupled in `coupled`,
    /// the lines so far by their rails: an engine starts one at the rail's start, and a car joins
    /// the rail's last, its front at the rear of the one before it. None for a line the map lacks,
    /// a type that is no railcar's, or a car on a rail of no engine yet.
    fn couple(
        self,
        (at, unit_type): (u64, UnitType),
        rail: u32,
        coupled: &mut BTreeMap<u32, Coupled>,
    ) -> Option<PlacedRailcar> {
        self.lines.line(rail)?;
        let spec = self.railcars.get(unit_type)?;
        let joined = if spec.engine.is_some() {
            Coupled {
                engine: at,
                cars: 0,
                rear: Num::ZERO,
            }
        } else {
            let last = coupled.get(&rail)?;
            Coupled {
                cars: last.cars.checked_add(1)?,
                ..*last
            }
        };
        let placed = PlacedRailcar {
            rail,
            engine: joined.engine,
            place: joined.cars,
            front: joined.rear,
        };
        let rear = joined.rear.checked_sub(spec.length)?;
        coupled.insert(rail, Coupled { rear, ..joined });
        Some(placed)
    }
}

#[cfg(test)]
mod tests;
