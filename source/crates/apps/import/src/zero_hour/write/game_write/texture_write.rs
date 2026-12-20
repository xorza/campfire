use std::collections::BTreeMap;

use bevy_math::UVec2;
use campfire_package_disk::PackageWriter;
use campfire_values::PackagePath;

use crate::texture::sky_cube::SkyCube;
use crate::texture::texture_file::TextureFile;
use crate::texture::texture_kind::TextureKind;
use crate::texture::tga_file::TgaAlpha;
use crate::zero_hour::archive_path::ArchivePath;
use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::ini::terrain_ini::TerrainIni;
use crate::zero_hour::format::map::terrain::TextureClass;
use crate::zero_hour::install::Install;
use crate::zero_hour::install::art_paths::ArtPaths;
use crate::zero_hour::install::game_path;
use crate::zero_hour::map::terrain_atlas::PackageTexture;

/// The textures a write converts to KTX2: those of the terrain, each written once as the maps
/// read it, with its size, and then each other one a model, an effect or the panel draws, which
/// no other file of the install joins.
#[derive(Debug)]
pub(super) struct TextureWrite<'r> {
    install: &'r Install,
    art: ArtPaths<'r>,
    /// Each terrain texture written, by its path, with its size.
    terrain: BTreeMap<ArchivePath, UVec2>,
}

impl<'r> TextureWrite<'r> {
    pub(super) const fn new(install: &'r Install, art: ArtPaths<'r>) -> Self {
        Self {
            install,
            art,
            terrain: BTreeMap::new(),
        }
    }

    /// Each terrain texture it wrote.
    pub(super) fn terrain(&self) -> impl Iterator<Item = &ArchivePath> {
        self.terrain.keys()
    }

    /// The texture of `class`: the TGA `Art\Terrain\` holds by the name its terrain type of
    /// `types` gives, as `readTexClass` opens it, written to `writer` once with its size; none
    /// for a class no type names, or a TGA the install lacks.
    pub(super) fn of_class(
        &mut self,
        writer: &mut PackageWriter,
        class: &TextureClass,
        types: &TerrainIni,
    ) -> Result<Option<PackageTexture>, ZeroHourError> {
        let Some(file) = types.texture(&class.name) else {
            return Ok(None);
        };
        let path = ArchivePath::of(&format!("art\\terrain\\{file}"));
        if path.extension() != Some("tga") || !self.install.contains(&path) {
            return Ok(None);
        }
        self.terrain_texture(writer, path).map(Some)
    }

    /// The texture of a road type, of the file `name` its `Texture` gives, as the game's asset
    /// manager finds it: its DDS, else its TGA, in `Art\Textures\` of the language's directory,
    /// then of the archives' (09-zero-hour.md, A road's type is `Roads.ini`'s), written to
    /// `writer` once with its size; none for one no archive holds.
    pub(super) fn of_road(
        &mut self,
        writer: &mut PackageWriter,
        name: &str,
    ) -> Result<Option<PackageTexture>, ZeroHourError> {
        let Some(path) = self.art.texture(name) else {
            return Ok(None);
        };
        self.terrain_texture(writer, path).map(Some)
    }

    /// The terrain's texture at `path`, read, converted and written to `writer` once, as its map
    /// holds each it wrote, so no texture waits in memory for the rest.
    fn terrain_texture(
        &mut self,
        writer: &mut PackageWriter,
        path: ArchivePath,
    ) -> Result<PackageTexture, ZeroHourError> {
        let to = game_path::texture(&path)?;
        if let Some(&size) = self.terrain.get(&path) {
            return Ok(PackageTexture { path: to, size });
        }
        let bytes = self.install.read(&path)?;
        let texture = Self::read(&path, &bytes)?;
        let size = texture.size();
        writer.write(to.clone(), &texture.ktx2())?;
        self.terrain.insert(path, size);
        Ok(PackageTexture { path: to, size })
    }

    /// Writes to `writer` each texture of `files` at its path, converted to KTX2, but a terrain
    /// texture, which the maps' write wrote already.
    pub(super) fn write_rest(
        &self,
        writer: &mut PackageWriter,
        files: BTreeMap<PackagePath, ArchivePath>,
    ) -> Result<(), ZeroHourError> {
        for (to, path) in files {
            if !self.terrain.contains_key(&path) {
                let bytes = self.install.read(&path)?;
                let texture = Self::read(&path, &bytes)?;
                writer.write(to, &texture.ktx2())?;
            }
        }
        Ok(())
    }

    /// The cube of the sky of the pictures at `paths`, as `SkyCube::of` takes them; none of pictures
    /// no cube holds.
    pub(super) fn sky(&self, paths: &[ArchivePath; 5]) -> Result<Option<SkyCube>, ZeroHourError> {
        let files =
            (paths.iter().map(|path| self.install.read(path))).collect::<Result<Vec<_>, _>>()?;
        let mut pictures = Vec::with_capacity(files.len());
        for (path, bytes) in paths.iter().zip(&files) {
            let TextureFile::Dds(picture) = Self::read(path, bytes)? else {
                return Ok(None);
            };
            pictures.push(picture);
        }
        let pictures = pictures.try_into().expect("a sky's five pictures");
        Ok(SkyCube::of(&pictures))
    }

    /// Where each texture of `drawn` goes in the package, each once; an error for two that go to
    /// one file, as an `x.dds` and an `x.tga` of one directory would.
    pub(super) fn files(
        drawn: impl IntoIterator<Item = ArchivePath>,
    ) -> Result<BTreeMap<PackagePath, ArchivePath>, ZeroHourError> {
        let mut files = BTreeMap::<PackagePath, ArchivePath>::new();
        for path in drawn {
            let to = game_path::texture(&path)?;
            match files.get(&to) {
                Some(first) if *first == path => {}
                Some(first) => {
                    return Err(ZeroHourError::TextureClash {
                        first: first.clone(),
                        second: path,
                    });
                }
                None => {
                    files.insert(to, path);
                }
            }
        }
        Ok(files)
    }

    /// The texture `bytes` hold, of the kind of `path`, which a model, the terrain or an effect
    /// draws; Zero Hour's loader keeps a texel's alpha whatever the header counts.
    fn read<'b>(path: &ArchivePath, bytes: &'b [u8]) -> Result<TextureFile<'b>, ZeroHourError> {
        let kind = path
            .extension()
            .and_then(TextureKind::of)
            .expect("a drawn texture is DDS or TGA");
        TextureFile::read(kind, bytes, TgaAlpha::Always).map_err(|error| ZeroHourError::Texture {
            path: path.clone(),
            error,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_drawn_texture_goes_once_and_two_that_share_a_file_clash() {
        // A texture drawn twice goes once; a DDS and a TGA of one name in one directory both go to
        // `x.ktx2`, which the import refuses, naming both.
        let path = ArchivePath::of;
        let files =
            TextureWrite::files([path("art\\a.dds"), path("art\\b.tga"), path("art\\a.dds")])
                .unwrap();
        let at = |text: &str| PackagePath::parse(text).unwrap();
        assert_eq!(
            files.into_iter().collect::<Vec<_>>(),
            [
                (at("client/textures/art/a.ktx2"), path("art\\a.dds")),
                (at("client/textures/art/b.ktx2"), path("art\\b.tga")),
            ]
        );
        let clash = TextureWrite::files([path("art\\x.dds"), path("art\\x.tga")]).unwrap_err();
        assert!(matches!(
            clash,
            ZeroHourError::TextureClash { first, second }
                if first == path("art\\x.dds") && second == path("art\\x.tga")
        ));
    }
}
