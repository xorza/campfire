use std::mem;

use bevy_math::UVec2;
use campfire_codec::TomlTable;
use campfire_declarations::SectionReaders;
use campfire_units::{GroundError, MetricData};

use super::*;
use crate::zero_hour::format::ini::ai_data_ini::samples::AI_DATA;
use crate::zero_hour::format::ini::locomotor_ini::samples::LOCOMOTORS;
use crate::zero_hour::format::ini::object_ini::samples::{DEFAULT_OBJECTS, MORE_OBJECTS, OBJECTS};
use crate::zero_hour::format::ini::roads_ini::samples::ROADS;
use crate::zero_hour::format::map::map_file::samples::map;
use crate::zero_hour::format::map::map_script_list::MapScriptList;
use crate::zero_hour::format::map::map_script_list::map_script::{MapScript, MapScriptCall};
use crate::zero_hour::format::map::map_script_list::script_kind::CallKind;
use crate::zero_hour::format::map::map_script_list::script_param::{ParamType, ScriptParam};
use crate::zero_hour::format::map::map_side::MapBuild;
use crate::zero_hour::format::map::terrain::{BlendShape, BlendTile};
use crate::zero_hour::format::map::trigger_area::TriggerArea;
use crate::zero_hour::map::map_scripts::{
    AiEntry, BuildListEntry, LostName, MapParam, TeamAi, TeamPlace, TypeName, WaypointPlace,
};
use crate::zero_hour::samples::declared;

/// The map of `text`, read as the engine reads the sections the import writes.
fn read_map(text: &str) -> MapData {
    let mut readers = SectionReaders::default();
    readers.add::<MetricData>(None);
    readers.add::<BoundsData>(None);
    readers.add::<PlayData>(None);
    readers.add::<GroundData>(None);
    readers.add::<MapNavigationData>(None);
    readers.add::<GridData>(None);
    let raw = Toml::parse::<TomlTable>(text).unwrap();
    raw.read_with(MapData::seed(&readers)).unwrap()
}

/// The fixture map's `data/units.toml`.
const UNITS_TOML: &str = r#"[units.americatankcrusader]
pools = ["life"]
tags = ["vehicle"]

[units.americatankcrusader.collision]
height = "1"
radius = "5"

[units.americatankcrusader.combat]
armor = "humanarmor"

[[units.americatankcrusader.combat.armors]]
armor = "structurearmor"
when = "all:armor_upgrade"

[units.americatankcrusader.navigation]
gait = "drive"
weight = "25"

[units.americatankcrusader.stats.life]
base = "400"

[units.americatankcrusader.stats.move_speed]
base = "30.5"

[units.americatankcrusader.stats.turn_rate]
base = "90"

[units.americatankcrusader.turret]
turn_rate = "180"

[units.fortresswall]
flattens = true
tags = ["structure"]

[units.fortresswall.collision]
box = ["20", "5"]
height = "1"

[units.rocks1]
tags = ["cleared_by_build", "wall"]
trampled = true

[units.rocks1.collision]
box = ["10", "2"]
height = "1"
"#;

/// The fixture install's objects.
fn objects() -> ObjectIni {
    ObjectIni::of(&[DEFAULT_OBJECTS, MORE_OBJECTS, OBJECTS])
}

/// The fixture install's objects and locomotors, and the looks of its client objects but the
/// prop of no model's, which a map's import reads.
#[derive(Debug)]
struct MapFixture {
    rules: ZeroHourRules,
    object_looks: BTreeMap<DeclaredName, ObjectLook>,
    ai: AiValues,
}

impl MapFixture {
    fn new() -> Self {
        let mut rules = ZeroHourRules {
            ..ZeroHourRules::of_objects(objects())
        };
        rules.locomotors.read(LOCOMOTORS.as_bytes()).unwrap();
        rules.roads.read(ROADS.as_bytes()).unwrap();
        rules.ai.read(AI_DATA.as_bytes()).unwrap();
        let ai = AiValues::of(&rules.ai.skirmish, &rules.ai.human).unwrap();
        let object_looks = ["oak", "rock", "rockred", "bush"].map(|look| {
            (
                DeclaredName::new(look).unwrap(),
                ObjectLook::new(Vec::new()),
            )
        });
        Self {
            rules,
            object_looks: object_looks.into(),
            ai,
        }
    }

    /// The import of `file`, its objects named in `names`, drawn in `lights` lights, each road
    /// type's texture of 512 texels a side, and its losses, in the order it met them.
    fn import_losing<'r>(
        &'r self,
        file: &ZeroHourMap,
        names: &mut ImportNames<'r>,
        lights: usize,
    ) -> Result<(MapImport, Vec<ImportLoss>), MapError> {
        let roads = MapRoads::of(&file.objects, &self.rules.roads);
        let road_textures: Vec<Option<PackageTexture>> = roads
            .types()
            .iter()
            .map(|_| {
                Some(PackageTexture {
                    path: PackagePath::parse("client/textures/art/textures/road.ktx2").unwrap(),
                    size: UVec2::splat(512),
                })
            })
            .collect();
        let sources = MapSources {
            rules: &self.rules,
            names,
            object_looks: &self.object_looks,
            lights,
            game: TerrainDraw {
                adjust_cliff_textures: true,
                three_way_blends: true,
            },
            textures: &vec![None; file.terrain.fields().classes.len()],
            roads: &roads,
            road_textures: &road_textures,
            bridge_models: &BridgeModels::default(),
            bridge_look: &DeclaredName::new("bridges_0").unwrap(),
            map: &Self::map(),
            water: &WaterTransparency::default(),
            water_texture: None,
            ai: &self.ai,
        };
        let mut losses = LossLog::default();
        let imported = MapImport::new(file, sources, &mut losses)?;
        Ok((imported, losses.finish()))
    }

    /// The name the fixture imports its map by.
    fn map() -> MapName {
        MapName::parse("fixture").unwrap()
    }

    /// The import of `file`, as `import_losing` gives it, its losses left.
    fn import<'r>(
        &'r self,
        file: &ZeroHourMap,
        names: &mut ImportNames<'r>,
        lights: usize,
    ) -> Result<MapImport, MapError> {
        let imported = self.import_losing(file, names, lights)?;
        Ok(imported.0)
    }
}

