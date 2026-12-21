use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::f32::consts::PI;
use std::num::{NonZeroU8, NonZeroU32};
use std::path::Path;

use campfire_airfields::Airfields;
use campfire_client_files::{
    ActionLook, AttackMark, BeaconPulse, ButtonLook, ButtonProgress, CameraFile, ClientFile,
    ClientModel, ClientObjects, ClientUnit, ClientUnits, ClientUnitsFields, ColorsFile,
    EffectsFields, EffectsFile, EndFile, FogFile, FogLevel, HitMark, HudFile, IdleWorkers, Key,
    KeysFile, LayoutFile, MapColors, MapConditions, MapLights, MapPreview, MapSky, MapWeather,
    MarkTint, Minimap, ModelScale, ModelTop, ObjectLook, PanelGrid, PanelIcon, PanelPlaces,
    PerkPage, PerkPlace, PerksFile, PickingFile, PixelRadius, PlaceOrder, PowerBar, PowerFills,
    PromotionMark, RadarMark, RadarShown, RadarSpin, RidePhysics, SelectingFile, SelectionFlash,
    ShellFile, ShownBars, SizedDecal, SoundFile, SoundWhen, SpeedScale, TagIcon, TagMark,
    TerrainFile, TrackMarks, TreadDust, WreckGround,
};
use campfire_codec::Toml;
use campfire_common::{DeclaredName, MapName};
use campfire_math::{Distance, Num};
use campfire_package::{MapFile, ModeFile, UnitsFile};
use campfire_package_disk::{PackageWriter, WrittenPackage};
use campfire_package_format::PackageFiles;
use campfire_units::HeightGrid;
use campfire_values::{FilterTag, PackagePath, Speed, TagFilterData, TextId};

use crate::zero_hour::archive_path::ArchivePath;
use crate::zero_hour::client::camera_import;
use crate::zero_hour::client::cue_import::CueImport;
use crate::zero_hour::client::effects_import::{ActionSources, EffectSources, EffectsImport};
use crate::zero_hour::client::press_import;
use crate::zero_hour::client::sound_import::{
    AnnouncedTags, AnnouncerSources, SoundImport, UnitSoundSources,
};
use crate::zero_hour::error::{NameClash, NameError, NameSpace, ZeroHourError};
use crate::zero_hour::format::game_float;
use crate::zero_hour::format::game_frames;
use crate::zero_hour::format::ini::game_data_ini::IniSelectionFlash;
use crate::zero_hour::format::ini::object_ini::draw_module::DrawModule;
use crate::zero_hour::format::ini::object_ini::ini_beacon_pulse::IniBeaconPulse;
use crate::zero_hour::format::ini::object_ini::ini_damage_fx::IniDamageFx;
use crate::zero_hour::format::ini::object_ini::ini_object::{IniObject, RadarPriority};
use crate::zero_hour::format::ini::object_ini::object_kinds::ObjectKind;
use crate::zero_hour::format::ini::radius_cursor_type::RadiusCursorType;
use crate::zero_hour::format::ini::special_power_ini::Superweapon;
use crate::zero_hour::format::ini::weather_ini::WeatherIni;
use crate::zero_hour::format::map::map_file::ZeroHourMap;
use crate::zero_hour::install::Install;
use crate::zero_hour::install::art_paths::ArtPaths;
use crate::zero_hour::install::game_path;
use crate::zero_hour::looks::chassis_import::ChassisImport;
use crate::zero_hour::looks::converted_models::{ConvertedFile, ConvertedModels};
use crate::zero_hour::looks::look_flags::LookFlags;
use crate::zero_hour::looks::looks_import::{ImportedLooks, LooksImport};
use crate::zero_hour::looks::model_assets::ModelAssets;
use crate::zero_hour::looks::model_converter::ConvertedFiles;
use crate::zero_hour::looks::model_import::laid_model::LaidModel;
use crate::zero_hour::looks::own_look::OwnLook;
use crate::zero_hour::looks::wreck_import::WreckSources;
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::effect_drop_cause::EffectDropCause;
use crate::zero_hour::loss::image_miss::ImageMiss;
use crate::zero_hour::loss::import_loss::ImportLoss;
use crate::zero_hour::loss::loss_log::LossLog;
use crate::zero_hour::loss::map_script_drop_cause::MapScriptDropCause;
use crate::zero_hour::loss::panel_drop_cause::PanelDropCause;
use crate::zero_hour::map::bridge_models::BridgeModels;
use crate::zero_hour::map::flag_modifier::FlagModifier;
use crate::zero_hour::map::map_bridge_counts::MapBridgeCounts;
use crate::zero_hour::map::map_import::{MapImport, MapSources};
use crate::zero_hour::map::map_roads::MapRoads;
use crate::zero_hour::map::map_scripts::script_cues::ScriptCues;
use crate::zero_hour::map::map_scripts::{MapScripts, MapScriptsFile};
use crate::zero_hour::map::road_pieces::RoadPieces;
use crate::zero_hour::map::solo_modifier::SoloModifier;
use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::modifiers::mode_modifiers::ModifierSource;
use crate::zero_hour::rules::game_time;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::rules::type_name::TypeName;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::stages::beacon_import::BeaconImport;
use crate::zero_hour::stages::caption_look;
use crate::zero_hour::stages::chat_import::ChatImport;
use crate::zero_hour::stages::color_choice::ColorChoice;
use crate::zero_hour::stages::combat_import::CombatImport;
use crate::zero_hour::stages::combat_import::ejection::Ejection;
use crate::zero_hour::stages::combat_import::weapon_end::WeaponEnd;
use crate::zero_hour::stages::contain_import::{ContainImport, ContainSources};
use crate::zero_hour::stages::control_bar_import::{BarSources, ControlBarImport};
use crate::zero_hour::stages::crate_import::CrateImport;
use crate::zero_hour::stages::decoy_import::DecoyImport;
use crate::zero_hour::stages::diplomacy_import::DiplomacyImport;
use crate::zero_hour::stages::drone_import::DroneImport;
use crate::zero_hour::stages::end_import::EndImport;
use crate::zero_hour::stages::energy_import::EnergyImport;
use crate::zero_hour::stages::heal_import::HealImport;
use crate::zero_hour::stages::horde_import::HordeImport;
use crate::zero_hour::stages::layout_import::LayoutImport;
use crate::zero_hour::stages::limit_import::LimitImport;
use crate::zero_hour::stages::panel_import::{DISABLED_ANIMATION, FoundImage, PanelImport};
use crate::zero_hour::stages::production_cx::ProductionCx;
use crate::zero_hour::stages::production_import::ProductionImport;
use crate::zero_hour::stages::production_import::script_button::ScriptButton;
use crate::zero_hour::stages::propaganda_import::PropagandaImport;
use crate::zero_hour::stages::science_import::{ScienceImport, ScienceSources};
use crate::zero_hour::stages::shell_import::options_import::OptionsSources;
use crate::zero_hour::stages::shell_import::setup_import::SetupSources;
use crate::zero_hour::stages::shell_import::{ShellImport, ShellSources};
use crate::zero_hour::stages::shortcut_import::ShortcutImport;
use crate::zero_hour::stages::skirmish_ai_file::{AiValues, SkirmishAiFile, SkirmishAiSources};
use crate::zero_hour::stages::skirmish_start::{FactionStart, SkirmishStart};
use crate::zero_hour::stages::stealth_import::StealthImport;
use crate::zero_hour::stages::upgrade_import::{UpgradeImport, UpgradeSources};
use crate::zero_hour::stages::veterancy_import::VeterancyImport;
use crate::zero_hour::types::import_names::ImportNames;
use crate::zero_hour::types::import_team::SLOTS;
use crate::zero_hour::types::stores::Stores;
use crate::zero_hour::types::text_pattern::TextPattern;
use crate::zero_hour::types::unit_types::{ImportedTypes, WrittenUnits};
use crate::zero_hour::write::game_write::texture_write::TextureWrite;
use crate::zero_hour::write::rules_package;
use crate::zero_hour::write::rules_package::ModeImport;

/// The player template of the neutral player, whose color the neutral team takes.
const CIVILIAN: &str = "FactionCivilian";

/// The radar color table's colors of `RADAR_EVENT_UNDER_ATTACK`, red to light red.
const RED: [[u8; 4]; 2] = [[255, 0, 0, 255], [255, 128, 128, 255]];

