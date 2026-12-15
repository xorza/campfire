use std::pin::pin;
use std::sync::atomic::{AtomicUsize, Ordering};

use bevy::asset::io::AssetSourceId;
use bevy::asset::{
    Asset, AssetApp, AssetLoader, AssetServer, Handle, LoadContext, LoadState, RenderAssetUsages,
};
use bevy::image::{CompressedImageFormats, Image, ImageSampler, ImageType};
use bevy::reflect::TypePath;
use bevy::render::render_resource::TextureFormat;
use bevy::tasks::{block_on, poll_once};
use campfire_store::InputFile;
use campfire_store::internals::TestDir;

use super::*;
use crate::test_app;
use crate::view::package_source::package_loads::LoadTotals;
use crate::view::package_source::reach_in::package;

#[test]
fn a_path_reads_its_packages_file_checked_against_its_index() {
    let test_dir = TestDir::new();
    let mode = package(
        &test_dir,
        "mode",
        &[("client/models/tank.glb", b"glTF tank")],
    );
    let other = package(
        &test_dir,
        "other",
        &[("client/models/tank.glb", b"glTF other")],
    );
    let loads = Arc::new(PackageLoads::default());
    let source = PackageAssets::new([mode, other].map(Arc::new), Arc::clone(&loads));
    let read = |path: &str| {
        block_on(async {
            let mut reader = source.read(Path::new(path)).await?;
            let mut bytes = Vec::new();
            reader.read_to_end(&mut bytes).await.unwrap();
            Ok::<_, AssetReaderError>(bytes)
        })
    };
    // Each package's file by its place, the mode's 0.
    assert_eq!(read("0/client/models/tank.glb").unwrap(), b"glTF tank");
    assert_eq!(read("1/client/models/tank.glb").unwrap(), b"glTF other");
    // A place of no package, a path of no file, and a path no package holds are not found.
    for path in [
        "2/client/models/tank.glb",
        "0/client/models/jeep.glb",
        "x/a",
        "0/../a",
    ] {
        assert!(
            matches!(read(path), Err(AssetReaderError::NotFound(_))),
            "{path}"
        );
    }
    // A file whose bytes are not its row's does not read.
    test_dir.write("mode/client/models/tank.glb", b"glTF tamk");
    assert!(matches!(
        read("0/client/models/tank.glb"),
        Err(AssetReaderError::Io(_))
    ));
    // Seven reads, of which the four not found and the changed file failed, and none waited.
    let totals = LoadTotals {
        begun: 7,
        ended: 7,
        failed: 5,
        waited: 0,
        waited_ns: 0,
    };
    assert_eq!(loads.totals(), totals);
    // The asset path of a package's file names the source.
    let path = PackagePath::parse("client/models/tank.glb").unwrap();
    assert_eq!(
        PackageAssets::asset_path(PackageIndex::new(1), &path),
        "package://1/client/models/tank.glb"
    );
}

#[test]
fn bevys_ktx2_loader_reads_the_imports_textures_with_their_levels() {
    // The DDS's 8 × 8 DXT1 blocks and its 4 levels, 32 + 8 + 8 + 8 bytes; the TGA's 2 × 1
    // texels as RGBA8 and its 2 levels, 8 + 4 bytes; both sRGB.
    // The import's test pins them.
    let fixture = |name: &str| {
        let fixtures = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures"));
        InputFile::read(&fixtures.join(name), 1 << 10).unwrap()
    };
    let (dxt1, rgba) = (fixture("dxt1.ktx2"), fixture("rgba.ktx2"));
    let read = |bytes: &[u8]| {
        let image = Image::from_buffer(
            bytes,
            ImageType::Extension("ktx2"),
            CompressedImageFormats::BC,
            true,
            ImageSampler::Default,
            RenderAssetUsages::default(),
        )
        .unwrap();
        let descriptor = &image.texture_descriptor;
        let size = descriptor.size;
        (
            descriptor.format,
            [size.width, size.height],
            descriptor.mip_level_count,
            image.data.map(|data| data.len()),
        )
    };
    assert_eq!(
        read(&dxt1),
        (TextureFormat::Bc1RgbaUnormSrgb, [8, 8], 4, Some(56))
    );
    assert_eq!(
        read(&rgba),
        (TextureFormat::Rgba8UnormSrgb, [2, 1], 2, Some(12))
    );
}

/// A model of each of `names` and a texture, of one package.
fn models(test_dir: &TestDir, names: &[&str]) -> PackageAssets {
    let files: Vec<(String, &[u8])> = names
        .iter()
        .map(|name| (format!("client/models/{name}.glb"), &b"glTF"[..]))
        .chain([("client/textures/sand.ktx2".to_owned(), &b"KTX"[..])])
        .collect();
    let files: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(path, bytes)| (path.as_str(), *bytes))
        .collect();
    let loads = Arc::new(PackageLoads::default());
    PackageAssets::new([Arc::new(package(test_dir, "mode", &files))], loads)
}

