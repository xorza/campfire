use std::error::Error;
use std::sync::Arc;

use bevy::app::{App, Plugin, PostStartup, Update};
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::system::Commands;
use campfire_client_files::{
    CameraFile, ClientFile, ClientObjects, ClientUnits, ColorsFile, EffectsFile, EndFile, FogFile,
    HudFile, KeysFile, LayoutFile, MapColors, MapConditions, MapLights, MapSky, MapWeather,
    PerksFile, PickingFile, SelectingFile, SettingsFile, SoundFile, TerrainFile,
};
use campfire_common::{DeclaredName, ErrorReport, MapName};
use campfire_package::ModePackages;
use campfire_package_format::{ContentError, PackageReader};
use campfire_units::HeightGrid;
use campfire_values::{PackageIndex, PackagePath};
use tracing::error;

use crate::client_packages::ClientPackages;
use crate::input_map::InputMap;
use crate::view::client_data::bar_binding::BarBinding;
use crate::view::client_data::chat_binding::ChatBinding;
use crate::view::client_data::diplomacy_binding::DiplomacyBinding;
use crate::view::client_data::end_binding::EndBinding;
use crate::view::client_data::terrain_image::TerrainImage;
use crate::view::ground_heights::GroundHeights;
use crate::view::map_metric::MapMetric;
use crate::view::match_colors::{ColorSources, MatchColors};
use crate::view::match_hud::MatchHud;
use crate::view::match_picking::MatchPicking;
use crate::view::match_selecting::MatchSelecting;
use crate::view::view_systems::ViewSystems;

pub(crate) mod bar_binding;
pub(crate) mod chat_binding;
pub(crate) mod diplomacy_binding;
pub(crate) mod end_binding;
pub(crate) mod named_layout;
pub(crate) mod terrain_image;

/// The client data of the mode's packages that the client's start alone reads, which then goes:
/// each package's unit looks, by the package's place; the mode's own package's camera,
/// `client/camera.toml`; the map's lights, `client/maps/<map>/lights.toml`, its weather,
/// `client/maps/<map>/weather.toml`, its sky, `client/maps/<map>/sky.toml`, its client objects,
/// `client/maps/<map>/objects.toml`, whose looks are its package's, and its terrain,
/// `client/maps/<map>/terrain.bin`, kept when its quads are the heights' cells, with its texture,
/// composed of the package's. Each file is read once, as the view starts, and checked against its
/// package's index; one that does not read is logged, and drawn as if it were not there.
#[derive(Resource, Debug, Default)]
pub(crate) struct ClientLoad {
    pub(crate) packages: Vec<PackageClient>,
    /// The map's terrain over its heights; none for a map of no heights, of no terrain file, or
    /// of one that does not read or is not the heights' shape.
    pub(crate) terrain: Option<TerrainFile>,
    /// The texture of the terrain kept, which the terrain's draw takes.
    pub(crate) terrain_image: Option<TerrainImage>,
    /// The mode's own package's camera file.
    pub(crate) camera: Option<CameraFile>,
    /// The mode's own package's effects, `client/effects.toml`, none for a package of none.
    pub(crate) effects: Option<EffectsFile>,
    /// The mode's own package's sound, `client/sound.toml`, its default for a package of none.
    pub(crate) sound: SoundFile,
    /// The player's settings, which scale the camera's and the sound's of the mode's own.
    pub(crate) settings: SettingsFile,
    /// The mode's own package's fog, `client/fog.toml`, its default for a package of none.
    pub(crate) fog: FogFile,
    /// The map's lights, which its units are drawn in.
    pub(crate) lights: Option<MapLights>,
    /// The map's weather, none for a map of none.
    pub(crate) weather: Option<MapWeather>,
    /// The map's sky, none for a map of none.
    pub(crate) sky: Option<MapSky>,
    /// The map's client objects, none when it has no file of them.
    pub(crate) objects: ClientObjects,
    /// The map's conditions, which every unit's look holds for the whole match, none for a map of
    /// no file of them.
    pub(crate) map_conditions: Vec<DeclaredName>,
}