/// The radar color table's colors of `RADAR_EVENT_INFORMATION` and `RADAR_EVENT_BEACON_PULSE`,
/// yellow to light yellow.
const YELLOW: [[u8; 4]; 2] = [[255, 255, 0, 255], [255, 255, 128, 255]];

/// One write of an install's package, stage by stage, each stage's data dropped as it ends: the
/// install and its rules, where its art lies, and the package's writer.
#[derive(Debug)]
pub(crate) struct GameWrite<'r> {
    install: &'r Install,
    game: &'r ZeroHourRules,
    art: ArtPaths<'r>,
    writer: PackageWriter,
    textures: TextureWrite<'r>,
}

/// What a write of the install's package gives: the package as written, each map, by name, the
/// road pieces each map draws, the bridges each lays, and what it does not hold of the install.
#[derive(Debug)]
pub(crate) struct GameWritten {
    pub(crate) package: WrittenPackage,
    pub(crate) maps: Vec<MapName>,
    pub(crate) roads: BTreeMap<MapName, RoadPieces>,
    pub(crate) bridges: BTreeMap<MapName, MapBridgeCounts>,
    pub(crate) losses: Vec<ImportLoss>,
}

/// What the panels' write gives: the panel, whose atlases the layouts' images join, and the HUD,
/// whose control bar the layouts' write gives.
#[derive(Debug)]
struct Panels {
    panel: PanelImport,
    hud: HudFile,
    shortcuts: ShortcutImport,
}

/// What the panels' write reads of the stages before it: the production's panel, and the mode's
/// beacons, none of a mode of none.
#[derive(Debug, Clone, Copy)]
struct ImportedPanels<'i> {
    production: &'i ProductionImport,
    beacons: Option<&'i BeaconImport>,
}

/// The units' looks and the types' first names, the models and the animations they draw,
/// converted, and the assets they were read of.
#[derive(Debug)]
struct Looked<'r> {
    looks: ImportedLooks,
    names: ImportNames<'r>,
    converted: ConvertedModels,
    assets: ModelAssets<'r>,
}

/// The maps the import wrote, by name, the road pieces each draws, the bridges each lays, the
/// files of the textures its bridges and its previews draw, the text of each skirmish map's
/// name, by its id, and the scripts of each map that runs some, whose data file waits for the
/// cues they name.
#[derive(Debug)]
struct WrittenMaps {
    maps: Vec<MapName>,
    scripts: BTreeMap<MapName, MapScriptsFile<ScriptCues>>,
    roads: BTreeMap<MapName, RoadPieces>,
    bridges: BTreeMap<MapName, MapBridgeCounts>,
    textures: BTreeSet<ArchivePath>,
    texts: BTreeMap<String, TextPattern>,
    /// The modifiers of the upgrades the maps' objects are given.
    granted: BTreeSet<DeclaredName>,
}

/// What the effects and the sounds read beside the looks: the weapons combat converted, the powers
/// production converted, the closed unit types, the skirmish's factions, and the maps' scripts,
/// whose sounds they convert.
#[derive(Debug, Clone, Copy)]
struct LookSources<'a> {
    combat: &'a CombatImport,
    production: &'a ProductionImport,
    types: &'a ImportedTypes,
    start: &'a SkirmishStart,
    maps: &'a BTreeMap<MapName, MapScriptsFile<ScriptCues>>,
}

/// What the import's effects give past their file, which it wrote: the textures they draw, the
/// looks of the actions, and what the package made of the cues of the maps' scripts.
#[derive(Debug)]
struct WrittenEffects {
    textures: BTreeSet<ArchivePath>,
    actions: BTreeMap<DeclaredName, ActionLook>,
    cues: CueImport,
}

impl<'r> GameWrite<'r> {
    /// A write of `install`'s package of its rules `game` into the new directory `dir`.
    pub(crate) fn new(
        install: &'r Install,
        game: &'r ZeroHourRules,
        dir: &Path,
    ) -> Result<Self, ZeroHourError> {
        Ok(Self {
            install,
            game,
            art: ArtPaths::new(install),
            writer: PackageWriter::create(dir)?,
            textures: TextureWrite::new(install, ArtPaths::new(install)),
        })
    }

    /// Writes the package: each map the game lists becomes `map/<name>/` and
    /// `client/maps/<name>/`, its name its directory's, and every template its objects name a
    /// unit type of `data/units.toml`; each texture becomes a KTX2 file of `client/textures/`, at
    /// its path in the archives.
    pub(crate) fn write(mut self) -> Result<GameWritten, ZeroHourError> {
        let game = self.game;
        // What every stage writes beside its own result, each loss where it happens, so the
        // losses are in the order of the work (09-zero-hour.md, The stages give a type's
        // sections to one store).
        let mut stores = Stores::default();
        let colors = ColorChoice::of(&game.multiplayer)?;
        self.write_settings(&colors)?;
        let Looked {
            mut looks,
            mut names,
            converted,
            assets,
        } = self.look_units(&mut stores)?;
        let maps = self.write_maps(&mut names, &mut looks.objects, assets, &mut stores.losses)?;
        let start = SkirmishStart::of(game, &mut names)?;
        let beacons = BeaconImport::of(game, &mut names, &mut stores.losses)?;
        start.declare(&mut stores.modifiers)?;
        MapScripts::declare(&mut stores.modifiers, &game.names)?;
        FlagModifier::declare(&mut stores.modifiers, &game.names)?;
        MapImport::declare(&mut stores.modifiers, &game.names)?;
        OwnLook::declare(&mut stores.modifiers, &game.names)?;
        SoloModifier::declare(&mut stores.modifiers, &game.game_data.solo, &game.names)?;
        let money = game.multiplayer.money()?;
        let mut names = names.into_production();
        let cx = ProductionCx {
            rules: game,
            names: &mut names,
            stores: &mut stores,
        };
        let added: BTreeSet<ScriptButton> = (maps.scripts.values())
            .flat_map(|file| &file.cues.buttons)
            .filter(|button| button.place.is_some())
            .cloned()
            .collect();
        let production = ProductionImport::of(cx, &added)?;
        let crates = CrateImport::plan(game, &mut names, &mut stores.losses)?;
        WeaponEnd::plan(game, &mut names)?;
        Ejection::plan(game, &mut names)?;
        UpgradeImport::plan(game, &mut names)?;
        DroneImport::plan(game, &mut names)?;
        let imported = ImportedPanels {
            production: &production,
            beacons: beacons.as_ref(),
        };
        let mut panels = self.write_panels(imported, &mut looks.units, &mut stores.losses)?;
        for (producer, door) in &production.doors {
            if let Some(look) = looks.units.get_mut(producer.declared()) {
                look.door = Some(door.clone());
            }
        }
        self.write_keys(&panels.panel)?;
        let mut names = names.into_projectiles();
        let combat = CombatImport::of(game, &mut names, &mut stores, &production.detonations())?;
        DecoyImport::convert(game, &mut names, &mut stores)?;
        let veterancy = VeterancyImport::of(game, &names, &mut stores)?;
        let sources = UpgradeSources {
            rules: game,
            production: &production,
            combat: &combat,
            veterancy: &veterancy,
        };
        let upgrades = UpgradeImport::convert(sources, &names, &mut stores)?;
        // An upgrade a map's object is given is its modifier, as every upgrade a research gives
        // or a module reads (campaign.md, A map's object holds the upgrades it is given).
        for granted in &maps.granted {
            let nothing = ImportedModifier::default();
            (stores.modifiers).insert(ModifierSource::Upgrade, granted.clone(), nothing)?;
        }
        PropagandaImport::convert(game, &names, &mut stores)?;
        HordeImport::convert(game, &names, &mut stores)?;
        let heals = HealImport::convert(game, &names, &mut stores)?;
        let drones = DroneImport::convert(game, &names, &mut stores)?;
        StealthImport::convert(&game.names, &names, &mut stores);
        (production.plans).members(&names, &game.names, &mut stores.additions);
        let energy = EnergyImport::of(game, &names, &mut stores)?;
        let limits = LimitImport::of(&names, &mut stores)?;
        let sources = ShellSources {
            setup: SetupSources {
                start: &start,
                colors: &colors,
                money: &money,
                limits: &limits,
            },
            options: OptionsSources {
                audio: &game.audio.settings,
                game_data: &game.game_data,
            },
            campaigns: &game.campaigns,
            maps: &maps.maps,
        };
        let layout_texts = self.write_layouts(sources, &mut panels, &mut stores.losses)?;
        let Panels { panel, .. } = panels;
        let crates = crates.convert(game, &names, &veterancy, &mut stores)?;
        let sources = ScienceSources {
            rules: game,
            production: &production,
            veterancy: &veterancy,
            crates: &crates,
            upgraded: &upgrades.sciences,
        };
        let sciences = ScienceImport::of(sources, &mut stores)?;
        let sources = ContainSources {
            rules: game,
            names: &names,
            hackers: &production.supply.hackers,
        };
        let contains = ContainImport::of(sources, &mut stores)?;
        // Every unit type is made: the maps', the start's, the command sets' and the projectiles
        // their weapons fire. The stages after read their closed set.
        let types = names.close();
        combat.barrels(&mut stores.additions);
        let skirmish = SkirmishAiSources {
            rules: game,
            start: &start,
            types: &types,
            sciences: &sciences,
            production: &production,
        };
        let skirmish = SkirmishAiFile::convert(skirmish, &mut stores.losses)?;
        self.writer
            .write(SkirmishAiFile::path(), Toml::write(&skirmish).as_bytes())?;
        let sources = LookSources {
            combat: &combat,
            production: &production,
            types: &types,
            start: &start,
            maps: &maps.scripts,
        };
        let mut effects = self.write_effects(sources, &mut looks, &mut stores)?;
        // Each map's scripts, their cues as the package names them.
        for (map, file) in maps.scripts {
            let file = effects.cues.name(
                file,
                |button| production.script_button(game, button),
                |science| sciences.perk(science),
                |press| production.script_press(game, press),
            );
            self.writer
                .write(MapFile::data_path(&map), Toml::write(&file).as_bytes())?;
        }
        for (action, button) in panel.actions {
            if button == ButtonLook::default() {
                continue;
            }
            let look = effects.actions.entry(action).or_default();
            look.icon = button.icon;
            look.key = button.key;
            look.description = button.description;
        }
        for (action, cursor) in panel.cursors {
            effects.actions.entry(action).or_default().cursor = Some(cursor);
        }
        let units = ClientUnits::new(ClientUnitsFields {
            units: looks.units,
            conditions: looks.conditions,
            objects: looks.objects,
            actions: effects.actions,
        })?;
        self.writer.write(ClientUnits::path(), &units.encode())?;
        let model_textures = self.write_models(&units, converted, &mut stores.losses)?;
        drop(units);
        let drawn = model_textures
            .into_iter()
            .chain(maps.textures)
            .chain(self.textures.terrain().cloned())
            .chain(effects.textures)
            .chain(panel.textures);
        let files = TextureWrite::files(drawn)?;
        self.textures.write_rest(&mut self.writer, files)?;
        let retaliation = rules_package::retaliation(game.ai.human, &game.names)?;
        let guard = rules_package::guard(game.ai.human)?;
        let priority = rules_package::priority(game.ai.priority_step)?;
        let type_modifiers =
            types.modifiers(&game.names, &mut stores.modifiers, &mut stores.additions)?;
        let mode = ModeImport {
            start: &start,
            colors: &colors,
            additions: &stores.additions,
            production: &production,
            combat: &combat,
            veterancy: &veterancy,
            sciences: &sciences,
            contains: &contains,
            start_money: &money,
            retaliation: retaliation.as_ref(),
            guard: &guard,
            priority: priority.as_ref(),
            beacons: beacons.as_ref().map(|beacons| &beacons.patch),
            heals: &heals,
            modifiers: &stores.modifiers,
            energy: &energy,
            limits: &limits,
            crates: &crates,
            crush: &types.crush(),
            upgrades: &upgrades,
            drones: &drones,
            cues: &effects.cues,
        };
        let units = types.units_file(&stores.additions, &type_modifiers, &game.names);
        self.write_mode(
            mode,
            &units,
            &[
                &production.texts,
                &panel.texts,
                &layout_texts,
                &maps.texts,
                &effects.cues.texts,
            ],
        )?;
        let package = self.writer.finish()?;
        Ok(GameWritten {
            package,
            maps: maps.maps,
            roads: maps.roads,
            bridges: maps.bridges,
            losses: stores.losses.finish(),
        })
    }

