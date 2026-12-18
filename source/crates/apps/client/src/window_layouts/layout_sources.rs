use bevy::asset::{AssetPath, AssetServer, Handle};
use bevy::image::Image;
use bevy::math::Rect;
use bevy::ui::widget::{ImageNode, NodeImageMode};
use campfire_client_files::PanelIcon;
use campfire_package::{PackageHeader, ShownText, Texts};
use campfire_values::{PackageIndex, PackagePath, TextId};
use tracing::error;

use crate::client_packages::ClientPackages;
use crate::view::package_source::PackageAssets;

/// What a window's look reads its images and its texts from: the mode's own package's textures,
/// and the text of its packages, `mode` the mode's own header, which names its package and its
/// language.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LayoutSources<'a> {
    pub(crate) assets: &'a AssetServer,
    pub(crate) texts: &'a Texts,
    pub(crate) mode: &'a PackageHeader,
}

impl<'a> LayoutSources<'a> {
    /// The sources of the mode `packages` play, its images loaded by `assets`.
    pub(crate) fn of(packages: &'a ClientPackages, assets: &'a AssetServer) -> Self {
        Self {
            assets,
            texts: &packages.texts,
            mode: &packages.packages.mode().package.header,
        }
    }

    /// The image of `icon`, of the mode's own package, drawn in `mode`.
    pub(crate) fn image(self, icon: &PanelIcon, mode: NodeImageMode) -> ImageNode {
        let path = PackageAssets::asset_path(PackageIndex::MODE, &icon.texture);
        let image: Handle<Image> = self.assets.load(AssetPath::from(path));
        let [left, top, right, bottom] = icon.rect.edges().map(f32::from);
        ImageNode {
            image,
            rect: Some(Rect::new(left, top, right, bottom)),
            image_mode: mode,
            ..ImageNode::default()
        }
    }

    /// The whole image at `path` of the mode's own package.
    pub(crate) fn picture(self, path: &PackagePath) -> ImageNode {
        let path = PackageAssets::asset_path(PackageIndex::MODE, path);
        ImageNode::new(self.assets.load(AssetPath::from(path)))
    }

    /// The mode's own text `id`; none, logged, for one the package lacks.
    pub(crate) fn text(self, id: &TextId) -> String {
        let mut text = String::new();
        self.write(id, &[], &mut text);
        text
    }

    /// Appends to `out` the mode's own text `id`, each of its variables the number `args` gives
    /// it by its name; nothing, logged, for one the package lacks or whose variables `args` do
    /// not give.
    pub(crate) fn write(self, id: &TextId, args: &[(&str, i64)], out: &mut String) {
        if !self.texts.write(ShownText::own(self.mode, id), args, out) {
            error!(id = %id, "a window's text is none of the mode's");
        }
    }
}
