//! The shader cache a test of a material's shader composes and validates it in.

use bevy::app::{App, Plugins};
use bevy::asset::{AssetId, Assets, uuid::Uuid};
use bevy::shader::{Shader, ShaderCache, ShaderCacheError, ShaderCacheSource, ShaderDefVal};
use naga::Module;
use naga::front::wgsl;
use naga::valid::{Capabilities, ValidationFlags, Validator};

use crate::test_app;

/// An app of the default plugins with no render backend, and of those a shader's material needs,
/// as a UI material's plugin loads the UI's vertex output, whose plugins load Bevy's shader modules
/// on its IO pool, and a cache of the modules loaded, as the renderer's holds them, whose WGSL
/// `naga` validates, as wgpu does.
pub(crate) struct Shaders {
    app: App,
    cache: ShaderCache<Module, ()>,
}

impl Shaders {
    /// The most frames the app runs for Bevy's shader modules to load.
    const LOAD_FRAMES: usize = 1000;

    pub(crate) fn new<M>(plugins: impl Plugins<M>) -> Self {
        let mut app = test_app::headless();
        app.add_plugins(plugins);
        app.finish();
        app.cleanup();
        let cache = ShaderCache::new((), |(), source, _| {
            let ShaderCacheSource::Wgsl(text) = source else {
                return Err(ShaderCacheError::CreateShaderModule("no WGSL".to_owned()));
            };
            let failed = ShaderCacheError::CreateShaderModule;
            let module =
                wgsl::parse_str(&text).map_err(|error| failed(error.emit_to_string(&text)))?;
            Validator::new(ValidationFlags::all(), Capabilities::all())
                .validate(&module)
                .map_err(|error| failed(error.emit_to_string(&text)))?;
            Ok(module)
        });
        Self { app, cache }
    }

    /// Composes `source` as a material's shader of the path `path`, of the id `at`, with `defs`:
    /// while one of its imports has not loaded, the app runs a frame more and the cache takes
    /// the modules loaded since.
    pub(crate) fn compose(
        &mut self,
        at: u128,
        source: &str,
        path: &str,
        defs: &[ShaderDefVal],
    ) -> Result<(), ShaderCacheError> {
        let id = AssetId::Uuid {
            uuid: Uuid::from_u128(at),
        };
        self.cache
            .set_shader(id, Shader::from_wesl(source.to_owned(), path.to_owned()));
        for _ in 0..Self::LOAD_FRAMES {
            match self.cache.get(0, id, defs) {
                Err(ShaderCacheError::ShaderImportNotYetAvailable) => {
                    self.app.update();
                    for (loaded, shader) in self.app.world().resource::<Assets<Shader>>().iter() {
                        self.cache.set_shader(loaded, shader.clone());
                    }
                }
                composed => return composed.map(drop),
            }
        }
        panic!(
            "Bevy's shader modules load within {} frames",
            Self::LOAD_FRAMES
        );
    }
}