#[test]
fn a_map_s_lights_are_its_time_of_day_s_on_the_engine_s_axes() {
    let fixture = MapFixture::new();
    let mut file = ZeroHourMap::read(&map(8)).unwrap();
    let mut names = ImportNames::default();
    let imported = fixture.import(&file, &mut names, 3).unwrap();
    // A skirmish's map declares no player, so gives no colors.
    assert_eq!(imported.colors, None);
    // The afternoon's lights: light `l` of time 2 has ambient [2, l, 0], diffuse [2, l, 1]
    // and position [2, l, 2], which is the engine's [2, 2, −l]. The objects' lights are 3 to
    // 5, their ambient light 3's; the terrain's, 0 to 2, are its file's, their ambient light 0's.
    let light = |at: f32| MapLight {
        color: [2.0, at, 1.0],
        direction: Vec3::new(2.0, 2.0, -at),
    };
    assert_eq!(
        MapLights::decode(&imported.lights).unwrap(),
        MapLights::new([2.0, 3.0, 0.0], [3.0, 4.0, 5.0].map(light)).unwrap()
    );
    let terrain = TerrainFile::decode(&imported.terrain).unwrap();
    assert_eq!(
        *terrain.lights(),
        MapLights::new([2.0, 0.0, 0.0], [0.0, 1.0, 2.0].map(light)).unwrap()
    );
    // Drawn in two lights, each keeps its first two.
    let two = fixture.import(&file, &mut names, 2).unwrap();
    assert_eq!(MapLights::decode(&two.lights).unwrap().lights().len(), 2);
    let terrain = TerrainFile::decode(&two.terrain).unwrap();
    assert_eq!(terrain.lights().lights().len(), 2);
    // An object light it draws that goes no way is refused; one it does not draw is not.
    file.lights[1].position = [0.0; 3];
    let refused = fixture.import(&file, &mut names, 3).map(drop);
    assert_eq!(refused, Err(MapError::LightDirection));
    assert!(fixture.import(&file, &mut names, 1).is_ok());
    // So is a terrain light.
    file.lights[1].position = [1.0; 3];
    file.terrain_lights[1].position = [0.0; 3];
    let refused = fixture.import(&file, &mut names, 3).map(drop);
    assert_eq!(refused, Err(MapError::LightDirection));
    assert!(fixture.import(&file, &mut names, 1).is_ok());
}

#[test]
fn a_placed_variation_stands_as_its_parents_type_of_its_place_and_its_own_body() {
    // The tank as the second variation of a jeep, whose first is the tank of a radius of 30: the
    // map's tank stands as the jeep of the second variation, and the bounds hold its own body, of
    // radius 5 at x 30, as the import of the tank alone does
    // (09-zero-hour.md, A chassis converts to the parent of its file).
    let mut fixture = MapFixture::new();
    let jeep = "Object Jeep\n BuildVariations = Wide AmericaTankCrusader\nEnd\n\
                ObjectReskin Wide AmericaTankCrusader\n GeometryMajorRadius = 30.0\nEnd\n";
    (fixture.rules).set_objects(ObjectIni::of(&[
        DEFAULT_OBJECTS,
        MORE_OBJECTS,
        OBJECTS,
        jeep,
    ]));
    let file = ZeroHourMap::read(&map(8)).unwrap();
    let mut names = ImportNames::default();
    let map = read_map(&fixture.import(&file, &mut names, 3).unwrap().map);
    let jeep = &map.units[1];
    assert_eq!((jeep.unit_type.as_str(), jeep.variation), ("jeep", Some(1)));
    let bounds = Toml::parse("min = [\"-10.9998477\", \"-15.0174521\"]\nmax = [35, 10]").unwrap();
    assert_eq!(map.bounds(), bounds);
}

#[test]
fn a_name_stays_on_the_last_object_of_it_the_game_makes() {
    // The tank and the first rock are named `Twin`, the rock after the tank; the wall `Gate`, and
    // so is the object of a template no object names after it, which the game makes no object of.
    // The rock and the wall keep their names, as the game's cache finds a name's newest object
    // first (09-zero-hour.md, A name is its last object's).
    let fixture = MapFixture::new();
    let mut file = ZeroHourMap::read(&map(8)).unwrap();
    let name = |file: &mut ZeroHourMap, template: &str, name: &str| {
        let object = (file.objects.iter_mut())
            .find(|object| object.template == template)
            .unwrap();
        object.name = Some(name.to_owned());
    };
    name(&mut file, "AmericaTankCrusader", "Twin");
    name(&mut file, "Rocks1", "Twin");
    name(&mut file, "FortressWall", "Gate");
    name(&mut file, "Nowhere", "Gate");
    let mut names = ImportNames::default();
    let map = read_map(&fixture.import(&file, &mut names, 3).unwrap().map);
    let named: Vec<(&str, Option<&str>)> = (map.units.iter())
        .map(|unit| (unit.unit_type.as_str(), unit.name.as_deref()))
        .collect();
    assert_eq!(
        named,
        [
            ("fortresswall", Some("Gate")),
            ("americatankcrusader", None),
            ("rocks1", Some("Twin")),
        ]
    );
}

