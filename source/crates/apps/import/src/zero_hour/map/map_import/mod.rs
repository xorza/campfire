use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;

use bevy_math::Vec3;
use campfire_client_files::{
    ClientFile, ClientObject, ClientObjects, MapColors, MapConditions, MapLight, MapLights,
    ObjectLook, TerrainFile, TerrainFileFields, TerrainSurface,
};
use campfire_codec::{Binary, Toml};
use campfire_common::{DeclaredName, MapName};
use campfire_declarations::SectionWriter;
use campfire_geometry::{Bounds, Polygon};
use campfire_math::{Num, Rounding, SinCos};
use campfire_mode::{
    ListEntry, MapData, MapPatch, MapVictory, MarkerData, ModeParam, PlacedUnitData, RegionData,
};
use campfire_navigation::{MapNavigationData, MapRailsData};
use campfire_units::{
    BoundsData, CellSplit, CoarseSpan, Ground, GroundData, HeightGrid, MapPoint, PlayData,
};
use campfire_values::{Number, PackagePath, ParamRef, Scalar};
use campfire_vision::{GridData, GridLooks};

use crate::zero_hour::error::{MapError, NameError};
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::game_data_ini::TerrainDraw;
use crate::zero_hour::format::ini::object_ini::ObjectIni;
use crate::zero_hour::format::ini::object_ini::ini_object::{IniObject, PlacedAs};
use crate::zero_hour::format::ini::object_ini::object_kinds::ObjectKind;
use crate::zero_hour::format::ini::water_ini::WaterTransparency;
use crate::zero_hour::format::look_conditions::LookConditions;
use crate::zero_hour::format::map::PATHFIND_CELL;
use crate::zero_hour::format::map::map_file::{MapHeights, ZeroHourMap};
use crate::zero_hour::format::map::map_object::ObjectPlace;
use crate::zero_hour::format::map::map_object::object_state::{
    ObjectProperty, ObjectState, PanelFlag,
};
use crate::zero_hour::format::map::map_side::MapSide;
use crate::zero_hour::format::map::mood::Mood;
use crate::zero_hour::format::map::team_template::TeamTemplate;
use crate::zero_hour::looks::axes;
use crate::zero_hour::looks::axes::cell_frame::CellFrame;
use crate::zero_hour::looks::model_import::laid_model::LaidMesh;
use crate::zero_hour::looks::own_look::OwnLook;
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::import_loss::ImportLoss;
use crate::zero_hour::loss::loss_log::LossLog;
use crate::zero_hour::loss::map_script_drop_cause::MapScriptDropCause;
use crate::zero_hour::map::bridge_models::BridgeModels;
use crate::zero_hour::map::bridge_towers::{BridgeTowers, PlacedBridge, TowerSources};
use crate::zero_hour::map::flag_modifier::FlagModifier;
use crate::zero_hour::map::ground_walls::GroundWalls;
use crate::zero_hour::map::map_bridges::{BridgeSources, LaidBridges, MapBridges};
use crate::zero_hour::map::map_import::map_builds::{BuildSources, MapBuilds};
use crate::zero_hour::map::map_players::MapPlayers;
use crate::zero_hour::map::map_roads::MapRoads;
use crate::zero_hour::map::map_scripts::scene_stage::{SceneStage, StageWaypoint};
use crate::zero_hour::map::map_scripts::script_cues::ScriptCues;
use crate::zero_hour::map::map_scripts::{MapScripts, MapScriptsFile, ScriptNames, TeamEntry};
use crate::zero_hour::map::map_trains::{MapRailcar, MapTrains, RailWaypoint, SidedUnits};
use crate::zero_hour::map::road_buffer::RoadBuffer;
use crate::zero_hour::map::road_mesh::RoadGround;
use crate::zero_hour::map::road_pieces::RoadPieces;
use crate::zero_hour::map::terrain_atlas::{PackageTexture, TerrainAtlas};
use crate::zero_hour::map::terrain_cells::TerrainCells;
use crate::zero_hour::map::water_areas::WaterAreas;
use crate::zero_hour::map::water_mesh::{WaterGround, WaterLook, WaterMesh};
use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::modifiers::mode_modifiers::{ModeModifiers, ModifierClash, ModifierSource};
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::rules::type_name::TypeName;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::stages::skirmish_ai_file::AiValues;
use crate::zero_hour::stages::veterancy_import::VeterancyImport;
use crate::zero_hour::types::import_names::ImportNames;
use crate::zero_hour::types::import_team::{ImportTeam, SLOTS};
use crate::zero_hour::types::imported_type::ImportedType;

/// One map's files in the package: `map/<name>/map.toml`, `map/<name>/heights.bin`,
/// `client/maps/<name>/terrain.bin`, `client/maps/<name>/lights.toml` and
/// `client/maps/<name>/objects.toml` and `client/maps/<name>/conditions.toml`; and the road pieces
/// it draws. What it drops goes to the import's losses as it meets it.
#[derive(Debug)]
pub(crate) struct MapImport {
    pub(crate) map: String,
    pub(crate) heights: Vec<u8>,
    pub(crate) terrain: Vec<u8>,
    pub(crate) road_pieces: RoadPieces,
    pub(crate) lights: Vec<u8>,
    /// The colors of its players, none for a map of none (campaign.md, A map's player wears its
    /// side's color).
    pub(crate) colors: Option<Vec<u8>>,
    pub(crate) objects: Vec<u8>,
    pub(crate) conditions: Vec<u8>,
    /// The modifiers of the upgrades its objects are given, which the mode declares.
    pub(crate) granted: BTreeSet<DeclaredName>,
    pub(crate) bridges: ImportedBridges,
    /// Its play area and its starts on it; none for a map no skirmish plays, and for one whose
    /// start its bounds drop.
    pub(crate) starts: Option<MapStarts>,
    /// The scripts a match of it runs: a skirmish's, or every side's of a map of players; none of a
    /// map of neither.
    pub(crate) scripts: Option<MapScriptsFile<ScriptCues>>,
}

/// A skirmish map's play area, its width and its depth in its heights' cells, and each of its
/// starts, from the first, its share of the area from its west and from its north, on its edge
/// for one past it, as the map's picture shows them (12-client.md, A map's preview is the
/// import's).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MapStarts {
    pub(crate) size: [NonZeroU32; 2],
    pub(crate) starts: Vec<[f32; 2]>,
}

/// What a map import made of its bridges: the drawn bridges' sections, laid as one mesh, none for
/// a map of none; how many decks they lay; and how many towers its landmark bridges stand on
/// (09-zero-hour.md, A drawn bridge is a map's deck and a map's model; 09-zero-hour.md, A
/// landmark bridge holds a deck and stands on its towers).
#[derive(Debug)]
pub(crate) struct ImportedBridges {
    pub(crate) laid: Option<LaidMesh>,
    pub(crate) decks: usize,
    pub(crate) towers: usize,
}