/// The client data of the mode's packages as the client reads it: what its start reads, and the
/// facts its frames read, each its own resource for the match: the ground's heights from the
/// map's heightmap, which the packages hold, none for a map of none; how the map reads a
/// position; and the mode's own package's HUD, `client/hud.toml`, picking,
/// `client/picking.toml`, selecting, `client/selecting.toml`, and team colors,
/// `client/colors.toml`, each its default for a package of none; its perks, its end, its control
/// bar, its chat's entry and its diplomacy screen.
#[derive(Debug)]
pub(crate) struct ClientFiles {
    pub(crate) load: ClientLoad,
    pub(crate) heights: Option<GroundHeights>,
    pub(crate) metric: MapMetric,
    pub(crate) hud: MatchHud,
    pub(crate) picking: MatchPicking,
    pub(crate) selecting: MatchSelecting,
    pub(crate) colors: MatchColors,
    pub(crate) perks: MatchPerks,
    pub(crate) ending: MatchEnding,
    pub(crate) bar: MatchBar,
    pub(crate) chat: MatchChat,
    pub(crate) diplomacy: MatchDiplomacy,
}

/// The mode's own package's perks, `client/perks.toml`, none for a package of none, which shows
/// no panel of perks.
#[derive(Resource, Debug, Default)]
pub(crate) struct MatchPerks(pub(crate) Option<PerksFile>);

/// The mode's own package's end, `client/end.toml`, bound to its layouts; none for a package of
/// none, or, logged, of one that does not read or bind, which ends with no screen.
#[derive(Resource, Debug, Default)]
pub(crate) struct MatchEnding(pub(crate) Option<EndBinding>);

/// The HUD's control bar, bound to its layouts; none for a HUD of none, or, logged, of one whose
/// layouts do not read or bind, which shows each of the HUD's parts in its corner.
#[derive(Resource, Debug, Default)]
pub(crate) struct MatchBar(pub(crate) Option<BarBinding>);

/// The HUD's entry of a line of chat, bound to its layout; none for a HUD of none, or, logged, of
/// one whose layout does not read or bind, where a player writes no line.
#[derive(Resource, Debug, Default)]
pub(crate) struct MatchChat(pub(crate) Option<ChatBinding>);

/// The HUD's diplomacy screen, bound to its layout; none for a HUD of none, or, logged, of one
/// whose layout does not read or bind, where no screen shows.
#[derive(Resource, Debug, Default)]
pub(crate) struct MatchDiplomacy(pub(crate) Option<DiplomacyBinding>);

/// A package's client data: its unit looks, `client/units.toml`.
#[derive(Debug, Default)]
pub(crate) struct PackageClient {
    pub(crate) units: ClientUnits,
}

/// Reads the mode's client data as the client starts: the one source of `ClientLoad`, which goes
/// once the start ran, with the player's settings `settings`, of the facts the frames read, of
/// `ClientPackages`, and of the `InputMap`, the mode's own package's `client/keys.toml`.
#[derive(Debug)]
pub(crate) struct ClientFilesPlugin {
    pub(crate) packages: Arc<ModePackages>,
    pub(crate) settings: SettingsFile,
}

impl Plugin for ClientFilesPlugin {
    fn build(&self, app: &mut App) {
        let ClientFiles {
            load,
            heights,
            metric,
            hud,
            picking,
            selecting,
            colors,
            perks,
            ending,
            bar,
            chat,
            diplomacy,
        } = ClientLoad::read(&self.packages);
        app.insert_resource(ClientLoad {
            settings: self.settings.clone(),
            ..load
        });
        if let Some(heights) = heights {
            app.insert_resource(heights);
            app.add_systems(Update, GroundHeights::follow);
        }
        app.insert_resource(metric);
        app.insert_resource(hud);
        app.insert_resource(picking);
        app.insert_resource(selecting);
        app.insert_resource(colors);
        app.insert_resource(perks);
        app.insert_resource(ending);
        app.insert_resource(bar);
        app.insert_resource(chat);
        app.insert_resource(diplomacy);
        app.add_systems(PostStartup, ClientLoad::drop);
        app.add_systems(Update, MatchColors::wear.before(ViewSystems));
        app.insert_resource(ClientPackages::of(&self.packages));
        let mode = &self.packages.mode().package.files;
        let input = ClientLoad::file::<KeysFile>(mode, &KeysFile::path()).unwrap_or_default();
        app.insert_resource(InputMap::new(input));
    }
}