#[test]
fn a_placed_unit_holds_its_flags_its_life_and_its_levels_as_params_and_one_of_none_stands_dead() {
    // A unit the player may pick that gains levels, one of neither, and the wall, of no life;
    // two upgrades the game holds.
    let mut fixture = MapFixture::new();
    let upgrades = b"Upgrade Upgrade_A\n Type = OBJECT\nEnd\nUpgrade Upgrade_B\nEnd\n";
    fixture.rules.upgrades.read(upgrades).unwrap();
    let body = "Body = ActiveBody ModuleTag_01\n MaxHealth = 400.0\n InitialHealth = 400.0\n End\n";
    let added = format!(
        "Object Veteran\n KindOf = VEHICLE SELECTABLE\n ExperienceRequired = 0 200 300 600\n \
         IsTrainable = Yes\n Behavior = AIUpdateInterface ModuleTag_02\n End\n {body}End\nObject Plain\n KindOf = VEHICLE\n {body}End\n"
    );
    (fixture.rules).set_objects(ObjectIni::of(&[
        DEFAULT_OBJECTS,
        MORE_OBJECTS,
        OBJECTS,
        &added,
    ]));
    let params = |tank: &str, object: &str, state: &ObjectState| {
        let mut file = ZeroHourMap::read(&map(8)).unwrap();
        for placed in &mut file.objects {
            if placed.template == "AmericaTankCrusader" {
                placed.template = tank.to_owned();
            }
            if placed.template == object {
                placed.state = state.clone();
            }
        }
        let (imported, losses) = fixture
            .import_losing(&file, &mut ImportNames::default(), 3)
            .unwrap();
        let lost: BTreeSet<ObjectProperty> = (losses.iter())
            .filter_map(|loss| match loss {
                ImportLoss::Placed { property, .. } => Some(*property),
                _ => None,
            })
            .collect();
        let units = read_map(&imported.map).units.into_iter();
        let mut unit = units.filter(|unit| unit.unit_type.as_str() == object.to_lowercase());
        let unit = unit.next().unwrap();
        (unit.params, lost, unit.dead, imported.granted)
    };
    let named = |name: &str| DeclaredName::new(name).unwrap();
    let holds = |names: &[&str]| {
        let names = names.iter().map(|name| ListEntry::Name(named(name)));
        (named("modifiers"), ModeParam::List(names.collect()))
    };
    let life = |share| (named("life"), ModeParam::Value(Scalar::Decimal(share)));
    let state = ObjectState {
        flags: BTreeMap::from([
            (PanelFlag::Enabled, false),
            (PanelFlag::Powered, true),
            (PanelFlag::Indestructible, true),
            (PanelFlag::Unsellable, true),
            (PanelFlag::Selectable, false),
            (PanelFlag::Recruitable, false),
            (PanelFlag::Targetable, false),
        ]),
        health_percent: Some(25),
        most_health: None,
        night: None,
        snow: None,
        sight: None,
        watch: None,
        mood: Some(Mood::Sleep),
        veterancy: 2,
        grants: BTreeMap::from([(0, "Upgrade_A"), (1, "Upgrade_None"), (2, "Upgrade_B")])
            .into_iter()
            .map(|(place, upgrade)| (place, upgrade.to_owned()))
            .collect(),
        others: BTreeSet::new(),
    };
    let quarter = life(Num::ONE / Num::int(4));
    // Its upgrades are its modifiers after its flags', of those the game holds, which the mode
    // declares.
    let (veteran, lost, dead, granted) = params("Veteran", "Veteran", &state);
    assert!(!dead);
    assert_eq!(
        granted,
        BTreeSet::from([named("upgrade_a"), named("upgrade_b")])
    );
    assert_eq!(
        veteran,
        BTreeMap::from([
            holds(&[
                "script_disabled",
                "indestructible",
                "unselectable",
                "unrecruitable",
                "upgrade_a",
                "upgrade_b"
            ]),
            quarter.clone(),
            (named("track"), ModeParam::Name(named("veterancy"))),
            (named("levels"), ModeParam::Value(Scalar::Int(2))),
            (named("stance"), ModeParam::Name(named("sleep"))),
        ])
    );
    assert_eq!(lost, BTreeSet::new());
    let held = holds(&[
        "script_disabled",
        "indestructible",
        "unrecruitable",
        "upgrade_a",
        "upgrade_b",
    ]);
    let plain = BTreeMap::from([held.clone(), quarter]);
    assert_eq!(params("Plain", "Plain", &state).0, plain);
    assert_eq!(
        params("Plain", "FortressWall", &state).0,
        BTreeMap::from([held])
    );
    // A life of none stands dead, as `setInitialHealth` leaves it, with no life to give; one of the
    // whole, or past it, which the game keeps to its most, is as its type makes it; as is a flag
    // of the editor's own value. The wall, of no life, stands alive whatever its health.
    let healthy = |percent| ObjectState {
        flags: BTreeMap::from([(PanelFlag::Selectable, true)]),
        health_percent: Some(percent),
        ..ObjectState::default()
    };
    let of_life = |percent| {
        let (params, _, dead, _) = params("Veteran", "Veteran", &healthy(percent));
        (params, dead)
    };
    assert_eq!(of_life(0), (BTreeMap::new(), true));
    assert_eq!(
        of_life(1),
        (BTreeMap::from([life(Num::ONE / Num::int(100))]), false)
    );
    assert_eq!(of_life(100), (BTreeMap::new(), false));
    assert_eq!(of_life(600), (BTreeMap::new(), false));
    assert!(!params("Plain", "FortressWall", &healthy(0)).2);
    // Its own most health adds to its type's 400 what it passes it by, or takes what it falls
    // short: 1200 adds 800, 50 takes 350, 400 adds nothing. Of none, the import makes nothing of
    // it, a loss; dead, it stands dead; the wall, of no life, takes none.
    let most = |most, percent| {
        let state = ObjectState {
            most_health: Some(most),
            health_percent: percent,
            ..ObjectState::default()
        };
        let (params, lost, _, _) = params("Plain", "Plain", &state);
        (params, lost)
    };
    let gain = |life| {
        (
            named("life_gain"),
            ModeParam::Value(Scalar::Decimal(Num::int(life))),
        )
    };
    let none = BTreeSet::new();
    assert_eq!(
        most(1200, None),
        (BTreeMap::from([gain(800)]), none.clone())
    );
    assert_eq!(
        most(50, Some(100)),
        (BTreeMap::from([gain(-350)]), none.clone())
    );
    let quarter = life(Num::ONE / Num::int(4));
    assert_eq!(
        most(400, Some(25)),
        (BTreeMap::from([quarter.clone()]), none.clone())
    );
    // Beside a wound, the gain and the share both, the share taken of the new most.
    assert_eq!(
        most(1200, Some(25)),
        (BTreeMap::from([gain(800), quarter]), none.clone())
    );
    let lost = BTreeSet::from([ObjectProperty::MostHealth]);
    assert_eq!(most(0, None), (BTreeMap::new(), lost));
    assert_eq!(most(1200, Some(0)), (BTreeMap::new(), none.clone()));
    let wall = ObjectState {
        most_health: Some(1200),
        ..ObjectState::default()
    };
    let (walled, lost, _, _) = params("Plain", "FortressWall", &wall);
    assert_eq!((walled, lost), (BTreeMap::new(), none));
    // On the map of no night and no snow, a unit of its own night holds the modifier of it, and
    // of its own clear weather none, as it is the map's.
    let own_night = ObjectState {
        night: Some(true),
        snow: Some(false),
        ..ObjectState::default()
    };
    let (held, ..) = params("Plain", "Plain", &own_night);
    assert_eq!(held, BTreeMap::from([holds(&["own_night"])]));
    // Its own sight of 150 and watch of 90, the wall's too, of no life.
    let seeing = ObjectState {
        sight: Some(150),
        watch: Some(90),
        ..ObjectState::default()
    };
    let range = |name, range| {
        (
            named(name),
            ModeParam::Value(Scalar::Decimal(Num::int(range))),
        )
    };
    for object in ["Plain", "FortressWall"] {
        let (held, ..) = params("Plain", object, &seeing);
        assert_eq!(
            held,
            BTreeMap::from([range("sight", 150), range("watch", 90)])
        );
    }
    // A unit of no mood of its own takes its team's, aggressive; its own normal one stands over
    // it, and gives no stance, as none, nor does the team of a normal one; one of no AI, as the
    // plain unit, takes none (campaign.md, A unit's mood is a stance).
    let moody = |tank: &str, mood: Option<Mood>, aggressiveness: i32| {
        let mut file = ZeroHourMap::read(&map(8)).unwrap();
        file.teams.push(TeamTemplate {
            name: "teamMoody".to_owned(),
            aggressiveness,
            ..TeamTemplate::default()
        });
        for placed in &mut file.objects {
            if placed.template == "AmericaTankCrusader" {
                placed.template = tank.to_owned();
                placed.owner = "teamMoody".to_owned();
                placed.state.mood = mood;
            }
        }
        let imported = fixture
            .import(&file, &mut ImportNames::default(), 3)
            .unwrap();
        let units = read_map(&imported.map).units.into_iter();
        let mut unit = units.filter(|unit| unit.unit_type.as_str() == tank.to_lowercase());
        unit.next().unwrap().params
    };
    let stance = |name: &str| BTreeMap::from([(named("stance"), ModeParam::Name(named(name)))]);
    assert_eq!(moody("Veteran", None, 2), stance("aggressive"));
    assert_eq!(moody("Veteran", Some(Mood::Passive), 2), stance("passive"));
    assert_eq!(moody("Veteran", Some(Mood::Normal), 2), BTreeMap::new());
    assert_eq!(moody("Veteran", None, 0), BTreeMap::new());
    assert_eq!(moody("Plain", None, 2), BTreeMap::new());
}