/// A waypoint of a map's objects: its id, its name, its path labels, whether its links link back,
/// and its ground point.
#[derive(Debug)]
struct Waypoint {
    id: u32,
    name: String,
    labels: Vec<String>,
    both_ways: bool,
    position: [Num; 2],
}

/// A waypoint a skirmish starts a player at, by its start place's number from 1: its start, or its
/// rally.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SkirmishPoint {
    Start(u8),
    Rally(u8),
}

impl MapStarts {
    /// The starts at the points `starts` of the engine's ground on the first boundary of
    /// `heights`, from the world's corner, as `getExtent` gives it; none for no start, for a start
    /// of none, and for a boundary of no area.
    fn of(heights: &MapHeights, starts: Vec<Option<[Num; 2]>>) -> Option<Self> {
        let starts: Vec<[Num; 2]> = starts.into_iter().collect::<Option<_>>()?;
        let [width, depth] = (*heights.boundaries.first()?)
            .map(|cells| u32::try_from(cells).ok().and_then(NonZeroU32::new));
        let size = [width?, depth?];
        let share = |length: f32, cells: NonZeroU32| {
            (length / (cells.get() as f32 * CELL as f32)).clamp(0.0, 1.0)
        };
        // The engine's `z` is the game's `−y`, and a picture's top is the area's north.
        let starts: Vec<[f32; 2]> = (starts.iter())
            .map(|start| {
                let [x, z] = start.map(game_float::of_num);
                [share(x, size[0]), 1.0 - share(-z, size[1])]
            })
            .collect();
        (!starts.is_empty()).then_some(Self { size, starts })
    }
}

impl Waypoint {
    /// The skirmish's point it is, as `placeNetworkBuildingsForPlayer` finds them by name:
    /// `Player_<n>_Start` or `Player_<n>_Rally`, `n` from 1 to `SLOTS`, of that case.
    fn skirmish(&self) -> Option<SkirmishPoint> {
        let rest = self.name.strip_prefix("Player_")?;
        let (slot, point): (&str, fn(u8) -> SkirmishPoint) = match rest.strip_suffix("_Start") {
            Some(slot) => (slot, SkirmishPoint::Start),
            None => (rest.strip_suffix("_Rally")?, SkirmishPoint::Rally),
        };
        (1..=SLOTS).find(|n| n.to_string() == slot).map(point)
    }
}

impl SkirmishPoint {
    /// The number of its start place, from 1.
    const fn place(self) -> u8 {
        let (Self::Start(n) | Self::Rally(n)) = self;
        n
    }
}

/// What a map import reads and adds to beside its file: the install's rules, of the objects and the
/// locomotors they name, the names the objects took so far, with the unit types of the maps, the
/// object looks of the package's `client/units.toml`, how many of the map's lights the game draws,
/// the settings of `GameData.ini` its terrain is drawn by, and its roads.
#[derive(Debug)]
pub(crate) struct MapSources<'a, 'r> {
    pub(crate) rules: &'r ZeroHourRules,
    pub(crate) names: &'a mut ImportNames<'r>,
    pub(crate) object_looks: &'a BTreeMap<DeclaredName, ObjectLook>,
    pub(crate) lights: usize,
    pub(crate) game: TerrainDraw,
    /// The texture of each of the map's texture classes, in their order.
    pub(crate) textures: &'a [Option<PackageTexture>],
    pub(crate) roads: &'a MapRoads,
    /// The texture of each of the roads' types, in their order, none for one no archive holds.
    pub(crate) road_textures: &'a [Option<PackageTexture>],
    /// The models of the drawn bridges, and the look the map's drawn bridges take.
    pub(crate) bridge_models: &'a BridgeModels,
    pub(crate) bridge_look: &'a DeclaredName,
    /// The map's name, which each of its losses names.
    pub(crate) map: &'a MapName,
    /// The map's water settings, its `map.ini`'s over `Water.ini`'s, and the package's texture
    /// of their standing water's, none of one no archive holds.
    pub(crate) water: &'a WaterTransparency,
    pub(crate) water_texture: Option<PackagePath>,
    /// The values of `AIData` a mission's computer sides play by, as a skirmish's do.
    pub(crate) ai: &'a AiValues,
}

/// The terrain's surface, rough, of no metal or specular, as the import's materials are
/// (09-zero-hour.md, A W3D material becomes the one material).
const SURFACE: TerrainSurface = TerrainSurface {
    metallic: 0.0,
    roughness: 1.0,
    specular: 0.0,
};

/// A cell of the heightmap, 10 units wide (`MAP_XY_FACTOR`).
const CELL: i64 = 10;

/// A cell of the partition, 40 units wide (`GameData.ini`'s `PartitionCellSize`), whose highest
/// samples a shell's curve rises over (04-capabilities/00-overview.md, The sim's ground is the
/// map's height grid).
const PARTITION_CELL: i64 = 40;

/// A step of height, 0.625 units (`MAP_HEIGHT_SCALE`): 5 · 2⁻³, exact in a `Num`.
const STEP: Num = Num::from_bits(5 << (Num::FRAC_BITS - 3));

/// A placed object as its unit's params read it: its state, its template, its unit type, the
/// conditions of the map it stands on, and the mood of its team.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PlacedObject<'a> {
    pub(crate) state: &'a ObjectState,
    pub(crate) template: &'a IniObject,
    pub(crate) body: &'a ImportedType,
    pub(crate) map: LookConditions,
    pub(crate) team: Mood,
}

impl MapImport {
    /// The modifier that gives a placed unit its own most health, and its param, which its
    /// unit's params name too (campaign.md, A map's object holds its own most health).
    const PLACED_LIFE: &str = "placed_life";
    const LIFE_GAIN: &str = "life_gain";

    /// The mode's timer that sets the placed units' life a tick after the match starts, once their
    /// stats give their most (campaign.md, A map's object holds its own most health).
    pub(crate) const LIVES_TIMER: &str = "placed_lives";