impl ClientLoad {
    pub(crate) fn read(packages: &ModePackages) -> ClientFiles {
        let mut load = Self::default();
        for view in packages.packages() {
            load.read_package(view.index, &view.package.files);
        }
        let mode = &packages.mode().package.files;
        let map = packages.map_name();
        let heights = load.read_ground(mode, map, packages.heights().cloned());
        load.read_map(mode, map);
        let hud: HudFile = Self::file(mode, &HudFile::path()).unwrap_or_default();
        let colors = Self::file(mode, &ColorsFile::path()).unwrap_or_default();
        let map_colors = Self::file(mode, &MapColors::path(map)).unwrap_or_default();
        let bar = MatchBar(Self::bar(mode, &hud));
        let chat = MatchChat(Self::chat(mode, &hud));
        let diplomacy = MatchDiplomacy(Self::diplomacy(mode, &hud));
        let player_slots = usize::try_from(packages.manifest().most_players())
            .expect("a manifest's player slots fit usize");
        ClientFiles {
            load,
            heights,
            metric: MapMetric(packages.map().metric()),
            colors: MatchColors::new(ColorSources {
                file: colors,
                map: map_colors,
                player_slots,
                tints: hud.tints().collect(),
            }),
            hud: MatchHud(hud),
            picking: MatchPicking(Self::file(mode, &PickingFile::path()).unwrap_or_default()),
            selecting: MatchSelecting(Self::file(mode, &SelectingFile::path()).unwrap_or_default()),
            perks: MatchPerks(Self::file(mode, &PerksFile::path())),
            ending: MatchEnding(Self::end(mode)),
            bar,
            chat,
            diplomacy,
        }
    }

    /// The mode's end, bound to its layouts; none for a package of no end, and none, logged, for
    /// one whose end or a layout does not read, or that does not bind.
    fn end(mode: &PackageReader) -> Option<EndBinding> {
        let file: EndFile = Self::file(mode, &EndFile::path())?;
        let bound = EndBinding::bind(file, |name| {
            let path = LayoutFile::path(name);
            let bytes = Self::read_file(mode, &path)?;
            Self::logged(&path, LayoutFile::decode(&bytes))
        });
        Self::logged(&EndFile::path(), bound)
    }

    /// The HUD's control bar of `hud`, bound to its layouts of `mode`'s; none for a HUD of none,
    /// and none, logged, for one whose layouts do not read or bind.
    fn bar(mode: &PackageReader, hud: &HudFile) -> Option<BarBinding> {
        let bar = hud.control_bar.clone()?;
        let cells = usize::from(hud.panel.columns.get()) * usize::from(hud.panel.rows.get());
        let bound = BarBinding::bind(bar, cells, |name| {
            let path = LayoutFile::path(name);
            let bytes = Self::read_file(mode, &path)?;
            Self::logged(&path, LayoutFile::decode(&bytes))
        });
        Self::logged(&HudFile::path(), bound)
    }

    /// The HUD's chat entry of `hud`, bound to its layout of `mode`'s; none for a HUD of none, and
    /// none, logged, for one whose layout does not read or bind.
    fn chat(mode: &PackageReader, hud: &HudFile) -> Option<ChatBinding> {
        let chat = hud.chat.clone()?;
        let bound = ChatBinding::bind(chat, |name| {
            let path = LayoutFile::path(name);
            let bytes = Self::read_file(mode, &path)?;
            Self::logged(&path, LayoutFile::decode(&bytes))
        });
        Self::logged(&HudFile::path(), bound)
    }

    /// The HUD's diplomacy screen of `hud`, bound to its layout of `mode`'s; none for a HUD of
    /// none, and none, logged, for one whose layout does not read or bind.
    fn diplomacy(mode: &PackageReader, hud: &HudFile) -> Option<DiplomacyBinding> {
        let screen = hud.diplomacy.clone()?;
        let bound = DiplomacyBinding::bind(screen, |name| {
            let path = LayoutFile::path(name);
            let bytes = Self::read_file(mode, &path)?;
            Self::logged(&path, LayoutFile::decode(&bytes))
        });
        Self::logged(&HudFile::path(), bound)
    }