#[test]
fn a_fence_stands_at_its_lines_middle() {
    // The tank's place, (30, 5), holds a railing 20 m long from 4 m behind it: at no turn it
    // stands 10 − 4 = 6 ahead, at x 36, z −5, its box of 20 × 2 reaching x 46; at π/2 the line
    // runs along the original's y, toward −z, which an offset of 10 makes start at the place.
    let mut fixture = MapFixture::new();
    let railing = "Object Railing\n KindOf = IMMOBILE\n FenceWidth = 20.0\n FenceXOffset = 4.0\nEnd\n\
                   ObjectReskin Plank Railing\n FenceXOffset = 10.0\nEnd\n";
    (fixture.rules).set_objects(ObjectIni::of(&[
        DEFAULT_OBJECTS,
        MORE_OBJECTS,
        OBJECTS,
        railing,
    ]));
    let mut file = ZeroHourMap::read(&map(8)).unwrap();
    let tank = (file.objects.iter())
        .position(|object| object.template == "AmericaTankCrusader")
        .unwrap();
    file.objects[tank].template = "Railing".to_owned();
    file.objects[tank].angle = 0.0;
    let imported = |file: &ZeroHourMap| {
        let mut names = ImportNames::default();
        read_map(&fixture.import(file, &mut names, 3).unwrap().map)
    };
    let placed = |file: &ZeroHourMap| {
        let units = imported(file).units.into_iter();
        let mut fences = units.filter(|unit| unit.unit_type.as_str() != "fortresswall");
        fences.next().unwrap().position
    };
    let at = |x: i64, z: i64| MapPoint::Ground([Num::int(x), Num::int(z)]);
    assert_eq!(placed(&file), at(36, -5));
    assert_eq!(imported(&file).bounds().max(), [Num::int(46), Num::int(10)]);
    // A line whose middle is its place stands there.
    file.objects[tank].template = "Plank".to_owned();
    assert_eq!(placed(&file), at(30, -5));
}

