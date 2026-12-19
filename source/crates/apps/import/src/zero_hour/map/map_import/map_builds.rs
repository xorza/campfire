use std::collections::BTreeSet;

use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_mode::PlacedUnitData;
use campfire_units::MapPoint;

use crate::zero_hour::error::MapError;
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::ai_data_ini::AiDataIni;
use crate::zero_hour::format::ini::object_ini::ini_hole_expose::IniHoleExpose;
use crate::zero_hour::format::map::map_object::MapObject;
use crate::zero_hour::format::map::map_object::object_state::ObjectProperty;
use crate::zero_hour::format::map::map_side::{MapBuild, MapSide};
use crate::zero_hour::format::map::team_template::TeamTemplate;
use crate::zero_hour::looks::axes;
use crate::zero_hour::map::map_import::MapImport;
use crate::zero_hour::map::map_players::MapPlayers;
use crate::zero_hour::map::map_scripts::{AiEntry, BuildListEntry};
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::types::import_names::ImportNames;
use crate::zero_hour::types::imported_type::ImportedType;

/// The build lists of a map's sides, as `AIPlayer::newMap` takes them: the building of each entry
/// that stands at the start, a placed unit of its side's default team, which `buildStructureNow`
/// makes whole as the map loads; the name of the team each stands on, by its place; and each
/// entry of a type the import made, by side, then in its list's order (campaign.md, A side builds
/// by its build list).
#[derive(Debug, Default)]
pub(crate) struct MapBuilds {
    pub(crate) units: Vec<PlacedUnitData>,
    pub(crate) teams: Vec<String>,
    entries: Vec<SideBuild>,
}

/// An entry of a side's build list before its side's player is known: its side's default team's
/// name, and the entry, the place of its building among the build list's units.
#[derive(Debug)]
struct SideBuild {
    team: String,
    entry: BuildListEntry,
}

/// What the build lists read: the map's sides and teams, the objects, and the names the import
/// gives units and their types.
#[derive(Debug)]
pub(crate) struct BuildSources<'a, 'r> {
    pub(crate) sides: &'a [MapSide],
    pub(crate) teams: &'a [TeamTemplate],
    pub(crate) rules: &'r ZeroHourRules,
    pub(crate) names: &'a mut ImportNames<'r>,
    /// The names the map's placed objects hold, which a building of the build list's leaves
    /// theirs.
    pub(crate) held: &'a BTreeSet<&'a str>,
    /// The team of the neutral side, which a building of a side of no player stands on.
    pub(crate) neutral: &'a DeclaredName,
}