    /// Writes the camera, the picking and the selection's sets, the players' colors and the fog,
    /// which the game's data gives whatever the units.
    fn write_settings(&mut self, colors: &ColorChoice) -> Result<(), ZeroHourError> {
        let game = self.game;
        let camera = camera_import::camera_file(&game.game_data).ok_or(ZeroHourError::Camera)?;
        self.writer.write(CameraFile::path(), &camera.encode())?;
        // Units before structures, each widened to a radius of at least 10 pixels, where the game
        // picks the nearest triangle alone (09-zero-hour.md, Zero Hour's units come before its
        // structures).
        let picking = PickingFile {
            tiers: vec![game.names.no_structures.clone()],
            least_radius_px: PixelRadius::new(10.0).expect("a radius at least 0"),
        };
        self.writer.write(PickingFile::path(), &picking.encode())?;
        let selecting = Self::selecting(&game.names);
        self.writer
            .write(SelectingFile::path(), &selecting.encode())?;
        // The teams' colors, each team's by its index, the slots' of the multiplayer colors in
        // turn, then the neutral team's of the civilians' template, as the game colors the neutral
        // player by `FactionCivilian`'s `PreferredColor`, white when it gives none; and each
        // player's, of its pick of the mode's colors (12-client.md, Match colors in the one
        // material).
        let players = game.multiplayer.colors().iter().map(|color| color.rgb);
        let civilian = game
            .templates
            .named(CIVILIAN)
            .and_then(|civilian| civilian.color);
        let slots = players.cycle().take(usize::from(SLOTS));
        let teams = slots.chain([civilian.unwrap_or([u8::MAX; 3])]);
        let colors = ColorsFile::new(teams.collect(), Some(colors.players()))?;
        self.writer.write(ColorsFile::path(), &colors.encode())?;
        // The fog of the game's shroud levels (12-client.md, The fog is the one material's).
        let game_data = &game.game_data;
        let fog = FogFile::new(
            game_data.shroud_levels.map(FogLevel),
            game_data.shroud_color,
        )?;
        self.writer.write(FogFile::path(), &fog.encode())?;
        Ok(())
    }