#[test]
fn a_map_imports_to_its_heights_units_and_markers_computed_by_hand() {
    let fixture = MapFixture::new();
    let mut file = ZeroHourMap::read(&map(8)).unwrap();
    let mut names = ImportNames::default();
    let (imported, losses) = fixture.import_losing(&file, &mut names, 3).unwrap();

    // 4 × 3 samples, a border of 1: x from −10 to 20, and z from −(3 − 1 − 1) · 10 = −10 to
    // 10, the file's last row first.
    let heights = Binary::decode::<HeightGrid>(&imported.heights).unwrap();
    let expected = HeightGrid::new(
        [Num::int(-10), Num::int(-10)],
        Num::int(10),
        Num::int(5) / Num::int(8),
        4,
        vec![8, 20, 10, 40, 16, 5, 6, 7, 0, 1, 2, 3],
    )
    .unwrap();
    assert_eq!(heights, expected);

    // The file's row 2 is the engine's row 0, so its cell of column x and row y is the
    // engine's (2 − y) · 4 + x: its last, a cliff of tile 3, the engine's 3; its first, a
    // cliff of tile 0, the engine's 8; its cell 2, of cliff UVs, the engine's 10.
    let cells = MapImport::flipped(&file.terrain.fields().cells, file.heights.width);
    assert_eq!(cells.len(), 12);
    assert!(cells[3].cliff && cells[3].tile == 3);
    assert!(cells[8].cliff && cells[8].tile == 0);
    assert_eq!(cells[10].cliff_uv, Some(0));
    assert_eq!(cells[5].blend, Some(0));
    assert_eq!(cells[6].extra_blend, Some(0));
    assert_eq!(cells.iter().filter(|cell| cell.cliff).count(), 2);
    // The terrain file: the game draws 3 × 2 cells. Its overlays are the blend of the game's
    // cell [1, 1], the file's [1, 0], and the third blend of [2, 1], the file's [2, 0]. Its
    // classes have no texture here, so no tile copies, each block keeps its border, and every
    // cell is untextured.
    let terrain = Binary::decode::<TerrainFile>(&imported.terrain).unwrap();
    assert_eq!(
        (terrain.quads().columns, terrain.quads().ground.len()),
        (4, 6)
    );
    let overlays: Vec<u32> = terrain
        .quads()
        .overlays
        .iter()
        .map(|overlay| overlay.cell)
        .collect();
    assert_eq!(overlays, [1, 2]);
    // The gravel road's texture alone is copied, beside the classes, and wrapped.
    assert_eq!(terrain.texture().copies.len(), 1);
    assert_eq!(terrain.texture().copies[0].to, UVec2::new(2052, 4));
    assert_eq!(terrain.texture().wraps.len(), 3);
    assert_eq!(terrain.texture().size, UVec2::new(4096, 1024));
    assert_eq!(terrain.surface(), SURFACE);
    let untextured = ImportLoss::UntexturedCells {
        map: MapFixture::map(),
        cells: 6,
    };
    assert!(losses.contains(&untextured), "{losses:?}");
    // The gravel road from the game's (−10, 5) to (20, 5), 15.75 to each side, covers the
    // grid's 3 × 2 cells and runs 0.75 past its south and north edges and 10.75 past them: its
    // parts cover its 30 · 31.5 = 945 square units once. Each sample is a corner of the parts
    // around it, at its height and 0.078125 over it, on the engine's axes, `z` the game's `−y`;
    // past the edges, a corner stands on the edge's nearest sample, as (−10, −10.75) on 0 steps
    // and (20, 20.75) on 40.
    assert_eq!(
        imported.road_pieces,
        RoadPieces {
            segments: 1,
            ..RoadPieces::default()
        }
    );
    let roads = losses
        .iter()
        .filter(|loss| matches!(loss, ImportLoss::Road { .. }));
    assert_eq!(roads.count(), 0);
    let decals = terrain.decals();
    let area: f32 = decals
        .triangles
        .iter()
        .map(|triangle| {
            let [a, b, c] = triangle.map(|at| decals.vertices[at as usize].position);
            (b - a).cross(c - a).y / 2.0
        })
        .sum();
    // The corners where the road's diagonal crosses the cells' round to `f32`, which moves the
    // sum by thousandths, where a part missed or laid twice moves it by a part's area.
    assert!((area - 945.0).abs() < 1e-3, "{area}");
    let rows: [[u8; 4]; 3] = [[0, 1, 2, 3], [16, 5, 6, 7], [8, 20, 10, 40]];
    let samples = rows.iter().zip([-10.0, 0.0, 10.0]).flat_map(|(row, y)| {
        row.iter()
            .zip([-10.0, 0.0, 10.0, 20.0])
            .map(move |(&steps, x)| Vec3::new(x, f32::from(steps) * 0.625 + 0.078125, -y))
    });
    let past = [
        Vec3::new(-10.0, 0.078125, 10.75),
        Vec3::new(20.0, 25.078125, -20.75),
    ];
    for corner in samples.chain(past) {
        assert!(
            decals
                .vertices
                .iter()
                .any(|vertex| vertex.position == corner),
            "{corner}"
        );
    }
    assert_eq!(
        file.terrain.fields().blends,
        [BlendTile {
            tile: 4,
            shape: BlendShape::LeftDiagonal { long: true },
            inverted: true,
            flipped: true,
            custom_edge: None,
        }]
    );

    // The tank at the original's (30, 5) stands at x 30, z −5, turned π/2 in `f32`,
    // 1,509,949,482 steps of 2⁻²⁴ degrees. The rock at (−10, 15), 4.5 below the ground,
    // turned 4.729842 − 2π = −1.5533433 in `f32`, −1,493,172,475.64 steps, so
    // −1,493,172,476, a fence 10 m long, stands at its line's middle 5 m along its facing of
    // −89.000015°, (−10 + 5 cos, 15 + 5 sin) = (−9.9127393, 10.0007615). The wall at (10, 0), which the map lists after both, comes first, as the
    // game spawns bridge-like objects before the others. The waypoint at (12.5, 7.5) is marker
    // `w3`. The road's start and end are none.
    let map = read_map(&imported.map);
    let decimal = |text: &str| text.parse::<Num>().unwrap();
    let ground = |x: &str, z: &str| MapPoint::Ground([decimal(x), decimal(z)]);
    let unit = |unit_type: &str, position, angle: i64, height: Num| PlacedUnitData {
        unit_type: DeclaredName::new(unit_type).unwrap(),
        team: DeclaredName::new("neutral").unwrap(),
        position,
        angle: Num::from_bits(angle),
        height,
        path: None,
        from: None,
        rail: None,
        variation: None,
        dead: false,
        name: None,
        owner: None,
        params: BTreeMap::new(),
    };
    assert_eq!(
        map.units,
        [
            unit("fortresswall", ground("10", "0"), 0, Num::ZERO),
            unit(
                "americatankcrusader",
                ground("30", "-5"),
                1_509_949_482,
                Num::ZERO
            ),
            unit(
                "rocks1",
                ground("-9.9127394", "-10.00076145"),
                -1_493_172_476,
                Num::int(-9) / Num::int(2)
            ),
        ]
    );
    // The waypoint, whose links lead to no waypoint and to itself, links to none; the script's
    // area is a region of its points, `y` negated as `z`.
    let point = |x: i64, z: i64| MapPoint::Ground([Num::int(x), Num::int(z)]);
    assert_eq!(
        map.markers,
        [
            MarkerData {
                name: DeclaredName::new("w3").unwrap(),
                tags: vec![DeclaredName::new("waypoint").unwrap()],
                position: Some(ground("12.5", "-7.5")),
                region: None,
                watched: false,
                team: None,
                params: [(
                    DeclaredName::new("name").unwrap(),
                    ModeParam::Text("Fixture_Center".to_owned()),
                )]
                .into(),
            },
            MarkerData {
                name: DeclaredName::new("a0").unwrap(),
                tags: vec![DeclaredName::new("area").unwrap()],
                position: None,
                region: Some(RegionData(vec![point(0, 0), point(10, 0), point(0, -10)])),
                watched: false,
                team: None,
                params: [(
                    DeclaredName::new("name").unwrap(),
                    ModeParam::Text("Script".to_owned()),
                )]
                .into(),
            },
        ]
    );
    // The bounds hold the heights, the rock's line, its half edges (0.0872607, 4.9992385) and
    // (−0.9998477, 0.0174521), so reaching 1.0871084 and 5.0166906 from its place, to x
    // −10.9998477 and z −15.0174521, and the tank's body, of radius 5 at x 30, to x 35; the wall's
    // box, of reach 10 and 2.5 from (10, 0), lies within; not the tree's x of 50, which the sim
    // does not hold.
    let bounds = Toml::parse("min = [\"-10.9998477\", \"-15.0174521\"]\nmax = [35, 10]").unwrap();
    assert_eq!(map.bounds(), bounds);
    // The play area is the boundary's 2 × 1 cells from the world's corner, x 0 to 20 and z −10
    // to 0; one of 9 × 1 cells, to x 90, is held to the bounds' x of 35.
    let play = |min: [i64; 2], max: [i64; 2]| {
        Some(PlayData(
            Bounds::new(min.map(Num::int), max.map(Num::int)).unwrap(),
        ))
    };
    assert_eq!(map.section::<PlayData>().copied(), play([0, -10], [20, 0]));
    // The ground of the original's logic: split on the file's 1 to 3, and the partition's
    // cells of 40 from the world's corner over the boundary of 2 × 1 cells, x 0 to 20 and the
    // original's y 0 to 10, the engine's z 0 to −10. A boundary past the heights, 9 cells to
    // x 90, holds 3 × 1 cells, fewer than its 12 samples, and loads; one of 100 × 100 cells,
    // 25 × 25 partition cells, more than its samples, is refused.
    let span = CoarseSpan {
        cell: Num::int(40),
        from: [Num::ZERO; 2],
        to: [Num::int(20), Num::int(-10)],
    };
    let ground = GroundData {
        split: CellSplit::OneThree,
        high: Some(span),
    };
    assert_eq!(map.ground_data(), Some(ground));
    let mut wide = file.clone();
    wide.heights.boundaries = vec![[9, 1]];
    let wide_map = read_map(&fixture.import(&wide, &mut names, 3).unwrap().map);
    assert_eq!(
        wide_map.section::<PlayData>().copied(),
        play([0, -10], [35, 0])
    );
    wide.heights.boundaries = vec![[2, 1], [100, 100]];
    let refused = fixture.import(&wide, &mut names, 3).map(drop);
    assert_eq!(refused, Err(MapError::Ground(GroundError::CoarseCount)));
    // The tree, the prop 1 above the ground, its reskin and the fluff are client objects, in
    // the map's order, of their templates' looks; the prop of no look, the template no object
    // names and the one of another case are none; the fence that a build clears is a unit.
    let client = |look: &str, x: i64, z: i64, height: i64| ClientObject {
        look: DeclaredName::new(look).unwrap(),
        position: [Num::int(x), Num::int(z)],
        height: Num::int(height),
        angle: Num::ZERO,
        conditions: None,
    };
    assert_eq!(
        ClientObjects::decode(&imported.objects).unwrap(),
        ClientObjects {
            objects: vec![
                client("oak", 50, 0, 0),
                client("rock", 5, -5, 1),
                client("rockred", 5, 5, 0),
                client("bush", 0, -5, 0),
            ]
        }
    );
    // A day map of fair weather sets no condition: its looks draw their own models. A night
    // map sets `night`, a snowy one `snow`, and a snowy night both.
    assert_eq!(imported.conditions, b"conditions = []\n");
    let mut dark = file.clone();
    for (night, snow, conditions) in [
        (true, false, r#"["night"]"#),
        (false, true, r#"["snow"]"#),
        (true, true, r#"["night", "snow"]"#),
    ] {
        dark.conditions = LookConditions { night, snow };
        let written = fixture
            .import(&dark, &mut ImportNames::default(), 3)
            .unwrap();
        assert_eq!(
            written.conditions,
            format!("conditions = {conditions}\n").into_bytes()
        );
    }
    // On a night map, the oak of its own day draws in none, the rock of its own snow in night
    // and snow, and the red rock of its own night in the map's, as its own is the map's.
    dark.conditions = LookConditions {
        night: true,
        snow: false,
    };
    for placed in &mut dark.objects {
        let (night, snow) = match placed.template.as_str() {
            "Oak" => (Some(false), None),
            "Rock" => (None, Some(true)),
            "RockRed" => (Some(true), None),
            _ => continue,
        };
        (placed.state.night, placed.state.snow) = (night, snow);
    }
    let written = fixture
        .import(&dark, &mut ImportNames::default(), 3)
        .unwrap();
    let drawn = ClientObjects::decode(&written.objects).unwrap().objects;
    let conditions = drawn.iter().map(|object| object.conditions.clone());
    let named = |names: &[&str]| {
        names
            .iter()
            .map(|name| DeclaredName::new(name).unwrap())
            .collect()
    };
    assert_eq!(
        conditions.collect::<Vec<_>>(),
        [Some(vec![]), Some(named(&["night", "snow"])), None, None]
    );
    // Its navigation's cells are the pathfinder's, of 10 m. Its cliffs, the game's cells
    // [0, 0] and [3, 2] of 4 × 3, grow over [0, 0] to [1, 1] and [2, 1] to [3, 2] but the
    // cells [0, 0] and [1, 0], a corner of each under the standing water, which stay water:
    // the cliffs' runs 0 to 3 of row 1 and 2 to 3 of row 2, and the water's 0 to 1 of row 0.
    // The game's row `y` of its 3 rows of samples spans z from −10 + 20 − 10 (y + 1) = −10 y to
    // 10 − 10 y, as the heights' north west is (−10, −10), and column `x` x from −10 + 10 x. In
    // the bounds, the cliffs' walls are x −10 to 30 by z −10 to 0 and x 10 to 30 by z −20 to
    // −10 cut at the bounds' z −15.0174521, and the water's, of the surface water, x −10 to 10
    // by z 0 to 10 (09-zero-hour.md, Water is a surface).
    let navigation = map.section::<MapNavigationData>().unwrap();
    assert_eq!(navigation.cell, Num::int(10));
    // Its grid's cells are the partition's, of 40 m, with no brush, shrouded.
    let grid = map.section::<GridData>().unwrap();
    assert_eq!(
        (grid.cell, grid.brush.len(), grid.shroud),
        (Num::int(40), 0, true)
    );
    let square = |[x0, z0, x1, z1]: [i64; 4]| {
        [[x0, z0], [x1, z0], [x1, z1], [x0, z1]]
            .map(|[x, z]| MapPoint::Ground([Num::int(x), Num::int(z)]))
            .to_vec()
    };
    let walls: Vec<_> = (navigation.walls.iter().cloned())
        .map(|wall| (wall.surface, wall.points))
        .collect();
    assert_eq!(
        walls,
        [
            (None, square([-10, -10, 30, 0])),
            (
                None,
                [[10, -15], [30, -15], [30, -10], [10, -10]]
                    .map(|[x, z]| {
                        let z = if z == -15 {
                            "-15.0174521".parse().unwrap()
                        } else {
                            Num::int(z)
                        };
                        MapPoint::Ground([Num::int(x), z])
                    })
                    .to_vec(),
            ),
            (Some(declared("water")), square([-10, 0, 10, 10])),
        ]
    );
    // The tank, a vehicle, drives on its treads, 30.5 m and 90° a second, a circle of √(4² + 3²) =
    // 5 m, lives by its active body, 400, in a soldier's armor and a building's once its upgrade
    // sets its armor set's flag, and turns its gun on a turret of 180° a second within 33,644,228 ·
    // 2⁻²⁴°; the wall is a structure, a box of 2 · 10 by 2 · 2.5 m, which flattens the ground it is
    // built on, whose inactive body gives it no life; the fence is a wall a build clears, a box of its
    // line, 10 by 2 m. Each body has the game's default height, 1 m, as no geometry names its own.
    let units = mem::take(&mut names)
        .into_production()
        .into_projectiles()
        .close()
        .bare_file();
    assert_eq!(units.text, UNITS_TOML);
    assert_eq!(units.max_speed, Some(Num::int(61) / Num::int(2)));

    // A waypoint takes no place in the bounds. Moved to the bounds' x of 35 it stays; past
    // it, at 35.5, it is dropped by its name, and the bounds stay as they are.
    let dropped_waypoints = |losses: &[ImportLoss]| -> Vec<String> {
        (losses.iter())
            .filter_map(|loss| match loss {
                ImportLoss::Waypoint { waypoint, .. } => Some(waypoint.clone()),
                _ => None,
            })
            .collect()
    };
    assert_eq!(dropped_waypoints(&losses), [""; 0]);
    let waypoint = 2;
    for (x, kept) in [(35.0, true), (35.5, false)] {
        file.objects[waypoint].position[0] = x;
        let (moved, moved_losses) = fixture.import_losing(&file, &mut names, 3).unwrap();
        let map = read_map(&moved.map);
        assert_eq!(map.bounds(), bounds);
        let waypoints = map
            .markers
            .iter()
            .filter(|marker| marker.position.is_some());
        assert_eq!(waypoints.count(), usize::from(kept));
        let dropped: &[&str] = if kept { &[] } else { &["Fixture_Center"] };
        assert_eq!(dropped_waypoints(&moved_losses), dropped);
    }

    // A map of starts from `Player_1_Start` on in a row, two or more, is a skirmish's: each
    // start of those slots is tagged `start` too, and each rally `rally`, with its player slot
    // from 0. One past a gap in the row, a map of one start or none of slot 1, and another
    // slot's, case's or name's waypoint are waypoints alone.
    file.objects[waypoint].position[0] = 12.5;
    let base = file.objects[waypoint].clone();
    let tags = |names: &[&str]| {
        let mut placed = file.clone();
        placed.areas.clear();
        placed.objects.retain(|object| object.waypoint.is_none());
        for (id, name) in (10..).zip(names) {
            let mut object = base.clone();
            let point = object.waypoint.as_mut().unwrap();
            (point.id, point.name) = (id, name.as_bytes().to_vec());
            placed.objects.push(object);
        }
        let markers = read_map(
            &fixture
                .import(&placed, &mut ImportNames::default(), 3)
                .unwrap()
                .map,
        )
        .markers;
        let place = DeclaredName::new("place").unwrap();
        let marked = |marker: &MarkerData| {
            let tags = marker.tags.iter().map(DeclaredName::as_str);
            let mut marked = tags.collect::<Vec<_>>().join(" ");
            if let Some(ModeParam::Value(Scalar::Int(place))) = marker.params.get(&place) {
                marked = format!("{marked} {place}");
            }
            marked
        };
        markers.iter().map(marked).collect::<Vec<_>>()
    };
    let [waypoint, start, rally] =
        ["waypoint", "waypoint start", "waypoint rally"].map(str::to_owned);
    let row = [
        "Player_1_Start",
        "Player_2_Start",
        "Player_2_Rally",
        "Player_4_Start",
    ];
    assert_eq!(
        tags(&row),
        [
            format!("{start} 0"),
            format!("{start} 1"),
            format!("{rally} 1"),
            waypoint.clone()
        ]
    );
    let alone = [waypoint.clone(), waypoint.clone()];
    assert_eq!(tags(&["Player_1_Start", "Player_1_Rally"]), alone);
    assert_eq!(tags(&["Player_2_Start", "Player_3_Start"]), alone);
    let eight: Vec<String> = (1..=8).map(|n| format!("Player_{n}_Start")).collect();
    let mut all: Vec<&str> = eight.iter().map(String::as_str).collect();
    all.push("Player_8_Rally");
    let mut expected: Vec<String> = (0..8).map(|slot| format!("{start} {slot}")).collect();
    expected.push(format!("{rally} 7"));
    assert_eq!(tags(&all), expected);
    let others = [
        "Player_1_Start",
        "Player_2_Start",
        "Player_02_Rally",
        "player_1_rally",
        "Player_1_Spawn",
        "Player_9_Start",
        "Player_0_Start",
    ];
    let mut expected = vec![format!("{start} 0"), format!("{start} 1")];
    expected.extend(std::iter::repeat_n(waypoint, 5));
    assert_eq!(tags(&others), expected);
}

#[test]
fn a_maps_waypoints_keep_their_labels_and_links_and_its_areas_their_polygons() {
    let fixture = MapFixture::new();
    let mut file = ZeroHourMap::read(&map(8)).unwrap();
    let base = file.objects[2].clone();
    file.objects.retain(|object| object.waypoint.is_none());
    // Waypoints 10 to 13 of no labels, 11 of two, the second of capitals, and 10 and 13 of `1`, a
    // number, dropped once; 13 links both ways; 20 to 29 a row.
    for id in (10..=13).chain(20..=29) {
        let mut object = base.clone();
        let point = object.waypoint.as_mut().unwrap();
        point.id = id;
        point.name = format!("P{id}").into_bytes();
        point.labels = match id {
            11 => vec![b"Center1".to_vec(), b"Tank3 Path".to_vec()],
            10 | 13 => vec![b"1".to_vec()],
            _ => Vec::new(),
        };
        point.both_ways = id == 13;
        object.position[0] = if id == 12 { 99.0 } else { 12.5 };
        file.objects.push(object);
    }
    // 10 → 11 once though given twice, 11 → 12 to a waypoint past the bounds, which is dropped,
    // 13 → 10 and back, 12 → 10 from the dropped one, none to an unknown waypoint or to itself,
    // and 20 → 21 to 29, nine links, of which the first eight are kept.
    file.links = vec![
        [10, 11],
        [10, 11],
        [11, 12],
        [13, 10],
        [12, 10],
        [10, 99],
        [10, 10],
    ];
    file.links.extend((21..=29).map(|to| [20, to]));
    // Areas: one past the bounds and one of crossed edges are dropped by their names.
    file.areas.push(TriggerArea {
        name: b"Far".to_vec(),
        points: vec![[0, 0], [100, 0], [0, 10]],
    });
    file.areas.push(TriggerArea {
        name: b"Crossed".to_vec(),
        points: vec![[0, 0], [10, 10], [10, 0], [0, 10]],
    });
    let (imported, losses) = fixture
        .import_losing(&file, &mut ImportNames::default(), 3)
        .unwrap();
    // Each drop is a loss of the map's, in the order the import meets it: the label as it reads
    // the waypoints, then the waypoint past the bounds, then the areas.
    let map = MapFixture::map;
    let dropped: Vec<&ImportLoss> = (losses.iter())
        .filter(|loss| {
            matches!(
                loss,
                ImportLoss::Label { .. } | ImportLoss::Waypoint { .. } | ImportLoss::Area { .. }
            )
        })
        .collect();
    assert_eq!(
        dropped,
        [
            &ImportLoss::Label {
                map: map(),
                label: "1".to_owned(),
            },
            &ImportLoss::Waypoint {
                map: map(),
                waypoint: "P12".to_owned(),
            },
            &ImportLoss::Area {
                map: map(),
                area: "Far".to_owned(),
            },
            &ImportLoss::Area {
                map: map(),
                area: "Crossed".to_owned(),
            },
        ]
    );
    let map = read_map(&imported.map);
    let param = |marker: &str, param: &str| {
        let marker = map.markers.iter().find(|held| held.name.as_str() == marker);
        let param = marker.unwrap().params.get(&declared(param)).cloned();
        let entries = |param: ModeParam| match param {
            ModeParam::List(entries) => entries,
            other => panic!("a list param: {other:?}"),
        };
        let texts = param.map_or_else(Vec::new, entries).into_iter();
        let text = |entry| match entry {
            ListEntry::Name(name) => name.as_str().to_owned(),
            ListEntry::Text(text) => text,
            ListEntry::Value(value) => panic!("a text: {value:?}"),
        };
        texts.map(text).collect::<Vec<String>>()
    };
    assert_eq!(param("w10", "links"), ["w11", "w13"]);
    assert_eq!(param("w11", "links"), Vec::<String>::new());
    assert_eq!(param("w13", "links"), ["w10"]);
    let row: Vec<String> = (21..=28).map(|to| format!("w{to}")).collect();
    assert_eq!(param("w20", "links"), row);
    assert_eq!(param("w11", "labels"), ["center1", "tank3 path"]);
    assert_eq!(param("w10", "labels"), Vec::<String>::new());
    let areas: Vec<&str> = (map.markers.iter())
        .filter(|marker| marker.region.is_some())
        .map(|marker| marker.name.as_str())
        .collect();
    assert_eq!(areas, ["a0"]);
}

#[test]
fn a_maps_scripts_name_the_teams_they_use_its_waypoints_and_the_types_they_make() {
    // A map of one side, The_Player, whose script makes a tank of Convoy at Fixture_Center, the
    // map's one waypoint, 0, and a unit of `Nowhere`, a template no object defines, then deletes
    // Wild. Convoy, The_Player's, holds the tank, the map's unit 1, and Wild, of the neutral
    // side, the rock of 2,000 m up, 2; teamThe_Player, which no script names, is left out. The
    // side's build list stands a tank, Base1, at the start at (20, 30) of the game's ground,
    // rebuilt twice, its fourth unit, then builds one of no end and drops a type of no object.
    let fixture = MapFixture::new();
    let mut file = ZeroHourMap::read(&map(8)).unwrap();
    let mut own = |template: &str, owner: &str| {
        let object = (file.objects.iter_mut())
            .find(|object| object.template == template)
            .unwrap();
        owner.clone_into(&mut object.owner);
    };
    own("AmericaTankCrusader", "Convoy");
    own("Rocks1", "Wild");
    let text = |kind, text: &str| ScriptParam::Value {
        kind,
        int: 0,
        real: 0.0,
        text: text.to_owned(),
    };
    let create = |template: &str| MapScriptCall {
        kind: CallKind::named("CREATE_UNNAMED_ON_TEAM_AT_WAYPOINT"),
        params: vec![
            text(ParamType::ObjectType, template),
            text(ParamType::Team, "Convoy"),
            text(ParamType::Waypoint, "Fixture_Center"),
        ],
    };
    let delete = MapScriptCall {
        kind: CallKind::named("TEAM_DELETE"),
        params: vec![text(ParamType::Team, "Wild")],
    };
    let entered = MapScriptCall {
        kind: CallKind::named("TEAM_ENTERED_AREA_PARTIALLY"),
        params: vec![
            text(ParamType::Team, "Convoy"),
            text(ParamType::TriggerArea, "Script"),
            text(ParamType::SurfacesAllowed, ""),
        ],
    };
    let script = MapScript {
        name: "Make".to_owned(),
        active: true,
        one_shot: true,
        easy: true,
        normal: true,
        hard: true,
        subroutine: false,
        delay_s: 0,
        conditions: vec![vec![entered]],
        actions: vec![create("AmericaTankCrusader"), create("Nowhere"), delete],
        actions_false: Vec::new(),
        unnamed: None,
    };
    let build = |name: &str, kind: &str, initially_built, rebuilds| MapBuild {
        name: name.to_owned(),
        kind: kind.to_owned(),
        point: [20.0, 30.0],
        angle: 0.0,
        initially_built,
        rebuilds,
        script: String::new(),
        health_percent: 100,
        unsellable: false,
    };
    file.sides = vec![MapSide {
        name: "The_Player".to_owned(),
        build_list: vec![
            build("Base1", "AmericaTankCrusader", true, 2),
            build("", "AmericaTankCrusader", false, MapBuild::UNLIMITED),
            build("", "Nowhere", false, 1),
        ],
        scripts: MapScriptList {
            scripts: vec![script],
            groups: Vec::new(),
        },
        ..MapSide::default()
    }];
    let team = |name: &str, owner: &str| TeamTemplate {
        name: name.to_owned(),
        owner: owner.to_owned(),
        ..TeamTemplate::default()
    };
    // The side's default team is passive, and Wild alert.
    file.teams = vec![
        TeamTemplate {
            aggressiveness: -1,
            ..team("teamThe_Player", "The_Player")
        },
        team("Convoy", "The_Player"),
        TeamTemplate {
            aggressiveness: 1,
            ..team("Wild", "")
        },
    ];
    let (imported, losses) = fixture
        .import_losing(&file, &mut ImportNames::default(), 3)
        .unwrap();
    let map = read_map(&imported.map);
    let units: Vec<&str> = (map.units.iter())
        .map(|unit| unit.unit_type.as_str())
        .collect();
    assert_eq!(
        units,
        [
            "fortresswall",
            "americatankcrusader",
            "rocks1",
            "americatankcrusader"
        ]
    );
    let base = &map.units[3];
    assert_eq!(base.name.as_deref(), Some("Base1"));
    assert_eq!(base.owner, Some(0));
    assert_eq!(base.team, declared("player_1"));
    assert_eq!(
        base.params,
        BTreeMap::from([(declared("stance"), ModeParam::Name(declared("passive")))])
    );
    assert_eq!(
        base.position,
        MapPoint::Ground([Num::int(20), Num::int(-30)])
    );
    // Its one player, of no faction and no color of its own, wears the neutral player's white.
    let colors = imported.colors.as_deref().map(String::from_utf8_lossy);
    assert_eq!(colors.as_deref(), Some("players = [[255, 255, 255]]\n"));
    let no_type = ImportLoss::MapScript {
        map: MapFixture::map(),
        dropped: Dropped::of("Nowhere", MapScriptDropCause::NoType),
    };
    assert!(losses.contains(&no_type), "{losses:?}");
    let file = imported.scripts.unwrap();
    let entry = |name: &str, team: &str, player, units| TeamEntry {
        name: name.to_owned(),
        team: declared(team),
        player,
        units,
        singleton: false,
        kept: false,
        on_create: None,
        members: Vec::new(),
        reinforcement: None,
        ai: None,
        stance: None,
    };
    // Convoy, of its player's, holds how its side builds it, of its template's defaults.
    let convoy = TeamEntry {
        ai: Some(TeamAi {
            priority: 0,
            rise: 0,
            fall: 0,
            recruitable: false,
            home: None,
            idle_frames: None,
            condition: None,
            acts: false,
            most_instances: 0,
            reinforces: false,
        }),
        ..entry("Convoy", "player_1", Some(0), vec![1])
    };
    let wild = TeamEntry {
        stance: Some(declared("alert")),
        ..entry("Wild", "neutral", None, vec![2])
    };
    assert_eq!(file.teams, [convoy, wild]);
    // A side's default team's buildings are its player's; the values are the game's `AIData`'s.
    let entry = |builds, unit| BuildListEntry {
        player: 0,
        unit_type: declared("americatankcrusader"),
        point: [Num::int(20), Num::int(-30)],
        angle: Num::ZERO,
        builds,
        unit,
        hole: None,
    };
    assert_eq!(
        file.ai,
        Some(AiEntry {
            values: fixture.ai,
            bases: vec![entry(Some(2), Some(3)), entry(None, None)],
        })
    );
    let params: Vec<&[MapParam]> = (file.scripts[0].actions.iter())
        .map(|call| call.params.as_slice())
        .collect();
    let convoy = MapParam::Team(TeamPlace { team: 0 });
    let center = MapParam::Waypoint(WaypointPlace { waypoint: 0 });
    let tank = MapParam::Type(TypeName {
        unit_type: declared("americatankcrusader"),
    });
    let nowhere = MapParam::Lost(LostName {
        lost: "Nowhere".to_owned(),
    });
    assert_eq!(
        params,
        [
            &[tank, convoy.clone(), center.clone()][..],
            &[nowhere, convoy, center],
            &[MapParam::Team(TeamPlace { team: 1 })],
        ]
    );
}

#[test]
fn a_map_whose_waypoints_or_objects_the_engine_cannot_hold_is_refused() {
    let fixture = MapFixture::new();
    let mut file = ZeroHourMap::read(&map(8)).unwrap();
    let import = |file: &ZeroHourMap| {
        fixture
            .import(file, &mut ImportNames::default(), 3)
            .map(drop)
    };
    let waypoint = 2;
    let mut twice = file.clone();
    twice.objects.push(file.objects[waypoint].clone());
    assert_eq!(import(&twice), Err(MapError::WaypointTwice(3)));
    let mut numbered = file.clone();
    numbered.objects[waypoint].waypoint.as_mut().unwrap().name = b"12.5".to_vec();
    assert_eq!(
        import(&numbered),
        Err(MapError::NumberText("12.5".to_owned()))
    );
    let mut negative = file.clone();
    negative.objects[waypoint].waypoint.as_mut().unwrap().id = -1;
    assert_eq!(import(&negative), Err(MapError::WaypointId(-1)));
    // A waypoint reads no angle and no height, so neither an infinite angle nor an infinite
    // height refuses it; its ground point past the world's bound does.
    let mut turned = file.clone();
    turned.objects[waypoint].angle = f32::INFINITY;
    turned.objects[waypoint].position[2] = f32::INFINITY;
    assert_eq!(import(&turned), Ok(()));
    turned.objects[waypoint].position[1] = f32::INFINITY;
    assert_eq!(import(&turned), Err(MapError::Placement(waypoint)));
    file.objects[1].position[0] = f32::INFINITY;
    assert_eq!(import(&file), Err(MapError::Placement(1)));
    file.objects[1].position[0] = 0.0;
    file.objects[1].angle = f32::INFINITY;
    assert_eq!(import(&file), Err(MapError::Placement(1)));
}

#[test]
fn a_maps_starts_are_shares_of_its_play_area_from_its_north_west() {
    let heights = |boundary: Option<[i32; 2]>| MapHeights {
        width: 0,
        depth: 0,
        border: 0,
        boundaries: boundary.into_iter().collect(),
        samples: Vec::new(),
    };
    let point = |x: i32, z: i32| Some([Num::int(x.into()), Num::int(z.into())]);
    // A play area of 2 × 1 cells is 20 wide and 10 deep, its north at the engine's z −10: a
    // start 5 in on its north edge, one at its middle 2 from its south, and one past its
    // south-east corner, on it.
    let starts = vec![point(5, -10), point(10, -2), point(30, 5)];
    let of =
        |boundary, starts: &[Option<[Num; 2]>]| MapStarts::of(&heights(boundary), starts.to_vec());
    let size = [2, 1].map(|edge| NonZeroU32::new(edge).unwrap());
    let shares = vec![[0.25, 0.0], [0.5, 0.8], [1.0, 1.0]];
    let made = MapStarts {
        size,
        starts: shares,
    };
    assert_eq!(of(Some([2, 1]), &starts), Some(made));
    // None of no start, of a start its bounds drop, and of no play area.
    assert_eq!(of(Some([2, 1]), &[]), None);
    assert_eq!(of(Some([2, 1]), &[starts[0], None]), None);
    assert_eq!(of(None, &starts), None);
    assert_eq!(of(Some([0, 1]), &starts), None);
}