    /// The files of `file`, of `sources`: its heights on the engine's axes, its terrain over them
    /// as a terrain file, its texture the atlas the game builds of its classes; its objects as a
    /// multiplayer game spawns them (09-zero-hour.md, The multiplayer rule for client objects),
    /// none of a template no INI object names, an optimized tree, a prop and fluff as client
    /// objects, of a look of `object_looks`, or none when it has none, and every other as a unit of
    /// the type `names` gives it, the bridge-like ones first, in the map's order; bounds that hold
    /// its heights and each unit's body whole; its waypoints within them as markers, and the names
    /// of those past them, which it drops; the walls of its cliffs and its water within them
    /// (09-zero-hour.md, Cliffs are walls; 09-zero-hour.md, Water is a surface); its
    /// first `lights` object lights, as the game draws `NumberGlobalLights` of each, and its first
    /// `lights` terrain lights as the terrain's, each set's ambient color its first light's, as
    /// the game takes it; its roads as the terrain's decals, after its overlays; its water as
    /// the terrain's surfaces, lit by its terrain lights; and, of a map no skirmish plays, its
    /// named sides as its players, each unit of a side's team its player's. What it drops it
    /// writes to `losses`, each by the map's name.
    pub(crate) fn new(
        file: &ZeroHourMap,
        sources: MapSources<'_, '_>,
        losses: &mut LossLog,
    ) -> Result<Self, MapError> {
        let MapSources {
            rules,
            names,
            object_looks,
            lights,
            game,
            textures,
            roads,
            road_textures,
            bridge_models,
            bridge_look,
            map,
            water,
            water_texture,
            ai: values,
        } = sources;
        let ini = &rules.objects;
        let heights = Self::heights(&file.heights)?;
        // The ground a match loads, built as its load builds it, so a map the load would refuse
        // is refused here, not by the match, and the bridges stand on the ground it gives.
        let ground = Self::ground(&file.heights);
        let sampled = Ground::new(heights.clone(), ground.split, ground.high);
        let sampled = sampled.map_err(MapError::Ground)?;
        let map_lights = MapLights::new(
            file.lights[0].ambient,
            file.lights[..lights].iter().map(|light| MapLight {
                color: light.diffuse,
                direction: Vec3::from_array(axes::y_up(light.position)),
            }),
        )
        .ok_or(MapError::LightDirection)?;
        // The ground's own lights, as `doTheLight` lights each terrain vertex by the first
        // terrain light's ambient and each drawn terrain light's diffuse (12-client.md, The
        // terrain's light is baked at its samples).
        let terrain_lights = MapLights::new(
            file.terrain_lights[0].ambient,
            file.terrain_lights[..lights].iter().map(|light| MapLight {
                color: light.diffuse,
                direction: Vec3::from_array(axes::y_up(light.position)),
            }),
        )
        .ok_or(MapError::LightDirection)?;
        let terrain = &file.terrain;
        let atlas = TerrainAtlas::new(terrain.fields(), textures, road_textures);
        let cells = TerrainCells::new(terrain.fields(), &file.heights, &atlas, game);
        let untextured = cells.untextured();
        if untextured > 0 {
            losses.drop(ImportLoss::UntexturedCells {
                map: map.clone(),
                cells: untextured,
            });
        }
        let quads = cells.quads();
        let road_ground = RoadGround {
            heights: &file.heights,
            quads: &quads,
        };
        let drawn = RoadBuffer::of(roads).draw(&rules.roads, road_ground, atlas.roads());
        for dropped in drawn.dropped {
            let map = map.clone();
            losses.drop(ImportLoss::Road { map, dropped });
        }
        let water_look = WaterLook::new(
            water,
            rules.water.diffuse[file.time.index()],
            &file.terrain_lights[..lights],
            water_texture,
        );
        let water_ground = WaterGround {
            heights: &file.heights,
            quads: &quads.ground,
        };
        let water = WaterMesh::draw(&file.water, water_ground, &water_look);
        let terrain = TerrainFile::new(TerrainFileFields {
            quads,
            decals: drawn.decals.into_decals(),
            texture: atlas.into_texture(),
            surface: SURFACE,
            lights: terrain_lights,
            water,
        })
        .map_err(MapError::TerrainFile)?;
        let mut low = heights.origin();
        let mut high = heights.far_corner();
        let mut take = |point: [Num; 2]| {
            for axis in 0..2 {
                low[axis] = low[axis].min(point[axis]);
                high[axis] = high[axis].max(point[axis]);
            }
            point
        };
        let neutral = ImportTeam::Neutral.name();
        let mut bridges = Vec::new();
        let mut units = SidedUnits::default();
        // The team or side each of `bridges` is placed on, in their order.
        let mut bridge_owners = Vec::new();
        let mut railcars = Vec::new();
        let mut client = ClientObjects::default();
        let mut waypoints = Vec::new();
        let mut ids = BTreeSet::new();
        let bridge_sources = BridgeSources {
            objects: &file.objects,
            roads: &rules.roads,
            models: bridge_models,
            ground: &sampled,
        };
        let MapBridges {
            decks,
            laid,
            dropped: dropped_bridges,
        } = MapBridges::of(bridge_sources)?;
        for dropped in dropped_bridges {
            let map = map.clone();
            losses.drop(ImportLoss::Bridge { map, dropped });
        }
        for deck in &decks {
            for end in [&deck.from, &deck.to] {
                if let MapPoint::Ground(point) = end {
                    take(*point);
                }
            }
        }
        if let Some(laid) = &laid {
            losses.drop(ImportLoss::UnitlessBridges {
                map: map.clone(),
                bridges: laid.bridges,
            });
        }
        let laid = laid.map(|LaidBridges { position, mesh, .. }| {
            client.objects.push(ClientObject {
                look: bridge_look.clone(),
                position,
                height: MapBridges::FLOAT,
                angle: Num::ZERO,
                conditions: None,
            });
            mesh
        });
        let mut towers = 0;
        let mut lost_properties = BTreeSet::new();
        let mut granted = BTreeSet::new();
        for object in &file.objects {
            for upgrade in Self::granted(&object.state, rules) {
                match upgrade {
                    Ok(modifier) => granted.insert(modifier),
                    Err(_) => lost_properties.insert(ObjectProperty::Upgrade),
                };
            }
        }
        let holders = Self::name_holders(file, ini);
        for (at, object) in file.objects.iter().enumerate() {
            if object.is_road_or_bridge() {
                continue;
            }
            if let Some(waypoint) = &object.waypoint {
                let position = object.ground().and_then(axes::ground);
                let position = position.ok_or(MapError::Placement(at))?;
                let id = u32::try_from(waypoint.id)
                    .ok()
                    .ok_or(MapError::WaypointId(waypoint.id))?;
                if !ids.insert(id) {
                    return Err(MapError::WaypointTwice(waypoint.id));
                }
                // (09-zero-hour.md, A path's label is lower case)
                let mut labels = Vec::new();
                for label in &waypoint.labels {
                    match Self::marker_text(label) {
                        Ok(text) => labels.push(text.to_ascii_lowercase()),
                        // A label of a number, which a marker's text may not be, no skirmish
                        // path, and so no script the import reads, names: it is dropped.
                        Err(MapError::NumberText(label)) => {
                            let map = map.clone();
                            losses.drop(ImportLoss::Label { map, label });
                        }
                        Err(error) => return Err(error),
                    }
                }
                waypoints.push(Waypoint {
                    id,
                    name: Self::marker_text(&waypoint.name)?,
                    labels,
                    both_ways: waypoint.both_ways,
                    position,
                });
            } else {
                let Some(template) = ini.named(&object.template) else {
                    continue;
                };
                let place = object.placement().ok_or(MapError::Placement(at))?;
                let ObjectPlace {
                    ground,
                    height,
                    degrees,
                    radians: _,
                } = place;
                // A fence stands at its line's middle, as its body is centered on its place,
                // and its look moves back as far (09-zero-hour.md, A fence is a line).
                let ground = match template.fence() {
                    Some(fence) => Self::ahead(ground, fence.ahead(), degrees)
                        .ok_or(MapError::Placement(at))?,
                    None => ground,
                };
                let on_game = ground;
                let ground = axes::ground(ground).ok_or(MapError::Placement(at))?;
                let placed = template.placed_as();
                if matches!(placed, PlacedAs::Tree | PlacedAs::Prop) {
                    let look = DeclaredName::from(names.take(template)?);
                    if object_looks.contains_key(&look) {
                        let own = object.state.look(file.conditions);
                        client.objects.push(ClientObject {
                            look,
                            position: ground,
                            height,
                            angle: degrees,
                            conditions: (own != file.conditions).then(|| own.names()),
                        });
                    }
                    continue;
                }
                let typed = |error| MapError::UnitType {
                    object: template.name.clone(),
                    error,
                };
                // A variation stands as its parent's type at its place, of its own body
                // (09-zero-hour.md, A chassis converts to the parent of its file).
                let variation = rules.variations.placed(template);
                let of_type = variation.map_or(template, |placed| &rules.objects[placed.parent]);
                let placed_type = names.unit_type(of_type, rules).map_err(typed)?;
                let own;
                let body = match variation {
                    Some(_) => {
                        own = ImportedType::of(template, rules).map_err(typed)?;
                        &own
                    }
                    None => placed_type.imported,
                };
                // The bounds hold its whole body, as a placed box's load needs.
                if let Some(reach) = body.reach(degrees) {
                    for corner in [[-1, -1], [1, 1]] {
                        take([0, 1].map(|axis| ground[axis] + reach[axis] * corner[axis]));
                    }
                }
                let unit = PlacedUnitData {
                    unit_type: placed_type.name.declared().clone(),
                    team: neutral.clone(),
                    position: MapPoint::Ground(take(ground)),
                    angle: degrees,
                    height,
                    path: None,
                    from: None,
                    rail: None,
                    variation: variation.map(|placed| placed.place),
                    dead: Self::placed_dead(&object.state, body),
                    name: (object.name.clone())
                        .filter(|name| holders.get(name.as_str()) == Some(&at)),
                    owner: None,
                    params: Self::unit_params(
                        PlacedObject {
                            state: &object.state,
                            template,
                            body,
                            map: file.conditions,
                            team: (file.teams.iter())
                                .find(|team| team.name == object.owner)
                                .map_or(Mood::Normal, TeamTemplate::mood),
                        },
                        rules,
                    ),
                };
                lost_properties.extend(&object.state.others);
                if let Err(lost) = Self::life_gain(&object.state, body) {
                    lost_properties.insert(lost);
                }
                if placed == PlacedAs::Bridge {
                    bridges.push(unit);
                    bridge_owners.push(object.owner.as_str());
                    let bridge = PlacedBridge {
                        template,
                        place,
                        object,
                        at,
                    };
                    let tower_sources = TowerSources {
                        rules,
                        names,
                        object_looks,
                        ground: &sampled,
                    };
                    let stood = BridgeTowers::of(bridge, tower_sources)?;
                    towers += stood.len();
                    client.objects.extend(stood);
                } else {
                    if body.rails() {
                        let length = 2.0 * template.geometry().major;
                        let reach = game_float::to_num(length).ok();
                        let behind = Self::ahead(on_game, -length, degrees).and_then(axes::ground);
                        railcars.push(MapRailcar {
                            unit: units.units.len(),
                            object: template,
                            at: ground,
                            behind: behind.ok_or(MapError::Placement(at))?,
                            reach: reach.ok_or(MapError::Placement(at))?,
                            side: Self::side_of(&file.teams, &object.owner),
                        });
                    }
                    units.units.push(unit);
                    units.owners.push(object.owner.as_str());
                }
            }
        }
        let links = Self::links(&waypoints, &file.links);
        let next = |waypoint: &Waypoint| {
            let to = links.get(&waypoint.id)?.first()?;
            waypoints.iter().position(|waypoint| waypoint.id == *to)
        };
        let rail_waypoints: Vec<RailWaypoint<'_>> = (waypoints.iter())
            .map(|waypoint| RailWaypoint {
                name: &waypoint.name,
                at: waypoint.position,
                next: next(waypoint),
            })
            .collect();
        let trains = MapTrains::of(&railcars, &rail_waypoints);
        for point in trains.lines.iter().flat_map(|line| &line.points) {
            if let MapPoint::Ground(point) = point {
                take(*point);
            }
        }
        let mut units = trains.line_up(units, |object| {
            let Some(template) = ini.named(object).filter(|car| car.railroad().is_some()) else {
                return Ok(None);
            };
            let typed = |error| MapError::UnitType {
                object: template.name.clone(),
                error,
            };
            let placed_type = names.unit_type(template, rules).map_err(typed)?;
            let placed = PlacedObject {
                state: &ObjectState::default(),
                template,
                body: placed_type.imported,
                map: file.conditions,
                team: Mood::Normal,
            };
            let params = Self::unit_params(placed, rules);
            Ok::<_, MapError>(Some(PlacedUnitData {
                unit_type: placed_type.name.declared().clone(),
                team: neutral.clone(),
                position: MapPoint::Ground([Num::ZERO; 2]),
                angle: Num::ZERO,
                height: Num::ZERO,
                path: None,
                from: None,
                rail: None,
                variation: None,
                dead: false,
                name: None,
                owner: None,
                params,
            }))
        })?;
        bridges.append(&mut units.units);
        bridge_owners.append(&mut units.owners);
        // The original lists a map as a skirmish's of as many players as it has starts from
        // `Player_1_Start` on in a row, two or more (`WaypointMap::update`), each a start place:
        // those are its markers of `start`, and their rallies its markers of `rally`, each with
        // its place as scripts count it, from 0.
        let starts = (1..=SLOTS).take_while(|&n| {
            let start = Some(SkirmishPoint::Start(n));
            waypoints
                .iter()
                .any(|waypoint| waypoint.skirmish() == start)
        });
        let places = starts.last().filter(|&places| places >= 2).unwrap_or(0);
        // A map no skirmish plays builds its sides' bases by their build lists, the buildings of
        // each that stand at the start among its units (campaign.md, A side builds by its build
        // list).
        let first_built = bridges.len();
        let built = if places == 0 {
            let held = holders.keys().copied().collect();
            let sources = BuildSources {
                look: file.conditions,
                sides: &file.sides,
                teams: &file.teams,
                rules,
                names: &mut *names,
                held: &held,
                neutral: &neutral,
            };
            MapBuilds::of(sources, &mut take, &mut lost_properties)?
        } else {
            MapBuilds::default()
        };
        bridges.extend_from_slice(&built.units);
        bridge_owners.extend(built.teams.iter().map(String::as_str));
        let bounds = Bounds::new(low, high).ok_or(MapError::Bounds)?;
        // A waypoint past the heights and the placed bodies marks no place of the map, as a
        // camera's point far off does: it is dropped, and reported.
        // A map no skirmish plays plays its sides, each a player, which owns the units of its
        // teams (campaign.md, A side is a player of its own team).
        let players = if places == 0 {
            MapPlayers::of(&file.sides, &file.teams, &rules.templates)?
        } else {
            MapPlayers::default()
        };
        for (unit, owner) in bridges.iter_mut().zip(&bridge_owners) {
            if let Some(side) = players.owner_of(owner) {
                unit.team = side.team.clone();
                unit.owner = Some(side.owner);
            }
        }
        let place = |at: usize| i64::try_from(at).expect("a place fits i64");
        let teams: Vec<TeamEntry> = (file.teams.iter())
            .map(|map_team| {
                let side = players.owner_of(&map_team.name);
                let units = (bridge_owners.iter().enumerate())
                    .filter(|(_, owner)| **owner == map_team.name)
                    .map(|(at, _)| place(at))
                    .collect();
                TeamEntry {
                    name: map_team.name.clone(),
                    team: side.map_or_else(|| neutral.clone(), |side| side.team.clone()),
                    player: side.map(|side| i64::from(side.owner)),
                    units,
                    singleton: false,
                    kept: false,
                    on_create: None,
                    members: Vec::new(),
                    reinforcement: None,
                    ai: None,
                    stance: None,
                }
            })
            .collect();
        let ai = built.ai(&players, first_built, *values);
        let MapPlayers {
            players,
            colors,
            relations,
            ..
        } = players;
        let mut starts = vec![None; usize::from(places)];
        let mut markers = Vec::new();
        let mut waypoint_names = Vec::new();
        let rule_names = &rules.names;
        let kept_ids: BTreeSet<u32> = (waypoints.iter())
            .filter(|waypoint| bounds.clamp_ground(waypoint.position) == waypoint.position)
            .map(|waypoint| waypoint.id)
            .collect();
        // A scene's camera may stand or look past the bounds, so it takes the dropped ones too.
        let stage_waypoints = (waypoints.iter())
            .map(|waypoint| StageWaypoint {
                name: waypoint.name.clone(),
                at: waypoint.position,
                next: next(waypoint),
            })
            .collect();
        let drawn_ground = Ground::new(heights.clone(), CellSplit::OneThree, None);
        let drawn_ground = drawn_ground.map_err(|_| MapError::Heights)?;
        let stage = SceneStage::new(drawn_ground, stage_waypoints, &rules.game_data);
        for waypoint in waypoints {
            let point = waypoint.skirmish().filter(|point| point.place() <= places);
            let Waypoint {
                id,
                name,
                labels,
                position,
                ..
            } = waypoint;
            if bounds.clamp_ground(position) != position {
                let map = map.clone();
                losses.drop(ImportLoss::Waypoint {
                    map,
                    waypoint: name,
                });
                continue;
            }
            waypoint_names.push(name.clone());
            let mut tags = vec![rule_names.waypoint.clone()];
            let mut params =
                BTreeMap::from([(rule_names.marker_name.clone(), ModeParam::Text(name))]);
            if !labels.is_empty() {
                let labels = labels.into_iter().map(ListEntry::Text).collect();
                params.insert(rule_names.labels.clone(), ModeParam::List(labels));
            }
            // A link to a waypoint the bounds dropped leads to no marker, and is dropped with it.
            let kept = |to: &&u32| kept_ids.contains(to);
            let linked: Vec<ListEntry> = (links.get(&id).into_iter().flatten())
                .filter(kept)
                .map(|&to| ListEntry::Name(Self::waypoint_marker(to)))
                .collect();
            if !linked.is_empty() {
                params.insert(rule_names.links.clone(), ModeParam::List(linked));
            }
            if let Some(point) = point {
                tags.push(match point {
                    SkirmishPoint::Start(_) => rule_names.start.clone(),
                    SkirmishPoint::Rally(_) => rule_names.rally.clone(),
                });
                let place = point.place() - 1;
                if let SkirmishPoint::Start(_) = point {
                    starts[usize::from(place)].get_or_insert(position);
                }
                let place = Scalar::Int(i64::from(place));
                params.insert(rule_names.place.clone(), ModeParam::Value(place));
            }
            markers.push(MarkerData {
                name: Self::waypoint_marker(id),
                tags,
                position: Some(MapPoint::Ground(position)),
                region: None,
                watched: false,
                team: None,
                params,
            });
        }
        let first_area = markers.len();
        let mut areas = Vec::new();
        for (at, area) in file.areas.iter().enumerate() {
            let name = Self::marker_text(&area.name)?;
            let points = area.points.iter().map(|&[x, y]| {
                axes::ground([Num::int(i64::from(x)), Num::int(i64::from(y))])
                    .filter(|&point| bounds.clamp_ground(point) == point)
            });
            let points: Option<Vec<[Num; 2]>> = points.collect();
            // An area of a point past the bounds, or one whose edges cross, the engine's region
            // does not hold: it is dropped, and reported.
            let Some(points) = points.filter(|points| Polygon::new(points.clone()).is_ok()) else {
                let map = map.clone();
                losses.drop(ImportLoss::Area { map, area: name });
                continue;
            };
            areas.push(name.clone());
            markers.push(MarkerData {
                name: DeclaredName::new(&format!("a{at}")).expect("an `a` and digits are a name"),
                tags: vec![rule_names.area.clone()],
                position: None,
                region: Some(RegionData(
                    points.into_iter().map(MapPoint::Ground).collect(),
                )),
                watched: false,
                team: None,
                params: BTreeMap::from([(rule_names.marker_name.clone(), ModeParam::Text(name))]),
            });
        }
        let cliffs: Vec<bool> = file
            .terrain
            .fields()
            .cells
            .iter()
            .map(|cell| cell.cliff)
            .collect();
        let frame = Self::frame(&file.heights);
        let water = WaterAreas::new(&file.water).cells(&file.heights);
        let walls = GroundWalls::of(&cliffs, &water, file.heights.width);
        let walls = walls.walls(frame, bounds, &rules.names.water);
        // A planar map of its bounds, its ground, its navigation and its grid of the partition's
        // cells from the world's origin, which the shroud is drawn at and sight looks by,
        // shrouded as `UseShroud` says a skirmish starts, and always on a map of players
        // (09-zero-hour.md, Zero Hour sees by the vision capability; 09-zero-hour.md, The grid looks
        // by cells; campaign.md, A mission starts shrouded), the sections it gives, then the units
        // and markers of the mode's own.
        let deck_count = decks.len();
        let starts = MapStarts::of(&file.heights, starts);
        let objects = holders.keys().map(|&name| name.to_owned()).collect();
        let types = Self::script_types(&file.sides, &file.teams, ini, names, rules);
        let named_types = Self::named_types(&file.sides, ini, rules);
        let delivers = Self::delivering(&file.teams, ini);
        let borders = Self::borders(&file.heights, bounds);
        let names = ScriptNames {
            units: &bridges,
            objects: &objects,
            box_value: rules.game_data.box_value,
            music_fade_ms: rules.audio.settings.fade_ms,
            guard_chase_ms: rules.ai.human.guard_chase_ms(),
            shakes: rules.game_data.shakes,
            teams: &teams,
            templates: &file.teams,
            waypoints: &waypoint_names,
            areas: &areas,
            borders: &borders,
            types: &types,
            named_types: &named_types,
            delivers: &delivers,
            rules: &rules.names,
            stage: &stage,
            ai: ai.as_ref(),
        };
        let scripts = if starts.is_some() {
            MapScripts::of_skirmish(&file.sides, names)?
        } else if !players.is_empty() {
            MapScripts::of_sides(&file.sides, &players, names)?
        } else {
            MapScripts::default()
        };
        // Every set of the scripts' drops, so one a conversion adds and no loss names fails to
        // build.
        let MapScripts {
            file: scripts,
            not_run,
            no_unit,
            no_type,
            unnamed,
            delivers,
            watched,
        } = scripts;
        for area in watched {
            markers[first_area + area].watched = true;
        }
        let script_drops = [
            (not_run, MapScriptDropCause::NotRun),
            (no_unit, MapScriptDropCause::NoUnit),
            (no_type, MapScriptDropCause::NoType),
            (unnamed, MapScriptDropCause::Unnamed),
            (delivers, MapScriptDropCause::Delivers),
        ];
        for (parts, cause) in script_drops {
            for part in parts {
                let dropped = Dropped::of(&part, cause);
                let map = map.clone();
                losses.drop(ImportLoss::MapScript { map, dropped });
            }
        }
        for property in lost_properties {
            let map = map.clone();
            losses.drop(ImportLoss::Placed { map, property });
        }
        let mut map = SectionWriter::default();
        map.section(&BoundsData(bounds))
            .section(&PlayData(Self::play(
                file.heights.boundaries.first().copied(),
                bounds,
            )))
            .section(&ground)
            .section(&GridData {
                cell: Num::int(PARTITION_CELL),
                corner: Some([Num::ZERO; 2]),
                looks: GridLooks::Cells,
                brush: Vec::new(),
                shroud: rules.multiplayer.uses_shroud() || !players.is_empty(),
                neutral_in_fog: true,
            })
            .section(&MapNavigationData {
                cell: Num::int(PATHFIND_CELL),
                walls,
                decks,
            });
        if !trains.lines.is_empty() {
            map.section(&MapRailsData(trains.lines));
        }
        map.own::<MapData>(&MapPatch {
            units: (!bridges.is_empty()).then_some(bridges),
            markers: (!markers.is_empty()).then_some(markers),
            victory: (!players.is_empty()).then_some(MapVictory::Scripts),
            players: (!players.is_empty()).then_some(players),
            relations: (!relations.is_empty()).then_some(relations),
        });
        Ok(Self {
            map: Toml::write(&map.into_table()),
            heights: Binary::encode(&heights),
            terrain: terrain.encode(),
            road_pieces: drawn.pieces,
            lights: map_lights.encode(),
            colors: (!colors.is_empty()).then(|| MapColors { players: colors }.encode()),
            objects: client.encode(),
            conditions: MapConditions {
                conditions: file.conditions.names(),
            }
            .encode(),
            granted,
            bridges: ImportedBridges {
                laid,
                decks: deck_count,
                towers,
            },
            starts,
            scripts,
        })
    }