#[test]
fn at_most_four_models_read_at_once_and_a_texture_waits_for_none() {
    let test_dir = TestDir::new();
    let names = ["a", "b", "c", "d", "e"];
    let source = models(&test_dir, &names);
    let paths: Vec<PathBuf> = names
        .iter()
        .map(|name| PathBuf::from(format!("0/client/models/{name}.glb")))
        .collect();
    let mut held: Vec<_> = paths[..4]
        .iter()
        .map(|path| block_on(source.read(path)).unwrap())
        .collect();
    assert_eq!(held.len(), 4);
    // A fifth model waits while four readers hold their permits; a texture does not.
    let mut fifth = pin!(source.read(&paths[4]));
    assert!(block_on(poll_once(fifth.as_mut())).is_none());
    let texture = pin!(source.read(Path::new("0/client/textures/sand.ktx2")));
    assert!(block_on(poll_once(texture)).is_some());
    // Dropping one reader lets the fifth read, the one read that waited for a permit; six began,
    // and five ended.
    let begun = source.loads.totals();
    assert_eq!((begun.begun, begun.ended, begun.waited), (6, 5, 0));
    held.pop();
    let read = block_on(poll_once(fifth.as_mut())).expect("a permit is free");
    assert!(read.is_ok());
    let ended = source.loads.totals();
    assert_eq!((ended.begun, ended.ended, ended.waited), (6, 6, 1));
    assert_eq!(ended.failed, 0);
}

/// What the gated loaders count: the loads that read their file, those under way, and the most
/// under way at once.
#[derive(Debug, Default)]
struct LoadCounts {
    started: AtomicUsize,
    running: AtomicUsize,
    peak: AtomicUsize,
}

/// A model loader that reads its file, counts itself, and waits for a pass of `gate` before it
/// ends.
#[derive(Debug, TypePath)]
struct GatedLoader {
    counts: Arc<LoadCounts>,
    gate: Arc<Semaphore>,
}

/// A texture loader, which reads its file.
#[derive(Debug, TypePath)]
struct TextureLoader;

#[derive(Debug, Asset, TypePath)]
struct Model;

#[derive(Debug, Asset, TypePath)]
struct Texture;

impl AssetLoader for GatedLoader {
    type Asset = Model;
    type Settings = ();
    type Error = io::Error;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        (): &(),
        _: &mut LoadContext<'_>,
    ) -> Result<Model, io::Error> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        let counts = &self.counts;
        counts.started.fetch_add(1, Ordering::SeqCst);
        let running = counts.running.fetch_add(1, Ordering::SeqCst) + 1;
        counts.peak.fetch_max(running, Ordering::SeqCst);
        let _pass = self.gate.acquire().await;
        counts.running.fetch_sub(1, Ordering::SeqCst);
        Ok(Model)
    }

    fn extensions(&self) -> &[&str] {
        &["glb"]
    }
}

impl AssetLoader for TextureLoader {
    type Asset = Texture;
    type Settings = ();
    type Error = io::Error;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        (): &(),
        _: &mut LoadContext<'_>,
    ) -> Result<Texture, io::Error> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        Ok(Texture)
    }

    fn extensions(&self) -> &[&str] {
        &["ktx2"]
    }
}

#[test]
fn bevy_keeps_a_models_reader_and_its_permit_for_the_whole_load() {
    let test_dir = TestDir::new();
    let names = ["a", "b", "c", "d", "e", "f", "g", "h", "i"];
    let counts = Arc::new(LoadCounts::default());
    let gate = Arc::new(Semaphore::new(0));
    let source = AssetSourceId::from(PackageAssets::NAME);
    let mut app = test_app::assets_with(source, models(&test_dir, &names).into_builder());
    app.init_asset::<Model>();
    app.init_asset::<Texture>();
    app.register_asset_loader(GatedLoader {
        counts: Arc::clone(&counts),
        gate: Arc::clone(&gate),
    });
    app.register_asset_loader(TextureLoader);
    app.finish();
    app.cleanup();
    let server = app.world().resource::<AssetServer>().clone();
    let path = |name: &str| format!("package://0/client/models/{name}.glb");
    let handles: Vec<Handle<Model>> = names.iter().map(|name| server.load(path(name))).collect();
    let started = || counts.started.load(Ordering::SeqCst);
    let mut updates = 0;
    while started() < 4 {
        app.update();
        updates += 1;
        assert!(updates < 100_000, "four loads start");
    }
    // Four loads wait in their loaders after reading: their readers hold every permit, so no
    // fifth of the nine starts; a texture, which takes none, loads beside them.
    let texture: Handle<Texture> = server.load("package://0/client/textures/sand.ktx2");
    let mut updates = 0;
    while !matches!(server.load_state(&texture), LoadState::Loaded) {
        app.update();
        updates += 1;
        assert!(updates < 100_000, "the texture loads");
    }
    for _ in 0..100 {
        app.update();
    }
    assert_eq!(started(), 4);
    // Let every loader end: each load that ends gives its permit to the next, so all nine load,
    // never more than four at once.
    gate.add_permits(names.len());
    let mut updates = 0;
    while !handles
        .iter()
        .all(|handle| matches!(server.load_state(handle), LoadState::Loaded))
    {
        app.update();
        updates += 1;
        assert!(updates < 100_000, "nine loads end");
    }
    let counted = [&counts.started, &counts.running, &counts.peak];
    assert_eq!(counted.map(|count| count.load(Ordering::SeqCst)), [9, 0, 4]);
}
