use super::*;
use crate::camera_file::CameraFile;
use crate::client_objects::ClientObjects;
use crate::client_units::ClientUnits;
use crate::colors_file::ColorsFile;
use crate::hud_file::HudFile;
use crate::keys_file::KeysFile;
use crate::map_conditions::MapConditions;
use crate::map_lights::MapLights;
use crate::map_weather::MapWeather;
use crate::selecting_file::SelectingFile;
use crate::terrain_file::TerrainFile;

#[test]
fn each_client_file_is_at_its_path() {
    // Each file of a map at its path, and the package's own client files at theirs.
    let map = MapName::parse("tournament_desert").unwrap();
    let paths = [
        ClientObjects::path(&map),
        MapLights::path(&map),
        MapWeather::path(&map),
        MapConditions::path(&map),
        TerrainFile::path(&map),
        ClientUnits::path(),
        CameraFile::path(),
        KeysFile::path(),
        HudFile::path(),
        ColorsFile::path(),
        SelectingFile::path(),
    ];
    assert_eq!(
        paths.each_ref().map(PackagePath::as_str),
        [
            "client/maps/tournament_desert/objects.toml",
            "client/maps/tournament_desert/lights.toml",
            "client/maps/tournament_desert/weather.toml",
            "client/maps/tournament_desert/conditions.toml",
            "client/maps/tournament_desert/terrain.bin",
            "client/units.toml",
            "client/camera.toml",
            "client/keys.toml",
            "client/hud.toml",
            "client/colors.toml",
            "client/selecting.toml",
        ]
    );
}