    /// Reads the terrain of `map` over `grid`, the map's heights, which the packages read as they
    /// load, kept when its quads are the grid's cells, and composes its texture of `mode`'s; and
    /// gives the ground's heights, split as the terrain draws its cells, none for a map of no
    /// heights.
    fn read_ground(
        &mut self,
        mode: &PackageReader,
        map: &MapName,
        grid: Option<HeightGrid>,
    ) -> Option<GroundHeights> {
        let terrain = TerrainFile::path(map);
        self.terrain = grid.as_ref().and_then(|grid| {
            let file = Self::file::<TerrainFile>(mode, &terrain)?;
            let fits = file.quads().fits(grid.columns(), grid.rows());
            if !fits {
                error!(path = %terrain, "a map's terrain is not the shape of its heights");
            }
            fits.then_some(file)
        });
        let texture = self.terrain.as_ref().map(TerrainFile::texture);
        self.terrain_image = texture.map(|texture| TerrainImage::compose(texture, mode));
        let quads = self.terrain.as_ref().map(TerrainFile::quads);
        grid.map(|grid| GroundHeights::of(grid, quads))
    }

    /// Drops the start's files once the start ran: no frame reads them.
    pub(crate) fn drop(mut commands: Commands<'_, '_>) {
        commands.remove_resource::<Self>();
    }

    /// Reads the mode's own package's files of `map` that the start reads: the camera, the map's
    /// lights, its weather, its sky and its client objects; and its conditions, which each unit's look holds and by
    /// which each client object's look takes its variant.
    fn read_map(&mut self, mode: &PackageReader, map: &MapName) {
        self.camera = Self::file(mode, &CameraFile::path());
        self.effects = Self::file(mode, &EffectsFile::path());
        self.sound = Self::file(mode, &SoundFile::path()).unwrap_or_default();
        self.fog = Self::file(mode, &FogFile::path()).unwrap_or_default();
        self.lights = Self::file(mode, &MapLights::path(map));
        self.weather = Self::file(mode, &MapWeather::path(map));
        self.sky = Self::file(mode, &MapSky::path(map));
        self.objects = Self::file(mode, &ClientObjects::path(map)).unwrap_or_default();
        // The map's conditions are fixed for the match, so each object's look takes its variant
        // once.
        let conditions = Self::file::<MapConditions>(mode, &MapConditions::path(map))
            .unwrap_or_default()
            .conditions;
        for package in &mut self.packages {
            package.units.settle_objects(&conditions);
        }
        self.map_conditions = conditions;
    }

    fn read_package(&mut self, place: PackageIndex, files: &PackageReader) {
        debug_assert_eq!(
            usize::from(place.get()),
            self.packages.len(),
            "packages read in their places' order"
        );
        let units = Self::file::<ClientUnits>(files, &ClientUnits::path());
        self.packages.push(PackageClient {
            units: units.unwrap_or_default(),
        });
    }

    /// The client data of the package at `place`.
    pub(crate) fn of(&self, place: PackageIndex) -> &PackageClient {
        &self.packages[usize::from(place.get())]
    }

    /// The bytes of the file at `path`; none for a file the package lacks, and none, logged, for
    /// one that does not read.
    fn read_file(files: &PackageReader, path: &PackagePath) -> Option<Vec<u8>> {
        match files.read_file(path) {
            Ok(bytes) => Some(bytes),
            Err(ContentError::Missing { .. }) => None,
            Err(problem) => Self::logged(path, Err::<Vec<u8>, _>(problem)),
        }
    }

    /// The client file at `path`; none for a file the package lacks, and none, logged, for one
    /// that does not read.
    fn file<T: ClientFile>(files: &PackageReader, path: &PackagePath) -> Option<T> {
        let bytes = Self::read_file(files, path)?;
        Self::logged(path, T::decode(&bytes))
    }

    /// `result`'s value; none, logged with `path`, for its error.
    fn logged<T, E: Error + 'static>(path: &PackagePath, result: Result<T, E>) -> Option<T> {
        result
            .map_err(|problem| error!(path = %path, error = %ErrorReport::of(&problem), "a client data file does not read"))
            .ok()
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use campfire_client_files::ClientUnits;

    use crate::view::client_data::{ClientLoad, PackageClient};

    impl ClientLoad {
        /// The client data of packages of the looks `units`, in their places' order, as a test
        /// or a bench of the looks draws.
        pub(crate) fn of_looks(units: impl IntoIterator<Item = ClientUnits>) -> Self {
            let packages = units.into_iter().map(|units| PackageClient { units });
            Self {
                packages: packages.collect(),
                ..Self::default()
            }
        }
    }
}

#[cfg(test)]
mod tests;