    /// The units' looks, the models they draw, converted, their wrecks and chassis, and the names
    /// of the types the looks take, each type's bones given it in `stores`; the variations, the
    /// models, the animations, the states, the bones, the wrecks and the chassis it drops join
    /// its losses.
    fn look_units(&self, stores: &mut Stores) -> Result<Looked<'r>, ZeroHourError> {
        let game = self.game;
        for variation in game.variations.dropped() {
            stores.losses.drop(variation.clone());
        }
        let mut models = LooksImport::new(ModelAssets::new(self.install), stores);
        let mut names = ImportNames::default();
        let flags = LookFlags::of(&game.game_data, &game.names, &game.objects)?;
        let mut looks = models.units(game, &mut names, &flags)?;
        let sources = WreckSources {
            objects: &game.objects,
            names: &game.names,
            lists: &game.creation_lists,
            locomotors: &game.locomotors,
            gravity: game.game_data.gravity,
        };
        models.name_wrecks(sources, &mut looks.units)?;
        let ConvertedFiles { converted, assets } = models.converted();
        ChassisImport::name(game, &mut looks.units, &mut stores.losses)?;
        Ok(Looked {
            looks,
            names,
            converted,
            assets,
        })
    }

    /// Writes each map of the install, of the object looks `objects`, the templates its objects
    /// name joining `names`, and the models of its drawn bridges of `assets`, which a look
    /// of `objects` of its own draws, `bridges_<n>` of the map's place `n` among the install's
    /// (09-zero-hour.md, A drawn bridge is a map's deck and a map's model); the cells, the
    /// waypoints, the roads and the drawn bridges each drops join `losses`.
    fn write_maps(
        &mut self,
        names: &mut ImportNames<'r>,
        objects: &mut BTreeMap<DeclaredName, ObjectLook>,
        mut assets: ModelAssets<'r>,
        losses: &mut LossLog,
    ) -> Result<WrittenMaps, ZeroHourError> {
        let game = self.game;
        let mut written = WrittenMaps {
            maps: Vec::new(),
            scripts: BTreeMap::new(),
            roads: BTreeMap::new(),
            bridges: BTreeMap::new(),
            textures: BTreeSet::new(),
            texts: BTreeMap::new(),
            granted: BTreeSet::new(),
        };
        let mut paths = BTreeMap::<MapName, ArchivePath>::new();
        let mut bridge_models = BridgeModels::default();
        let ai = AiValues::of(&game.ai.skirmish, &game.ai.human)?;
        for (place, map) in self.install.maps().into_iter().enumerate() {
            let name = ImportName::of(map.dir.as_bytes()).map()?;
            if let Some(first) = paths.insert(name.clone(), map.path.clone()) {
                return Err(ZeroHourError::MapNameClash {
                    first,
                    second: map.path,
                });
            }
            let bytes = self.install.read(&map.path)?;
            let in_map = |error| ZeroHourError::Map {
                path: map.path.clone(),
                error,
            };
            let file = ZeroHourMap::read(&bytes).map_err(|error| in_map(error.into()))?;
            let textures = file
                .terrain
                .fields()
                .classes
                .iter()
                .map(|class| {
                    self.textures
                        .of_class(&mut self.writer, class, &game.terrain)
                })
                .collect::<Result<Vec<_>, _>>()?;
            let map_roads = MapRoads::of(&file.objects, &game.roads);
            let road_textures = map_roads
                .types()
                .iter()
                .map(|&road| {
                    self.textures
                        .of_road(&mut self.writer, &game.roads[road].texture)
                })
                .collect::<Result<Vec<_>, _>>()?;
            bridge_models.load(&file.objects, &game.roads, &mut assets)?;
            // The map's water over the game's (`GameLogic::startNewGame` reads its `map.ini`
            // with overrides), its texture as the game finds it.
            let ini = map.ini();
            let (water, weather) = if self.install.contains(&ini) {
                let bytes = self.install.read(&ini)?;
                let in_ini = |error| ZeroHourError::Ini {
                    path: ini.clone(),
                    error,
                };
                let water = game.water.transparency.of_map(&bytes).map_err(in_ini)?;
                (water, game.weather.of_map(&bytes).map_err(in_ini)?)
            } else {
                (game.water.transparency.clone(), game.weather.clone())
            };
            let water_texture = if file.water.is_empty() {
                None
            } else if let Some(path) = self.art.texture(&water.texture) {
                let texture = game_path::texture(&path)?;
                written.textures.insert(path);
                Some(texture)
            } else {
                losses.drop(ImportLoss::Texture(water.texture.clone()));
                None
            };
            let bridge_look = DeclaredName::new(&format!("bridges_{place}"))
                .expect("`bridges_` and digits are a name");
            let sources = MapSources {
                rules: game,
                names,
                object_looks: objects,
                bridge_models: &bridge_models,
                bridge_look: &bridge_look,
                lights: game.game_data.global_lights(),
                game: game.game_data.terrain,
                textures: &textures,
                roads: &map_roads,
                road_textures: &road_textures,
                water: &water,
                water_texture,
                ai: &ai,
            };
            let imported = MapImport::new(&file, sources).map_err(in_map)?;
            self.writer
                .write(MapFile::path(&name), imported.map.as_bytes())?;
            self.writer
                .write(HeightGrid::path(&name), &imported.heights)?;
            self.writer
                .write(TerrainFile::path(&name), &imported.terrain)?;
            self.writer
                .write(MapConditions::path(&name), &imported.conditions)?;
            self.writer
                .write(MapLights::path(&name), &imported.lights)?;
            if let Some(colors) = &imported.colors {
                self.writer.write(MapColors::path(&name), colors)?;
            }
            if weather.snows {
                self.write_weather(&name, &weather, &mut written, losses)?;
            }
            self.writer
                .write(ClientObjects::path(&name), &imported.objects)?;
            let scripts = imported.scripts;
            if let Some(file) = scripts.file {
                if file.shows_sky() {
                    self.write_sky(&name, &water.sky, losses)?;
                }
                written.scripts.insert(name.clone(), file);
            }
            let parts = [
                (&scripts.not_run, MapScriptDropCause::NotRun),
                (&scripts.no_unit, MapScriptDropCause::NoUnit),
                (&scripts.no_type, MapScriptDropCause::NoType),
                (&scripts.unnamed, MapScriptDropCause::Unnamed),
                (&scripts.delivers, MapScriptDropCause::Delivers),
            ];
            for (parts, cause) in parts {
                for part in parts {
                    losses.drop(Dropped::of(&format!("{name}: {part}"), cause));
                }
            }
            if let Some(starts) = imported.starts {
                let id = format!("map-{name}");
                let shown = (file.name.as_deref()).and_then(|label| game.strings.get(label));
                let text = shown.unwrap_or(&map.dir).to_owned();
                written.texts.insert(id.clone(), text.into());
                let picture = map.picture();
                let picture = self.install.contains(&picture).then_some(picture);
                let drawn = (picture.as_ref()).map(game_path::texture).transpose()?;
                let id = TextId::new(&id).expect("`map-` and a map's name are a text's id");
                let preview = MapPreview::new(id, starts.size, drawn, starts.starts)
                    .expect("a skirmish map's starts are some, on its play area");
                self.writer
                    .write(MapPreview::path(&name), &preview.encode())?;
                written.textures.extend(picture);
            }
            if imported.untextured > 0 {
                losses.drop(ImportLoss::UntexturedCells {
                    map: name.clone(),
                    cells: imported.untextured,
                });
            }
            for waypoint in imported.dropped_waypoints {
                losses.drop(ImportLoss::Waypoint {
                    map: name.clone(),
                    waypoint,
                });
            }
            for area in imported.dropped_areas {
                losses.drop(ImportLoss::Area {
                    map: name.clone(),
                    area,
                });
            }
            written.granted.extend(imported.granted);
            for property in imported.lost_properties {
                losses.drop(ImportLoss::Placed {
                    map: name.clone(),
                    property,
                });
            }
            for label in imported.dropped_labels {
                losses.drop(ImportLoss::Label {
                    map: name.clone(),
                    label,
                });
            }
            for dropped in imported.dropped_roads {
                losses.drop(ImportLoss::Road {
                    map: name.clone(),
                    dropped,
                });
            }
            let bridges = imported.bridges;
            for dropped in bridges.dropped {
                losses.drop(ImportLoss::Bridge {
                    map: name.clone(),
                    dropped,
                });
            }
            if let Some(mesh) = bridges.laid {
                let path = game_path::package_path(format!("client/maps/{name}/bridges.glb"))?;
                let laid = LaidModel::of(bridge_look.as_str(), path.clone(), &mesh, self.art)
                    .map_err(|error| ZeroHourError::Model {
                        model: bridge_look.to_string(),
                        error,
                    })?;
                self.writer.write(path.clone(), &laid.glb.encode())?;
                written.textures.extend(laid.textures);
                for texture in laid.missing_textures {
                    losses.drop(ImportLoss::Texture(texture));
                }
                losses.drop(ImportLoss::UnitlessBridges {
                    map: name.clone(),
                    bridges: bridges.drawn,
                });
                let look = ObjectLook::new(vec![ClientModel {
                    model: path,
                    scale: ModelScale::ONE,
                    hide: Vec::new(),
                    top: laid.top.and_then(ModelTop::new),
                    upgrades: Vec::new(),
                    rounds: Vec::new(),
                    stock: Vec::new(),
                    bone: None,
                }]);
                if objects.insert(bridge_look.clone(), look).is_some() {
                    return Err(NameError::Clash(NameClash {
                        space: NameSpace::UnitType,
                        first: bridge_look.to_string(),
                        second: format!("the drawn bridges of {name}"),
                    })
                    .into());
                }
            }
            written.bridges.insert(
                name.clone(),
                MapBridgeCounts {
                    decks: bridges.decks,
                    towers: bridges.towers,
                },
            );
            written.roads.insert(name.clone(), imported.road_pieces);
            written.maps.push(name);
        }
        Ok(written)
    }

    /// Writes the weather the map `map`'s snow `weather` falls as, its texture as the game finds
    /// it; a texture no archive holds, and a weather of numbers no weather holds, join `losses`
    /// and fall as none (12-client.md, Weather falls about the camera).
    fn write_weather(
        &mut self,
        map: &MapName,
        weather: &WeatherIni,
        written: &mut WrittenMaps,
        losses: &mut LossLog,
    ) -> Result<(), ZeroHourError> {
        let Some(path) = self.art.texture(&weather.texture) else {
            losses.drop(ImportLoss::Texture(weather.texture.clone()));
            return Ok(());
        };
        let Some(fall) = weather.fall(game_path::texture(&path)?) else {
            losses.drop(ImportLoss::Weather(map.clone()));
            return Ok(());
        };
        written.textures.insert(path);
        self.writer.write(MapWeather::path(map), &fall.encode())?;
        Ok(())
    }

    /// Writes the sky of the map `map`, of the pictures `names` names, as one cube, which the package
    /// holds once for the maps of one sky; a picture no archive holds, and pictures no cube holds,
    /// join `losses` and draw none (12-client.md, A map's sky is a cube of six pictures).
    fn write_sky(
        &mut self,
        map: &MapName,
        names: &[String; 5],
        losses: &mut LossLog,
    ) -> Result<(), ZeroHourError> {
        let paths = names.each_ref().map(|name| {
            let path = self.art.texture(name);
            if path.is_none() {
                losses.drop(ImportLoss::Texture(name.clone()));
            }
            path
        });
        let [Some(north), Some(east), Some(south), Some(west), Some(top)] = paths else {
            return Ok(());
        };
        let paths = [north, east, south, west, top];
        let Some(cube) = TextureWrite::new(self.install, self.art).sky(&paths)? else {
            losses.drop(ImportLoss::Sky(map.clone()));
            return Ok(());
        };
        let image = PackagePath::parse(&format!("client/maps/{map}/sky.ktx2"))
            .expect("a map's name names a directory");
        self.writer.write(image.clone(), &cube.ktx2())?;
        self.writer
            .write(MapSky::path(map), &MapSky { image }.encode())?;
        Ok(())
    }

    /// Writes the panel of `imported`'s production's buttons and its perks, gives each look of
    /// `looks` its buttons' places and its type's icon, and gives the HUD, with the marks of its
    /// beacons, which the layouts' write completes; a button, a perk and an icon it shows
    /// otherwise than whole join `losses`.
    fn write_panels(
        &mut self,
        imported: ImportedPanels<'_>,
        looks: &mut BTreeMap<DeclaredName, ClientUnit>,
        losses: &mut LossLog,
    ) -> Result<Panels, ZeroHourError> {
        let (game, art) = (self.game, self.art);
        let production = imported.production;
        // The panel's icons and keys, its grid, and the atlases its icons draw from
        // (12-client.md, A button's look is its action's).
        let mut panel = PanelImport::of(
            &production.panel,
            &game.images,
            |name| art.texture(name),
            losses,
        )?;
        // Each cursor's decal, of each type an action aims by and of a guard's, each once
        // (12-client.md, An aimed action shows its radius).
        let cursors = production.panel.cursors(&game.powers, losses);
        let mut decals = BTreeMap::new();
        let kinds = cursors.values().map(|cursor| cursor.kind);
        for kind in kinds.chain([RadiusCursorType::GuardArea]) {
            if let Entry::Vacant(vacant) = decals.entry(kind) {
                let decal = match game.in_game_ui.cursors.get(&kind) {
                    Some(decal) => {
                        panel.decal(decal, kind.block(), |name| art.texture(name), losses)?
                    }
                    None => None,
                };
                vacant.insert(decal);
            }
        }
        panel.cursors = (cursors.into_iter())
            .filter_map(|(action, cursor)| {
                let decal = decals.get(&cursor.kind)?.clone()?;
                let radius = cursor.radius;
                Some((action, SizedDecal { radius, decal }))
            })
            .collect();
        let guard_cursor = decals.remove(&RadiusCursorType::GuardArea).flatten();
        // The panel of perks: each faction's purchase sets, each at its places on the game's
        // grid of 5 columns of 3, down each column, its buttons' icons (12-client.md, The perk
        // panel by a choice).
        let mut pages = BTreeMap::new();
        for (faction, faces) in ScienceImport::pages(game)? {
            let mut held = Vec::with_capacity(faces.len());
            for page in faces {
                let mut places = Vec::with_capacity(page.len());
                for face in page {
                    let found = PanelImport::found(
                        &game.images,
                        |name| art.texture(name),
                        face.image.as_deref(),
                    );
                    let icon = panel.icon(found, face.perk.as_str(), losses)?;
                    places.push(PerkPlace {
                        place: face.place,
                        perk: face.perk,
                        icon,
                    });
                }
                held.push(PerkPage { places });
            }
            pages.insert(faction, held);
        }
        let perks = PerksFile {
            choice: FactionStart::choice(),
            grid: PanelGrid {
                columns: NonZeroU8::new(5).expect("5 columns"),
                rows: NonZeroU8::new(3).expect("3 rows"),
                order: PlaceOrder::Columns,
                commands: BTreeMap::new(),
            },
            pages,
        };
        self.writer.write(PerksFile::path(), &perks.encode())?;
        for (producer, places) in &production.panel.places {
            if let Some(look) = looks.get_mut(producer.declared()) {
                look.panel = PanelPlaces::try_from(places.clone())
                    .expect("a command set gives each place one button");
            }
        }
        for (producer, panels) in &production.panel.upgraded {
            if let Some(look) = looks.get_mut(producer.declared()) {
                look.panel_upgrades.clone_from(panels);
            }
        }
        // Each type's icon, its `ButtonImage`, which a button that stands for its unit shows, as
        // a container's exit shows its rider (12-client.md, The client orders entries by the
        // right click).
        for object in game.objects.objects() {
            let Some(image) = object.button_image() else {
                continue;
            };
            let name = TypeName::of(object)?;
            let Some(look) = looks.get_mut(name.declared()) else {
                continue;
            };
            let found = PanelImport::found(&game.images, |name| art.texture(name), Some(image));
            if let Some(icon) = panel.icon(found, &object.name, losses)? {
                look.icon = Some(icon);
            }
        }
        // The decal of each type's attack its power orders (12-client.md, A radius is a decal
        // on the ground).
        for object in game.objects.objects() {
            let Some(attack) = object.attack_decal(&game.creation_lists) else {
                continue;
            };
            let name = TypeName::of(object)?;
            let Some(look) = looks.get_mut(name.declared()) else {
                continue;
            };
            let texture = |name: &str| art.texture(name);
            let decal = panel.decal(&attack.decal, &object.name, texture, losses)?;
            let radius = game_float::to_num(attack.decal_radius)
                .ok()
                .and_then(Distance::new);
            let Some(radius) = radius else {
                losses.drop(Dropped::of(&object.name, EffectDropCause::Decal));
                continue;
            };
            look.attack_decal = decal.map(|decal| SizedDecal { radius, decal });
        }
        let found =
            |name: Option<&str>| PanelImport::found(&game.images, |name| art.texture(name), name);
        let disabled = game.animations.get(DISABLED_ANIMATION);
        let disabled = panel.looped_icon(DISABLED_ANIMATION, disabled, found, losses)?;
        let promotion = Self::promotion_mark(game, &mut panel, found, losses)?;
        // The game draws a bar only over a unit selected or under the cursor
        // (`Drawable::drawHealthBar`), and marks no hit (12-client.md, The mode chooses its
        // hit mark).
        // The radar the game draws by a `RadarUpgrade`'s tag, over its `RADAR_CELL_WIDTH` of 128,
        // darkened by `interpolateColorForHeight`'s 0.6, its objects of 2 × 2 texels
        // (12-client.md, A minimap by a radar tag).
        let hud = HudFile {
            bars: ShownBars::Selected,
            hit_mark: HitMark::Hidden,
            panel: panel.grid.clone(),
            progress: ButtonProgress::Clock(PanelImport::clock(&game.schemes, losses)),
            minimap: Minimap {
                radar: Some(game.names.radar.clone()),
                attack: Some(AttackMark {
                    mark: Self::radar_mark(RED, 4000, RadarSpin::Clockwise),
                    quiet_ms: 10_000,
                }),
                information: (imported.beacons)
                    .map(|_| Self::radar_mark(YELLOW, 4000, RadarSpin::Clockwise)),
                pulse: (imported.beacons)
                    .and_then(|beacons| beacons.pulse)
                    .map(Self::beacon_pulse),
                ..Minimap::default()
            },
            level_icons: panel.level_icons.clone(),
            power_bar: Self::power_bar(game, &panel.power_icons),
            tag_marks: vec![
                Self::flash_mark(MapScripts::FLASHES[0], MarkTint::Worn),
                Self::flash_mark(MapScripts::FLASHES[1], MarkTint::Color([Num::ONE; 3])),
                Self::disabled_mark(&game.names, disabled),
            ],
            selection_flash: Some(Self::selection_flash(
                game.game_data.selection_flash,
                losses,
            )),
            idle_workers: IdleWorkers::Counted,
            control_bar: None,
            messages: Some(ChatImport::messages(&game.in_game_ui)),
            captions: Some(caption_look::of(&game.in_game_ui, &game.language)),
            chat: None,
            diplomacy: None,
            promotion,
            guard_cursor,
        };
        let shortcuts = ShortcutImport::of(game, &production.panel.actions, losses)?;
        Ok(Panels {
            panel,
            hud,
            shortcuts,
        })
    }

    /// Writes the layouts of a match's end, of the shell, of the control bar with its shortcut
    /// bars, of the chat and of the diplomacy screen, and their files, their images among
    /// `panels`' panel's, the shell of `sources`, and `panels`' HUD with its control bar, its chat
    /// and its diplomacy screen, its sides `sources`' factions, and gives
    /// the text of each label they show, by its id; of a test's rules, which read no layout, it
    /// writes the HUD alone.
    fn write_layouts(
        &mut self,
        sources: ShellSources<'_>,
        panels: &mut Panels,
        losses: &mut LossLog,
    ) -> Result<BTreeMap<String, TextPattern>, ZeroHourError> {
        let Panels {
            panel,
            hud,
            shortcuts,
        } = panels;
        let (game, art) = (self.game, self.art);
        let start = sources.setup.start;
        let mut import = LayoutImport {
            images: &game.images,
            texture: |name: &str| art.texture(name),
            strings: &game.strings,
            panel,
            losses,
            texts: BTreeMap::new(),
        };
        if let Some(layouts) = &game.end_layouts {
            let end = EndImport::convert(layouts, game, &mut import)?;
            for (name, layout) in &end.layouts {
                self.writer
                    .write(LayoutFile::path(name), &layout.encode())?;
            }
            self.writer.write(EndFile::path(), &end.file.encode())?;
        }
        if let Some(layouts) = &game.shell_layouts {
            let shell = ShellImport::convert(layouts, sources, &mut import)?;
            for (name, layout) in &shell.layouts {
                self.writer
                    .write(LayoutFile::path(name), &layout.encode())?;
            }
            self.writer.write(ShellFile::path(), &shell.file.encode())?;
        }
        if let Some(layouts) = &game.control_bar {
            let sources = BarSources {
                layouts,
                schemes: &game.schemes,
                factions: &start.factions,
                shortcuts,
                money: &game.names.money,
            };
            let bar = ControlBarImport::convert(sources, &mut import)?;
            if let Some(bar) = bar {
                for (name, layout) in &bar.layouts {
                    self.writer
                        .write(LayoutFile::path(name), &layout.encode())?;
                }
                hud.control_bar = Some(bar.bar);
            }
        }
        if let Some(layout) = &game.chat_layout {
            let chat = ChatImport::convert(layout, &mut import)?;
            self.writer
                .write(LayoutFile::path(&chat.name), &chat.layout.encode())?;
            hud.chat = Some(chat.entry);
        }
        if let Some(layout) = &game.diplomacy_layout {
            let diplomacy = DiplomacyImport::convert(layout, start, &mut import)?;
            self.writer.write(
                LayoutFile::path(&diplomacy.name),
                &diplomacy.layout.encode(),
            )?;
            hud.diplomacy = Some(diplomacy.screen);
        }
        self.writer.write(HudFile::path(), &hud.encode())?;
        Ok(import.texts)
    }

    /// Writes the keys of the game's key map and its mouse, the engine's taking Shift where the
    /// map's chords or `panel`'s keys take theirs.
    fn write_keys(&mut self, panel: &PanelImport) -> Result<(), ZeroHourError> {
        let game = self.game;
        let actions = panel.actions.values();
        let buttons = actions.chain(panel.grid.commands.values());
        let keys: Vec<Key> = buttons.filter_map(|button| button.key).collect();
        let file = press_import::keys_file(&game.mouse, &game.command_map, &keys)?;
        self.writer.write(KeysFile::path(), &file.encode())?;
        Ok(())
    }

    /// The selection's sets of the game's kinds: the army, which select all takes, of no
    /// structure, dozer, harvester or unit select all passes over; the aircraft of those; the
    /// dozers; the heroes; and the bases, a command center, then any structure
    /// (09-zero-hour.md, The import tags what the keys select).
    fn selecting(names: &RulesNames) -> SelectingFile {
        let tags = |tags: &[(&DeclaredName, bool)]| {
            TagFilterData::new(tags.iter().map(|&(name, negated)| FilterTag {
                name: name.clone(),
                negated,
            }))
        };
        let passed_over = [
            (&names.structure, true),
            (&names.dozer, true),
            (&names.harvester, true),
            (&names.ignores_select_all, true),
        ];
        let aircraft = [&[(&names.aircraft, false)][..], &passed_over].concat();
        SelectingFile {
            army: Some(tags(&passed_over)),
            aircraft: Some(tags(&aircraft)),
            workers: Some(tags(&[(&names.dozer, false)])),
            heroes: Some(tags(&[(&names.hero, false)])),
            bases: vec![
                tags(&[(&names.command_center, false)]),
                tags(&[(&names.structure, false)]),
            ],
        }
    }

    /// The mark over a unit whose level rose, of `GameData.ini`'s level gain (12-client.md, A
    /// level's rise shows over its unit): its animation, as `found` finds its images, in a loop;
    /// shown for the whole frames `addWorldAnimation` keeps it, its seconds at 30 a second
    /// truncated, and faded over its last 30 (`FRAMES_BEFORE_EXPIRE_TO_FADE`); rising its rise a
    /// second; each of its pixels 1.3 of the screen's, as `updateAndDrawWorldAnimations` scales a
    /// frame by 1.3 over the view's zoom of 1. None of no animation or of no frame shown, as
    /// `addWorldAnimation` adds none; an animation it cannot draw, or a rise no number holds,
    /// written to `losses`.
    fn promotion_mark(
        game: &ZeroHourRules,
        panel: &mut PanelImport,
        found: impl Fn(Option<&str>) -> Result<FoundImage, ImageMiss>,
        losses: &mut LossLog,
    ) -> Result<Option<PromotionMark>, ZeroHourError> {
        /// The frames before its end over which a world animation fades.
        const FADE_FRAMES: u64 = 30;
        let gain = &game.game_data.level_gain;
        if gain.animation.is_empty() {
            return Ok(None);
        }
        let animation = game.animations.get(&gain.animation);
        let Some(icon) = panel.looped_icon(&gain.animation, animation, found, losses)? else {
            return Ok(None);
        };
        let frames = gain.seconds * game_frames::PER_SECOND;
        // The game adds the real frames to the frame now and keeps the whole of them.
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the game truncates its frames toward 0, and saturates none it counts"
        )]
        let frames = frames as u64;
        let show = u32::try_from(game_time::frames_ms(frames))
            .ok()
            .and_then(NonZeroU32::new);
        let Some(show_ms) = show else {
            return Ok(None);
        };
        let fade_ms = u32::try_from(game_time::frames_ms(FADE_FRAMES.min(frames)))
            .expect("30 frames' milliseconds fit u32");
        let Ok(rise) = game_float::to_num(gain.rise) else {
            losses.drop(Dropped::of(&gain.animation, PanelDropCause::Animation));
            return Ok(None);
        };
        let scale = Num::int(13) / 10;
        Ok(PromotionMark::new(icon, show_ms, fade_ms, rise, scale))
    }

    /// The mark of a disabled unit, as `Drawable` tints one by `DARK_GRAY_DISABLED_COLOR`, −0.5 on
    /// each channel, faded over its tint envelope's 30 frames, 1 s, pauses the animations of its
    /// draws that need power, and draws `icon` over its bars (12-client.md, A tag marks its
    /// unit; 09-zero-hour.md, A disabled unit shows its lightning).
    fn disabled_mark(names: &RulesNames, icon: Option<TagIcon>) -> TagMark {
        let dark = -Num::HALF;
        TagMark {
            tag: names.disabled.clone(),
            tint: MarkTint::Color([dark; 3]),
            fade_ms: 1000,
            blink_ms: None,
            stills: true,
            icon,
        }
    }

    /// The flash of a selected unit: its house's color, `MarkTint::Worn`, which loses the game's
    /// saturation, or white saturated as `Drawable::saturateRGB` saturates it, each channel times
    /// the factor less half of it; faded out over a tint envelope's 4 frames, as
    /// `flashAsSelected` plays it with no attack and 4 frames of decay.
    fn selection_flash(flash: IniSelectionFlash, losses: &mut LossLog) -> SelectionFlash {
        let tint = if flash.house_color {
            losses.drop(ImportLoss::HouseFlash);
            MarkTint::Worn
        } else {
            let white = flash.saturation - flash.saturation / 2.0;
            let white = game_float::to_num(white).expect("a factor from 0 to 4 is a number");
            MarkTint::Color([white; 3])
        };
        let fade_ms = u32::try_from(game_time::frames_ms(4)).expect("4 frames' milliseconds");
        SelectionFlash { tint, fade_ms }
    }

    /// The mark of a unit a script flashes, of the tag `tag`, in `tint`: whole each 15 frames,
    /// `DRAWABLE_FRAMES_PER_FLASH`, and faded out over a tint envelope's 4, `DEF_DECAY_FRAMES`
    /// (campaign.md, A flash is a modifier).
    fn flash_mark(tag: &str, tint: MarkTint) -> TagMark {
        TagMark {
            tag: DeclaredName::new(tag).expect("a flash's tag is a declared name"),
            tint,
            fade_ms: 133,
            blink_ms: NonZeroU32::new(500),
            stills: false,
            icon: None,
        }
    }

    /// A mark of the radar's events, as `W3DRadar::drawSingleGenericEvent` draws it
    /// (12-client.md, Radar events): the radar color table's `colors`; `life_ms`, faded over
    /// its last 0.5 s, `secondsBeforeDieToFade`, its whole life when shorter; a radius from half
    /// the radar's width at its creation resolution, `LeftHUD`'s 152 pixels fitted square, in its
    /// 128 cells, shrunk at the pace that ends it in 1.5 s to 6 cells at the least; and turned once
    /// each 1.5 s, by `spin`.
    const fn radar_mark(colors: [[u8; 4]; 2], life_ms: u32, spin: RadarSpin) -> RadarMark {
        let ms = NonZeroU32::new(1500).expect("1500 is no zero");
        RadarMark {
            colors,
            life_ms,
            fade_ms: if life_ms < 500 { life_ms } else { 500 },
            radius: [76, 6],
            shrink_ms: ms,
            turn_ms: ms,
            spin,
        }
    }

    /// A beacon's pulse, as `BeaconClientUpdate` makes it and `W3DRadar::drawSingleBeaconEvent`
    /// draws it (04-capabilities/control.md, Beacons): `pulse`'s period and life, the information's
    /// yellow, from a tenth of the radar's width, 15 cells, and turning the other way of every
    /// other mark.
    fn beacon_pulse(pulse: IniBeaconPulse) -> BeaconPulse {
        let generic = Self::radar_mark(YELLOW, pulse.life_ms(), RadarSpin::Counterclockwise);
        BeaconPulse {
            mark: RadarMark {
                radius: [15, 6],
                ..generic
            },
            every_ms: NonZeroU32::new(pulse.every_ms())
                .expect("a pulse comes a frame after the last at the soonest"),
        }
    }

    /// The power bar of `game`'s `GameData.ini` and the icons `icons` of its fills and needle, as
    /// `W3DPowerDraw` draws it (12-client.md, The panel shows the power bar); none of no
    /// icons, or of a base, intervals or margin the bar holds none of.
    fn power_bar(game: &ZeroHourRules, icons: &[PanelIcon]) -> Option<PowerBar> {
        let [enough, near, short, needle] = icons else {
            return None;
        };
        let bar = game.game_data.power_bar;
        let fills = PowerFills {
            enough: enough.clone(),
            near: near.clone(),
            short: short.clone(),
        };
        PowerBar::new(
            u8::try_from(bar.base).ok()?,
            game_float::to_num(bar.intervals).ok()?,
            u32::try_from(bar.yellow_range).ok()?,
            fills,
            needle.clone(),
        )
    }

    /// Writes the effects and the sounds, of the weapons, the deaths and the treads of
    /// `sources`, and completes `looks`: the projectiles' looks and each type's weapons, its
    /// deaths, its voices and its radar, and the looks of no type go; what the effects and the
    /// sounds drop joins the losses of `stores`, whose additions hold each type's weapons.
    fn write_effects(
        &mut self,
        sources: LookSources<'_>,
        looks: &mut ImportedLooks,
        stores: &mut Stores,
    ) -> Result<WrittenEffects, ZeroHourError> {
        let (game, art) = (self.game, self.art);
        let LookSources {
            combat,
            production,
            types,
            start,
            maps,
        } = sources;
        let Stores {
            additions, losses, ..
        } = stores;
        // The systems the projectiles of the weapons the import converts carry.
        let mut converted = combat.converted_shots();
        converted.extend(production.fired_shots());
        let mut trails = converted.exhausts(&game.weapons);
        // And the systems the treads throw, which a look names as it names a trail
        // (12-client.md, A tread throws dust while it drives).
        let treads = game.objects.objects().flat_map(IniObject::draws);
        trails.extend(treads.flat_map(|draw| draw.tread_dust.iter().flatten().map(String::as_str)));
        // And the systems a model's states run on its bones (12-client.md, A state runs
        // systems at its bones).
        let bones = game.objects.objects().flat_map(IniObject::draws);
        trails.extend(bones.flat_map(DrawModule::bone_systems));
        // And the systems an object plays by its damage, and those a body spreads over its bones
        // (12-client.md, A look plays effects by its unit's damage).
        let damage = game.objects.objects().flat_map(IniObject::damage_fx);
        trails.extend(damage.flat_map(IniDamageFx::systems));
        let body = game.game_data.body_systems.iter();
        trails.extend(
            body.map(|body| body.system.as_str())
                .filter(|name| !name.is_empty()),
        );
        // Each sound a weapon, an effect or a look names, its files read once and written as each
        // converts (09-zero-hour.md, A sound is PCM, the music the game's MP3).
        let install = self.install;
        let writer = &mut self.writer;
        let read = |path: &ArchivePath| {
            if install.contains(path) {
                install.read(path).map(Some)
            } else {
                Ok(None)
            }
        };
        let write = |path: &PackagePath, bytes: &[u8]| Ok(writer.write(path.clone(), bytes)?);
        let mut sounds = SoundImport::new(&game.audio, install.language(), read, write);
        let effect_sources = EffectSources {
            systems: &game.particles,
            lists: &game.effects,
            weapons: &game.weapons,
            trails: &trails,
            cap: game.game_data.max_particles,
            shakes: game.game_data.shakes,
            texture: |name: &str| art.texture(name),
        };
        let mut effects = EffectsImport::of(effect_sources, &mut sounds, losses)?;
        effects.name_deaths(&game.objects, |name: &str| art.texture(name), looks, losses)?;
        combat.complete_looks(additions, &mut looks.units);
        let shots_of = |weapon: &str| converted.of(weapon);
        let action_sources = ActionSources {
            weapons: &game.weapons,
            objects: &game.objects,
            converted: shots_of,
            texture: |name: &str| art.texture(name),
        };
        let actions =
            effects.action_looks(action_sources, &mut sounds, &mut looks.units, losses)?;
        effects.orbit_looks(
            &game.objects,
            &|name: &str| art.texture(name),
            &mut looks.units,
            losses,
        )?;
        // A look of no unit type is drawn by nothing, and its models, animations and textures go
        // with it, unless another look draws them (09-zero-hour.md, A look is a unit type's).
        let looked = looks.units.len();
        looks.units.retain(|name, _| types.holds(name));
        let unnamed = looked - looks.units.len();
        if unnamed > 0 {
            losses.drop(ImportLoss::UnnamedLooks { looks: unnamed });
        }
        // Each look's voices and sounds, and who sees it on the minimap, and the music of each
        // faction's base side (12-client.md, A look names its voices; 12-client.md, A
        // unit's sound follows what it does; 12-client.md, The minimap is drawn from the
        // terrain at load; 12-client.md, Music by a choice).
        let bands = LookFlags::damage_bands(&game.game_data)?;
        let afterburner = DeclaredName::new(Airfields::AFTERBURNER.name())
            .expect("an engine tag's name is a name");
        for object in game.objects.objects() {
            let name = TypeName::of(object)?;
            if let Some(look) = looks.units.get_mut(name.declared()) {
                look.voices = sounds.voices(object.voices(), losses)?;
                // A jet's ambient sound is its engines', which run while it moves or burns, as
                // `JetAIUpdate::update` enables it; one a helipad makes plays it while it lives
                // (09-zero-hour.md, A jet's engines run while it moves or burns).
                let jet = object.fight().jet.is_some();
                let ambient = if jet && !object.kinds().holds(ObjectKind::ProducedAtHelipad) {
                    SoundWhen::Moves {
                        still_ms: LookFlags::STILL_MS,
                        tags: vec![afterburner.clone()],
                    }
                } else {
                    SoundWhen::Lives
                };
                let sources = UnitSoundSources {
                    sounds: object.sounds(),
                    ambient,
                    burns: jet.then(|| afterburner.clone()),
                    bands,
                    railroad: object.railroad(),
                };
                look.sounds = sounds.unit_sounds(sources, losses)?;
                look.radar = match object.radar_priority() {
                    RadarPriority::Unset | RadarPriority::NotOnRadar => RadarShown::Never,
                    RadarPriority::LocalUnitOnly => RadarShown::Owner,
                    RadarPriority::Shown => RadarShown::Everyone,
                };
                // The unit its maps' scripts make of it looks as it does.
                let scripted = TypeName::scripted(object).map(DeclaredName::from);
                if let Some(scripted) = scripted.ok().filter(|name| types.holds(name)) {
                    let look = look.clone();
                    looks.units.insert(scripted, look);
                }
            }
        }
        let factions = start.factions.iter().filter_map(|faction| {
            let side = faction.base_side.as_deref()?;
            Some((faction.name.clone(), side))
        });
        let choice = FactionStart::choice();
        let music = sounds.music(choice.clone(), factions)?;
        // EVA's messages in each faction's voice, of the superweapons' public powers' actions
        // (12-client.md, An announcer tells the player's events).
        let mut superweapons = BTreeMap::<Superweapon, Vec<DeclaredName>>::new();
        for (power, action) in production.power_actions() {
            let Some(template) = game.powers.named(power) else {
                continue;
            };
            if let (Some(superweapon), true) = (template.superweapon, template.public) {
                let actions = superweapons.entry(superweapon).or_default();
                if !actions.contains(action) {
                    actions.push(action.clone());
                }
            }
        }
        let names = &game.names;
        let announcer = AnnouncerSources {
            eva: &game.eva,
            choice,
            factions: (start.factions.iter())
                .filter_map(|faction| Some((faction.name.clone(), faction.side.as_deref()?)))
                .collect(),
            tags: AnnouncedTags {
                victory: names.counts_for_victory.clone(),
                infantry: names.infantry.clone(),
                vehicle: names.vehicle.clone(),
            },
            superweapons,
        };
        let announcer = sounds.announcer(&announcer, losses)?;
        let cues = CueImport::convert(maps, &game.strings, &mut sounds, losses)?;
        let sound_file = sounds.sound_file(Some(music), announcer, losses)?;
        let textures = std::mem::take(&mut effects.textures);
        let file = EffectsFile::new(EffectsFields {
            wrecks: Self::wreck_ground(game),
            rides: Self::ride_physics(),
            treads: Self::tread_dust(),
            tracks: Self::track_marks(game),
            ..effects.finish(sounds.finish())
        })?;
        self.writer.write(EffectsFile::path(), &file.encode())?;
        self.writer.write(SoundFile::path(), &sound_file.encode())?;
        Ok(WrittenEffects {
            textures,
            actions,
            cues,
        })
    }

    /// The ground the wrecks fall to, by the game's gravity (12-client.md, Wrecks move by the
    /// client's step): an object's friction on the ground, `DEFAULT_FORWARD_FRICTION` and
    /// `DEFAULT_LATERAL_FRICTION`, takes 0.15 of its speed a frame, and it rests below
    /// `STUN_RELIEF_EPSILON`, half a world unit a frame.
    fn wreck_ground(game: &ZeroHourRules) -> WreckGround {
        WreckGround {
            gravity: game.game_data.gravity,
            stiffness: game.game_data.ground_stiffness,
            friction: 0.15,
            rest: 0.5 * game_frames::PER_SECOND,
        }
    }

    /// How a chassis rides, of the game's frame for a step (`W3DModelDraw.cpp`,
    /// `Drawable::calcPhysicsXformTreads`, `W3DTruckDraw`): `OVERLAP_SHRINK_FACTOR`,
    /// `OVERLAP_ROUGH_VIBRATION_FACTOR` and `MAX_ROUGH_VIBRATION`, a ramp to half the overlap
    /// whose way rises 0.2, `LEAVE_OVERLAP_PITCH_KICK`, a fake gravity of 0.2, `TINY_DZ`,
    /// `SPRING_FACTOR` and a tenth of `WHEEL_SMOOTHNESS`'s 10.
    fn ride_physics() -> RidePhysics {
        RidePhysics {
            overlap_share: 0.8,
            rough: 5.0,
            rough_most: 0.5,
            ramp_end: 0.5,
            ramp_rise: 0.2,
            leave_kick: PI / 128.0,
            lift_fall: 0.2,
            still_climb: 0.001,
            wheel_spring: 0.9,
            wheel_steer: 1.0 / 10.0,
        }
    }

    /// The dust a tread throws: it runs while its unit moves faster than the game's
    /// `DEBRIS_THRESHOLD`, a squared speed of 0.00001 a frame, scaled across by half its speed a
    /// frame and a tenth, and up and in count by its speed a frame and a tenth, each up to 1
    /// (`W3DTankDraw::doDrawModule`).
    fn tread_dust() -> TreadDust {
        let per_frame = |scale: f32| scale / game_frames::PER_SECOND;
        TreadDust {
            moving: 0.00001_f32.sqrt() * game_frames::PER_SECOND,
            across: SpeedScale {
                base: 0.1,
                per_speed: per_frame(0.5),
                most: 1.0,
            },
            rise: SpeedScale {
                base: 0.1,
                per_speed: per_frame(1.0),
                most: 1.0,
            },
            count: SpeedScale {
                base: 0.1,
                per_speed: per_frame(1.0),
                most: 1.0,
            },
        }
    }

    /// The tracks a tread lays, when the game makes track marks: an edge each cell of 10 it moves,
    /// 0.2 of a cell above the ground, up to `GlobalData`'s 100 edges, of which the newest 25 stay
    /// opaque, each fading over 300 s (`W3DModelDraw`, `W3DTerrainTracks.cpp`).
    fn track_marks(game: &ZeroHourRules) -> TrackMarks {
        if game.game_data.track_marks {
            TrackMarks {
                spacing: 10.0,
                lift: 0.2 * 10.0,
                edges: 100,
                opaque: 25,
                fade: 300.0,
                tracks: game.game_data.most_tracks,
            }
        } else {
            TrackMarks::NONE
        }
    }

    /// Writes the models and the animations of `converted` that `looks` name, each once, the
    /// rest dropped unwritten; the textures of those models, and those a model names that the
    /// install lacks join `losses`.
    fn write_models(
        &mut self,
        looks: &ClientUnits,
        mut converted: ConvertedModels,
        losses: &mut LossLog,
    ) -> Result<BTreeSet<ArchivePath>, ZeroHourError> {
        let mut textures = BTreeSet::new();
        for named in looks.model_files() {
            // A file named again was taken as it was first named.
            match converted.take(named) {
                Some(ConvertedFile::Model(model)) => {
                    self.writer.write(named.clone(), &model.glb)?;
                    textures.extend(model.textures);
                    for texture in model.missing_textures {
                        losses.drop(ImportLoss::Texture(texture));
                    }
                }
                Some(ConvertedFile::Animation(animation)) => {
                    self.writer.write(named.clone(), &animation)?;
                }
                None => {}
            }
        }
        Ok(textures)
    }

    /// Writes the mode's data of `mode`, the units' file `units`, the mode's text of the maps
    /// `texts`, and its manifest, which caps no speed past the fastest type's.
    fn write_mode(
        &mut self,
        mode: ModeImport<'_>,
        units: &WrittenUnits,
        texts: &[&BTreeMap<String, TextPattern>],
    ) -> Result<(), ZeroHourError> {
        self.writer
            .write(ModeFile::path(), mode.data().as_bytes())?;
        self.writer
            .write(UnitsFile::path(), units.text.as_bytes())?;
        // A mode whose types drive none caps no speed it moves at; 1 m a second is as good as any.
        let max_move_speed = units
            .max_speed
            .and_then(Speed::new)
            .unwrap_or(Speed::new(Num::ONE).expect("1 m a second is a speed"));
        let manifest = rules_package::mode_manifest(max_move_speed);
        let text = rules_package::mode_text(texts);
        self.writer
            .write(manifest.header.language.text_path(), text.as_bytes())?;
        let manifest = Toml::write(&manifest);
        self.writer
            .write(PackageFiles::manifest_path(), manifest.as_bytes())?;
        Ok(())
    }
}

mod texture_write;

#[cfg(test)]
mod tests;