impl MapBuilds {
    /// The build lists of `sources`' sides that have a default team, each entry's ground point
    /// passed to `take`, with the corners of the body of each that stands at the start; an entry
    /// of an object the install lacks is dropped, as `processBaseBuilding` skips it, and each
    /// property of a standing one the import makes nothing of goes to `lost`. An error for an
    /// entry at a place or an angle the engine holds not.
    pub(crate) fn of(
        sources: BuildSources<'_, '_>,
        take: &mut impl FnMut([Num; 2]) -> [Num; 2],
        lost: &mut BTreeSet<ObjectProperty>,
    ) -> Result<Self, MapError> {
        let BuildSources {
            sides,
            teams,
            rules,
            names,
            held,
            neutral,
        } = sources;
        let mut builds = Self::default();
        let mut named = BTreeSet::new();
        for side in sides.iter().filter(|side| !side.build_list.is_empty()) {
            let Some(team) = Self::default_team(teams, &side.name) else {
                continue;
            };
            for (at, build) in side.build_list.iter().enumerate() {
                let Some(template) = rules.objects.named(&build.kind) else {
                    continue;
                };
                let misplaced = || MapError::BuildPlacement {
                    side: side.name.clone(),
                    at,
                };
                let degrees = MapObject::degrees_of(build.angle).ok_or_else(misplaced)?;
                let ground = build.ground().and_then(axes::ground);
                let ground = take(ground.ok_or_else(misplaced)?);
                let typed = |error| MapError::UnitType {
                    object: template.name.clone(),
                    error,
                };
                let hole = (template.hole_expose())
                    .and_then(|_| rules.objects.named(&IniHoleExpose::hole_of(&template.name)))
                    .and_then(|hole| names.unit_type(hole, rules).ok())
                    .map(|hole| hole.name.declared().clone());
                // A variation stands as its parent's type at its place, of its own body, as a
                // placed one does (09-zero-hour.md, A chassis converts to the parent of its file).
                let variation = rules.variations.placed(template);
                let of_type = variation.map_or(template, |placed| &rules.objects[placed.parent]);
                let placed_type = names.unit_type(of_type, rules).map_err(typed)?;
                let unit_type = placed_type.name.declared().clone();
                let unit = if build.initially_built {
                    let own;
                    let body = match variation {
                        Some(_) => {
                            own = ImportedType::of(template, rules).map_err(typed)?;
                            &own
                        }
                        None => placed_type.imported,
                    };
                    if let Some(reach) = body.reach(degrees) {
                        for corner in [[-1, -1], [1, 1]] {
                            take([0, 1].map(|axis| ground[axis] + reach[axis] * corner[axis]));
                        }
                    }
                    let state = build.state();
                    lost.extend(&state.others);
                    let name = Some(build.name.clone()).filter(|name| {
                        !name.is_empty()
                            && !held.contains(name.as_str())
                            && named.insert(name.clone())
                    });
                    builds.units.push(PlacedUnitData {
                        unit_type: unit_type.clone(),
                        team: neutral.clone(),
                        position: MapPoint::Ground(ground),
                        angle: degrees,
                        height: Num::ZERO,
                        path: None,
                        from: None,
                        rail: None,
                        variation: variation.map(|placed| placed.place),
                        name,
                        owner: None,
                        params: MapImport::unit_params(
                            &state,
                            template,
                            body,
                            &rules.names.veterancy,
                        ),
                    });
                    builds.teams.push(team.to_owned());
                    Some(builds.units.len() - 1)
                } else {
                    None
                };
                builds.entries.push(SideBuild {
                    team: team.to_owned(),
                    entry: BuildListEntry {
                        player: 0,
                        unit_type,
                        point: ground,
                        angle: degrees,
                        builds: Self::builds(build),
                        unit: unit.map(|at| i64::try_from(at).expect("a place fits i64")),
                        hole,
                    },
                });
            }
        }
        Ok(builds)
    }

    /// What the mode plays the sides of `players` by, of the values `ai` gives, else the game's
    /// defaults, and the entries, each of the player `players` gives its side's team, its
    /// building's place past the `first` of the map's units; an entry of a side of no player is
    /// dropped. None on a map of no players, an error for a recruit radius out of a number's range.
    pub(crate) fn ai(
        self,
        players: &MapPlayers,
        first: usize,
        ai: &AiDataIni,
    ) -> Result<Option<AiEntry>, MapError> {
        if players.players.is_empty() {
            return Ok(None);
        }
        let first = i64::try_from(first).expect("a place fits i64");
        let bases: Vec<BuildListEntry> = (self.entries.into_iter())
            .filter_map(|SideBuild { team, mut entry }| {
                entry.player = i64::from(players.owner_of(&team)?.owner);
                entry.unit = entry.unit.map(|at| first + at);
                Some(entry)
            })
            .collect();
        let delay_s = ai.skirmish.rebuild_delay_s.unwrap_or(Self::REBUILD_DELAY_S);
        let radius = ai.skirmish.recruit_radius.unwrap_or(0.0);
        let recruit_radius = game_float::to_num(radius).map_err(|_| MapError::RecruitRadius)?;
        Ok(Some(AiEntry {
            rebuild_delay_ms: 1000 * i64::from(delay_s),
            recruit_radius,
            bases,
        }))
    }

    /// The seconds an entry waits after its building fell where `AIData` gives none, as `TAiData`
    /// starts `m_rebuildDelaySeconds`.
    const REBUILD_DELAY_S: i32 = 10;

    /// The name of the default team of the side `side`, as `SidesList` names it, `team` and the
    /// side's name; none for a side the map gives no such team.
    fn default_team<'t>(teams: &'t [TeamTemplate], side: &str) -> Option<&'t str> {
        let name = format!("team{side}");
        let team = teams
            .iter()
            .find(|team| team.name == name && team.owner == side);
        team.map(|team| team.name.as_str())
    }

    /// How many times `build`'s entry builds its building, none for no end: its rebuilds, and,
    /// for one not standing at the start, its first build too, as `AIPlayer::newMap` adds it.
    fn builds(build: &MapBuild) -> Option<i64> {
        (build.rebuilds != MapBuild::UNLIMITED)
            .then(|| i64::from(build.rebuilds) + i64::from(!build.initially_built))
    }
}