    /// The modifier of each upgrade `state` is given that `rules` holds, as `findUpgrade` finds it,
    /// in their order: an upgrade's modifier is its name's (campaign.md, A map's object holds
    /// the upgrades it is given); an error for one of a name past what a name holds.
    fn granted<'a>(
        state: &'a ObjectState,
        rules: &'a ZeroHourRules,
    ) -> impl Iterator<Item = Result<DeclaredName, NameError>> + 'a {
        let known = state
            .upgrades()
            .filter(|&upgrade| rules.upgrades.get(upgrade).is_some());
        known.map(|upgrade| ImportName::latin(upgrade).declared())
    }

    /// Whether the unit of `state` and the type `body` stands dead from the start: of a life its
    /// map places at none, as `ActiveBody::setInitialHealth` leaves an object of no health
    /// effectively dead as its rubble, with no death (04-capabilities/00-overview.md, A placement
    /// may stand dead).
    pub(crate) fn placed_dead(state: &ObjectState, body: &ImportedType) -> bool {
        state.health_percent == Some(0) && body.life().is_some()
    }

    /// The life the map's object of `state` adds to the most of the type `body` by its own most
    /// health, as `ActiveBody::setMaxHealth` sets it before the object's health: none for one of
    /// none of its own or its type's, of no life, or that stands dead; an error for a most of
    /// none, which no unit's life holds (campaign.md, A map's object holds its own most health).
    fn life_gain(state: &ObjectState, body: &ImportedType) -> Result<Option<Num>, ObjectProperty> {
        let (Some(most), Some(base)) = (state.most_health, body.life()) else {
            return Ok(None);
        };
        let gain = Num::int(i64::from(most)) - base;
        if gain == Num::ZERO || Self::placed_dead(state, body) {
            return Ok(None);
        }
        if most == 0 {
            return Err(ObjectProperty::MostHealth);
        }
        Ok(Some(gain))
    }

    /// Gives the mode the modifier of a placed unit's own most health, which adds to its life
    /// what its call gives (campaign.md, A map's object holds its own most health).
    pub(crate) fn declare(
        modifiers: &mut ModeModifiers,
        names: &RulesNames,
    ) -> Result<(), ModifierClash> {
        let gain = DeclaredName::new(Self::LIFE_GAIN).expect("a param's name");
        let added = Number::Param(ParamRef {
            param: gain.clone(),
        });
        let modifier = ImportedModifier {
            given: BTreeSet::from([gain]),
            ..ImportedModifier::adding([(names.life_stat.clone(), added)])
        };
        let name = DeclaredName::new(Self::PLACED_LIFE).expect("a modifier's name");
        modifiers.insert(ModifierSource::MapScript, name, modifier)
    }

    /// What the mode's script gives the unit of `placed` as it spawns (campaign.md, A placed
    /// unit's state is its params): the `modifiers` of its flags, of one out of the selection only
    /// where its template is in it, of its upgrades and of its own look where it departs from the
    /// map's; the `life_gain` of its own most health; the `sight` it clears the shroud by in place
    /// of its type's (campaign.md, A map's object sees by its own range); its `life`, a share of
    /// its most, of one that lives, where it is less but some, as one of none stands dead; the
    /// `levels` past the first it has on the `track` of the veterancy, of one that gains any; and
    /// the `stance` of its mood, or of its team's, but a normal one, of one of an AI.
    fn unit_params(
        placed: PlacedObject<'_>,
        rules: &ZeroHourRules,
    ) -> BTreeMap<DeclaredName, ModeParam> {
        let PlacedObject {
            state,
            template,
            body,
            map,
            team,
        } = placed;
        let selectable = template.kinds().holds(ObjectKind::Selectable);
        let flags = state.flags.iter().map(|(&flag, &value)| (flag, value));
        let mut held = FlagModifier::held(
            flags.filter(|&(flag, _)| flag != PanelFlag::Selectable || selectable),
        );
        let granted = Self::granted(state, rules).filter_map(Result::ok);
        held.extend(granted.map(ListEntry::Name));
        let own = OwnLook::modifiers(state.look(map), map, &rules.names);
        held.extend(own.map(ListEntry::Name));
        let wounded = (state.health_percent)
            .filter(|percent| (1..100).contains(percent) && body.life().is_some())
            .map(|percent| Num::int(i64::from(percent)) / Num::int(100));
        let gain = Self::life_gain(state, body).ok().flatten();
        let range =
            |range: Option<i32>| range.map(|range| Scalar::Decimal(Num::int(i64::from(range))));
        let levels = (state.veterancy > 0 && VeterancyImport::trains(template, body))
            .then(|| Scalar::Int(i64::from(state.veterancy)));
        let track = levels.is_some().then(|| rules.names.veterancy.clone());
        // Its own mood over its team's, of one of an AI alone, as `updateObjValuesFromMapProperties`
        // sets it after `Object::setTeam` (campaign.md, A unit's mood is a stance).
        let mood = state.mood.unwrap_or(team);
        let stance =
            (mood != Mood::Normal && template.fight().ai).then(|| rules.names.stance(mood).clone());
        let params = [
            (!held.is_empty()).then_some(("modifiers", ModeParam::List(held))),
            gain.map(|gain| (Self::LIFE_GAIN, ModeParam::Value(Scalar::Decimal(gain)))),
            range(state.sight).map(|sight| ("sight", ModeParam::Value(sight))),
            range(state.watch).map(|watch| ("watch", ModeParam::Value(watch))),
            wounded.map(|share| ("life", ModeParam::Value(Scalar::Decimal(share)))),
            track.map(|track| ("track", ModeParam::Name(track))),
            levels.map(|levels| ("levels", ModeParam::Value(levels))),
            stance.map(|stance| ("stance", ModeParam::Name(stance))),
        ];
        (params.into_iter().flatten())
            .map(|(name, param)| (DeclaredName::new(name).expect("a param's name"), param))
            .collect()
    }

    /// The place among `file`'s objects of the one that holds each name, of those the game makes
    /// an object of, of a template `ini` defines: the last of a name, as the script engine's cache
    /// lists the objects newest first and finds a name's first (`ScriptEngine::createNamedCache`)
    /// (09-zero-hour.md, A name is its last object's).
    fn name_holders<'f>(file: &'f ZeroHourMap, ini: &ObjectIni) -> BTreeMap<&'f str, usize> {
        let objects = file.objects.iter().enumerate().filter(|(_, object)| {
            object.waypoint.is_none()
                && !object.is_road_or_bridge()
                && ini.named(&object.template).is_some()
        });
        objects
            .filter_map(|(at, object)| Some((object.name.as_deref()?, at)))
            .collect()
    }

    /// The text of a waypoint's name or path label, or an area's name, as a marker's param keeps
    /// it: an error for one not ASCII, or one that reads as a decimal, which a param takes for a
    /// number.
    fn marker_text(bytes: &[u8]) -> Result<String, MapError> {
        let text = String::from_utf8(bytes.to_vec())
            .ok()
            .filter(|text| text.is_ascii())
            .ok_or(MapError::NotAscii)?;
        if text.parse::<Num>().is_ok() {
            return Err(MapError::NumberText(text));
        }
        Ok(text)
    }

    /// The unit type `names` gives each template the scripts of `sides` create and each of `teams`
    /// brings, a unit of it or its transport, of a variation its parent's, as a placed one's
    /// (09-zero-hour.md, A chassis converts to the parent of its file); none of a template `ini`
    /// does not define, or of one the package makes no type of.
    fn script_types<'r>(
        sides: &[MapSide],
        teams: &[TeamTemplate],
        ini: &'r ObjectIni,
        names: &mut ImportNames<'r>,
        rules: &'r ZeroHourRules,
    ) -> BTreeMap<String, Option<DeclaredName>> {
        let brought = teams.iter().flat_map(|team| {
            let members = team.units.iter().map(|units| units.kind.as_str());
            members.chain((!team.transport.is_empty()).then_some(team.transport.as_str()))
        });
        let mut templates = MapScripts::object_types(sides, true);
        templates.extend(brought);
        (templates.into_iter())
            .map(|template_name| {
                let unit_type = ini.named(template_name).and_then(|template| {
                    names.script_type(rules.placed_type(template), rules).ok()
                });
                (template_name.to_owned(), unit_type)
            })
            .collect()
    }

    /// The name of the unit type each template the scripts of `sides` only name takes, as
    /// `script_types` names one, made of it or not; none of a template `ini` does not define.
    fn named_types(
        sides: &[MapSide],
        ini: &ObjectIni,
        rules: &ZeroHourRules,
    ) -> BTreeMap<String, DeclaredName> {
        (MapScripts::object_types(sides, false).into_iter())
            .filter_map(|template_name| {
                let of_type = rules.placed_type(ini.named(template_name)?);
                let name = TypeName::of(of_type).ok()?;
                Some((template_name.to_owned(), name.declared().clone()))
            })
            .collect()
    }

    /// The templates of the transports `teams` name that deliver their payload from the air, of a
    /// `DeliverPayloadAIUpdate`, as `doCreateReinforcements` asks of its transport.
    fn delivering(teams: &[TeamTemplate], ini: &ObjectIni) -> BTreeSet<String> {
        (teams.iter())
            .map(|team| team.transport.as_str())
            .filter(|&name| {
                ini.named(name)
                    .is_some_and(|object| object.fight().delivery.is_some())
            })
            .map(str::to_owned)
            .collect()
    }

    /// The name of the marker of the waypoint `id`.
    fn waypoint_marker(id: u32) -> DeclaredName {
        DeclaredName::new(&format!("w{id}")).expect("a `w` and digits are a name")
    }

    /// The waypoints each of `waypoints` links to, by id, as `TerrainLogic::addWaypointLink` adds
    /// `links` in order: a link between two waypoints the map holds, from one to another, each
    /// once, and back as well from a waypoint that links both ways unless the link was there; at
    /// most `MAX_LINKS` from a waypoint, as `Waypoint::addLink` passes over more.
    fn links(waypoints: &[Waypoint], links: &[[i32; 2]]) -> BTreeMap<u32, Vec<u32>> {
        const MAX_LINKS: usize = 8;
        let both_ways: BTreeMap<u32, bool> = (waypoints.iter())
            .map(|waypoint| (waypoint.id, waypoint.both_ways))
            .collect();
        let mut linked: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        let add = |linked: &mut BTreeMap<u32, Vec<u32>>, from: u32, to: u32| {
            let out = linked.entry(from).or_default();
            if out.len() < MAX_LINKS {
                out.push(to);
            }
        };
        for &[from, to] in links {
            let (Ok(from), Ok(to)) = (u32::try_from(from), u32::try_from(to)) else {
                continue;
            };
            let (Some(&back), true) = (both_ways.get(&from), both_ways.contains_key(&to)) else {
                continue;
            };
            if from == to || linked.get(&from).is_some_and(|out| out.contains(&to)) {
                continue;
            }
            add(&mut linked, from, to);
            if back && !linked.get(&to).is_some_and(|out| out.contains(&from)) {
                add(&mut linked, to, from);
            }
        }
        linked
    }

    /// The side of `owner`, a team of `teams` or a side itself.
    fn side_of<'a>(teams: &'a [TeamTemplate], owner: &'a str) -> &'a str {
        let team = teams.iter().find(|team| team.name == owner);
        team.map_or(owner, |team| &team.owner)
    }

    /// The game's point `ahead` meters, a game's `f32`, from `ground` along a facing of
    /// `degrees`, as `classifyFence` steps along `(cos, sin)`; `None` for a distance the game's
    /// floats cannot give, or a sum past a number's range.
    fn ahead(ground: [Num; 2], ahead: f32, degrees: Num) -> Option<[Num; 2]> {
        let ahead = game_float::to_num(ahead).ok()?;
        let SinCos { sin, cos } = SinCos::of_degrees(degrees);
        let [x, y] = ground;
        Some([
            x.checked_add(ahead.checked_mul(cos, Rounding::NearestEven)?)?,
            y.checked_add(ahead.checked_mul(sin, Rounding::NearestEven)?)?,
        ])
    }

    /// The ground as the original's logic reads it (04-capabilities/00-overview.md, The sim's
    /// ground is the map's height grid): each cell split on its own corners 0 to 2, the file's 1 to
    /// 3 (`BaseHeightMapRenderObjClass::getHeightMapHeight`), and the partition's cells from its
    /// world's corner over the largest of its boundaries, each of which the partition covers while
    /// it is the active one, an extent below 1 unit taking 1 (`PartitionManager::init`), its `y` the
    /// engine's `−z`.
    fn ground(heights: &MapHeights) -> GroundData {
        let extent = |cells: i32| {
            if cells >= 1 {
                Num::int(i64::from(cells) * CELL)
            } else {
                Num::ONE
            }
        };
        let [x, y] = (heights.boundaries.iter()).fold([0, 0], |[x, y], &[width, depth]| {
            [x.max(width), y.max(depth)]
        });
        GroundData {
            split: CellSplit::OneThree,
            high: Some(CoarseSpan {
                cell: Num::int(PARTITION_CELL),
                from: [Num::ZERO; 2],
                to: [extent(x), -extent(y)],
            }),
        }
    }

    /// The play area of each boundary of `heights`, in order, as a script switches to it; none of
    /// one of no size, which `setActiveBoundary` passes over.
    fn borders(heights: &MapHeights, bounds: Bounds) -> Vec<Option<Bounds>> {
        (heights.boundaries.iter())
            .map(|&boundary| {
                let sized = boundary.iter().all(|&cells| cells > 0);
                sized.then(|| Self::play(Some(boundary), bounds))
            })
            .collect()
    }

    /// The play area of `boundary`, from the world's corner, as `getExtent` gives it, a point at the
    /// corner for a map of none, its `y` the engine's `−z`; held to `bounds`, as a boundary may
    /// reach past the heights (04-capabilities/airfields.md, A run enters at the play area's edge
    /// nearest its source).
    fn play(boundary: Option<[i32; 2]>, bounds: Bounds) -> Bounds {
        let [x, y] = boundary.unwrap_or([0, 0]);
        let reach = |cells: i32| Num::int(i64::from(cells.max(0)) * CELL);
        let min = bounds.clamp_ground([Num::ZERO, -reach(y)]);
        let max = bounds.clamp_ground([reach(x), Num::ZERO]);
        Bounds::new(min, max).expect("a corner held to the bounds stays below the far one")
    }

    /// Where the samples of `heights` lie: the original's sample of column `i` and row `j` at
    /// `x = (i − border) · 10` and `y = (j − border) · 10`.
    const fn frame(heights: &MapHeights) -> CellFrame {
        CellFrame {
            border: heights.border,
            cell: Num::int(CELL),
        }
    }

    /// The heights on the engine's axes, whose `z` runs back along the game's rows: so the
    /// engine's rows run the file's in reverse, from its last row's.
    fn heights(heights: &MapHeights) -> Result<HeightGrid, MapError> {
        let MapHeights {
            width,
            depth,
            border,
            samples,
            ..
        } = heights;
        if border >= width || border >= depth {
            return Err(MapError::Heights);
        }
        // The grid's first sample is the file's of column 0 and its last row.
        let origin = Self::frame(heights).sample([0, depth - 1]);
        let origin = origin.ok_or(MapError::Heights)?;
        HeightGrid::new(
            origin,
            Num::int(CELL),
            STEP,
            u32::try_from(*width).ok().ok_or(MapError::Heights)?,
            Self::flipped(samples, *width),
        )
        .ok_or(MapError::Heights)
    }

    /// `rows`, each `width` entries, in reverse.
    fn flipped<T: Copy>(rows: &[T], width: usize) -> Vec<T> {
        rows.rchunks_exact(width).flatten().copied().collect()
    }
}

mod map_builds;

#[cfg(test)]
mod tests;
