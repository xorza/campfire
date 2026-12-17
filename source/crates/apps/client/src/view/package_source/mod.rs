use std::fmt;
use std::future::ready;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Instant;

use async_lock::{Semaphore, SemaphoreGuard};
use bevy::asset::io::{
    AssetReader, AssetReaderError, AssetReaderFuture, AssetSourceBuilder, PathStream, Reader,
    ReaderNotSeekableError, STACK_FUTURE_SIZE, SeekableReader, StackFuture, VecReader,
};
use bevy::asset::{AssetPath, AssetServer, Handle, RenderAssetUsages};
use bevy::image::{Image, ImageLoaderSettings, ImageSampler};
use bevy::tasks::ConditionalSendFuture;
use bevy::tasks::futures_lite::AsyncRead;
use campfire_common::ErrorReport;
use campfire_package::ModeRead;
use campfire_package_format::{ContentError, PackageReader};
use campfire_values::{PackageIndex, PackagePath};
use tracing::error;

use crate::view::package_source::package_loads::PackageLoads;

pub(crate) mod package_loads;

/// The mode's packages as a Bevy asset source: a path is a package's place among them, the
/// mode's 0, then its path in that package, as `0/client/models/tank.glb`, so a model's textures
/// resolve by their paths beside it. Each read goes through the package's reader, which checks
/// the bytes against the package's index; Bevy runs it on its IO pool, not the frame's thread.
///
/// At most `MODELS_AT_ONCE` glTF models load at a time (02-engine-core.md, At most four glTF loads
/// at a time): a model's read waits for a permit, which its reader holds until the asset server
/// drops it after the load. Bevy's glTF loader waits on a task scope, and its thread runs the next
/// queued load inside that wait, so with no bound the loads nest as deep as there are models (Bevy
/// #21954); a load that waits for a permit yields instead. No model's load waits on another
/// model's, which would hold every permit and wait forever once four did: Bevy's glTF loader loads
/// its textures apart and reads a `.gltf`'s buffers, which are no models.
///
/// The asset server holds the one source, so it owns its permits plainly, and a read borrows its
/// permit from it; each package's reader is the one its package holds. The source counts its
/// reads into `loads`, which the window's vitals share.
#[derive(Debug)]
pub(crate) struct PackageAssets {
    /// By place.
    packages: Vec<Arc<PackageReader>>,
    models: Semaphore,
    loads: Arc<PackageLoads>,
}

/// A file's bytes, and the permit of a model's load, which ends as the asset server drops it.
struct HeldReader<'a> {
    bytes: VecReader,
    permit: Option<SemaphoreGuard<'a>>,
}

/// The models that load at once.
const MODELS_AT_ONCE: usize = 4;

impl PackageAssets {
    /// The source's name, which an asset path of it names.
    pub(crate) const NAME: &'static str = "package";

    /// The source of `mode`'s packages, which counts its reads into `loads`.
    pub(crate) fn of(mode: &ModeRead, loads: Arc<PackageLoads>) -> Self {
        Self::new(Self::readers(mode), loads)
    }

    /// The reader of each of `mode`'s packages, by place.
    pub(crate) fn readers(mode: &ModeRead) -> impl Iterator<Item = Arc<PackageReader>> {
        (mode.packages()).map(|view| Arc::clone(&view.package.files))
    }

    fn new(
        packages: impl IntoIterator<Item = Arc<PackageReader>>,
        loads: Arc<PackageLoads>,
    ) -> Self {
        Self {
            packages: packages.into_iter().collect(),
            models: Semaphore::new(MODELS_AT_ONCE),
            loads,
        }
    }

    /// The builder of the asset source it is, which Bevy's asset plugin builds once.
    pub(crate) fn into_builder(self) -> AssetSourceBuilder {
        let mut source = Some(self);
        AssetSourceBuilder::new(move || {
            Box::new(
                source
                    .take()
                    .expect("an asset source builds its reader once"),
            )
        })
    }

    /// Whether the file at `path` is a glTF model, whose load holds a permit.
    fn is_model(path: &Path) -> bool {
        path.extension()
            .is_some_and(|extension| extension == "glb" || extension == "gltf")
    }

    /// The handle of the mode package's texture at `path`, sampled by `sampler`, its load
    /// started, for the GPU alone, as nothing reads a drawn texture's texels.
    pub(crate) fn mode_texture(
        assets: &AssetServer,
        path: &PackagePath,
        sampler: ImageSampler,
    ) -> Handle<Image> {
        let path = Self::asset_path(PackageIndex::MODE, path);
        assets
            .load_builder()
            .with_settings(move |settings: &mut ImageLoaderSettings| {
                settings.asset_usage = RenderAssetUsages::RENDER_WORLD;
                settings.sampler = sampler.clone();
            })
            .load(AssetPath::from(path))
    }

    /// The asset path of the file at `path` in the package at `place`.
    pub(crate) fn asset_path(place: PackageIndex, path: &PackagePath) -> String {
        let place = place.get();
        format!("{}://{place}/{}", Self::NAME, path.as_str())
    }

    /// The bytes of the file at `path`, a package's place then its path there; not found for a
    /// path of no package or of no file.
    fn read_bytes(&self, path: &Path) -> Result<Vec<u8>, AssetReaderError> {
        let missing = || AssetReaderError::NotFound(path.to_owned());
        let mut names = path.components().map(|component| match component {
            Component::Normal(name) => name.to_str(),
            _ => None,
        });
        let place = names
            .next()
            .flatten()
            .and_then(|place| place.parse::<usize>().ok());
        let package = place
            .and_then(|place| self.packages.get(place))
            .ok_or_else(missing)?;
        let rest: Option<Vec<&str>> = names.collect();
        let file = rest
            .and_then(|names| PackagePath::parse(&names.join("/")))
            .ok_or_else(missing)?;
        package.read_file(&file).map_err(|problem| match problem {
            ContentError::Missing { .. } => missing(),
            problem => {
                error!(path = %path.display(), error = %ErrorReport::of(&problem), "a package's asset does not read");
                AssetReaderError::Io(Arc::new(io::Error::other(problem)))
            }
        })
    }
}

impl AssetReader for PackageAssets {
    fn read<'a>(&'a self, path: &'a Path) -> impl AssetReaderFuture<Value: Reader + 'a> {
        async move {
            self.loads.begin();
            let permit = if Self::is_model(path) {
                let held = self.models.try_acquire();
                Some(if let Some(permit) = held {
                    permit
                } else {
                    let start = Instant::now();
                    let permit = self.models.acquire().await;
                    self.loads.waited(start.elapsed());
                    permit
                })
            } else {
                None
            };
            let bytes = self.read_bytes(path);
            self.loads.end(bytes.is_err());
            Ok(HeldReader {
                bytes: VecReader::new(bytes?),
                permit,
            })
        }
    }

    // A package holds no Bevy meta files: every asset loads by its loader's defaults.
    fn read_meta<'a>(&'a self, path: &'a Path) -> impl AssetReaderFuture<Value: Reader + 'a> {
        ready(Err::<VecReader, _>(AssetReaderError::NotFound(
            path.to_owned(),
        )))
    }

    fn read_directory<'a>(
        &'a self,
        path: &'a Path,
    ) -> impl ConditionalSendFuture<Output = Result<Box<PathStream>, AssetReaderError>> {
        ready(Err(AssetReaderError::NotFound(PathBuf::from(path))))
    }

    fn is_directory<'a>(
        &'a self,
        _: &'a Path,
    ) -> impl ConditionalSendFuture<Output = Result<bool, AssetReaderError>> {
        ready(Ok(false))
    }
}

impl AsyncRead for HeldReader<'_> {
    fn poll_read(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buf: &mut [u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.get_mut().bytes).poll_read(context, buf)
    }
}

impl Reader for HeldReader<'_> {
    fn read_to_end<'a>(
        &'a mut self,
        buf: &'a mut Vec<u8>,
    ) -> StackFuture<'a, io::Result<usize>, STACK_FUTURE_SIZE> {
        self.bytes.read_to_end(buf)
    }

    fn seekable(&mut self) -> Result<&mut dyn SeekableReader, ReaderNotSeekableError> {
        self.bytes.seekable()
    }
}

impl fmt::Debug for HeldReader<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HeldReader")
            .field("bytes", &self.bytes.bytes.len())
            .field("permit", &self.permit.is_some())
            .finish()
    }
}

#[cfg(test)]
pub(crate) mod reach_in {
    use campfire_package_disk::{PackageDir, PackageWriter};
    use campfire_package_format::PackageReader;
    use campfire_store::internals::TestDir;
    use campfire_values::PackagePath;

    /// The package `dir` of `scratch`, written with `files`, as its client reads it.
    pub(crate) fn package(test_dir: &TestDir, dir: &str, files: &[(&str, &[u8])]) -> PackageReader {
        let mut writer = PackageWriter::create(&test_dir.path(dir)).unwrap();
        for (path, bytes) in files {
            writer
                .write(PackagePath::parse(path).unwrap(), bytes)
                .unwrap();
        }
        writer.finish().unwrap();
        PackageDir::new(test_dir.path(dir))
            .files()
            .unwrap()
            .into_reader()
    }
}

#[cfg(test)]
mod tests;
