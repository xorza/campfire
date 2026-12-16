use std::collections::{BTreeMap, BTreeSet};

use campfire_values::PackagePath;

use crate::gltf::model_bounds::ModelBounds;
use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::install::game_path;
use crate::zero_hour::looks::animation_import::{AnimationEnds, ConvertedAnimation};
use crate::zero_hour::looks::converted_models::{ConvertedFile, ConvertedModel, ConvertedModels};
use crate::zero_hour::looks::model_assets::ModelAssets;
use crate::zero_hour::looks::model_import::{Converted, ModelImport};
use crate::zero_hour::looks::model_nodes::ModelNodes;
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::loss_log::LossLog;
use crate::zero_hour::loss::skipped_model::{SkipReason, SkippedModel};

/// What a model the objects name gives their looks: the nodes its looks read and the bounds its
/// looks' tops are measured from; nothing, as it draws nothing, as a `NULL` or a collision box;
/// or nothing, as the package lacks it, which the report names.
#[derive(Debug)]
pub(crate) enum NamedModel {
    Nodes {
        nodes: ModelNodes,
        bounds: ModelBounds,
    },
    Nothing,
    Skipped,
}

/// What converts a model or an animation and holds its file for the write: the assets it reads,
/// what each model named so far gives its looks, and the files converted.
#[derive(Debug)]
pub(super) struct Converter<'i> {
    pub(super) assets: ModelAssets<'i>,
    /// What each model named gives its looks, by its name in lowercase.
    written: BTreeMap<String, NamedModel>,
    /// The path of each model it converted moved.
    moved: BTreeSet<PackagePath>,
    /// Each model and animation converted, which the import writes once it knows a look draws
    /// it.
    converted: ConvertedModels,
}

/// What a converter leaves as its stage ends: the files it converted, and the assets it read
/// them of, which a later stage reads again with no read of the install.
#[derive(Debug)]
pub(crate) struct ConvertedFiles<'i> {
    pub(crate) converted: ConvertedModels,
    pub(crate) assets: ModelAssets<'i>,
}

impl<'i> Converter<'i> {
    pub(super) const fn new(assets: ModelAssets<'i>) -> Self {
        Self {
            assets,
            written: BTreeMap::new(),
            moved: BTreeSet::new(),
            converted: ConvertedModels::new(),
        }
    }

    /// The files it converted, and the assets it read, its stage over.
    pub(super) fn into_converted(self) -> ConvertedFiles<'i> {
        ConvertedFiles {
            converted: self.converted,
            assets: self.assets,
        }
    }

    /// What the model `name`, in lowercase, gives its looks, which it converts the first time it
    /// is named, `losses` gaining one the package lacks.
    pub(super) fn model(
        &mut self,
        name: &str,
        losses: &mut LossLog,
    ) -> Result<&NamedModel, ZeroHourError> {
        if !self.written.contains_key(name) {
            let written = self.convert(name, losses)?;
            self.written.insert(name.to_owned(), written);
        }
        Ok(&self.written[name])
    }

    /// The path of the model `name`, in lowercase, moved `by` meters along its `x`, which it
    /// converts again and keeps the first time it is named so, as a fence's look moves back to
    /// the middle of its line (09-zero-hour.md, A fence is a line); its own path for no move. The
    /// model converts as `model` converted it.
    pub(super) fn moved(&mut self, name: &str, by: f32) -> Result<PackagePath, ZeroHourError> {
        if by == 0.0 {
            return Ok(game_path::model(name)?);
        }
        let path = game_path::model(&format!("{name}@x{by}"))?;
        if self.moved.insert(path.clone()) {
            let Converted::Model(mut import) = ModelImport::convert(name, &mut self.assets)? else {
                unreachable!("a model converts alike each time");
            };
            import.glb.moved([by, 0.0, 0.0]);
            let converted = ConvertedModel {
                glb: import.glb.encode(),
                textures: import.textures,
                missing_textures: import.missing_textures.into_iter().collect(),
            };
            self.converted
                .hold(path.clone(), ConvertedFile::Model(converted));
        }
        Ok(path)
    }

    /// Converts the animation `name` and keeps its file; its poses at its ends when it converted,
    /// and `losses` gaining one the package lacks.
    pub(super) fn animation(
        &mut self,
        name: &str,
        losses: &mut LossLog,
    ) -> Result<Option<AnimationEnds>, ZeroHourError> {
        match ConvertedAnimation::of(name, &mut self.assets)? {
            ConvertedAnimation::Glb { glb, ends } => {
                let file = ConvertedFile::Animation(glb.encode());
                self.converted.hold(game_path::animation(name)?, file);
                Ok(Some(ends))
            }
            ConvertedAnimation::Dropped(cause) => {
                losses.drop(Dropped::of(name, cause));
                Ok(None)
            }
        }
    }

    /// Converts the model `name` and keeps its file; what it gives its looks, `losses` gaining a
    /// model the package lacks.
    fn convert(&mut self, name: &str, losses: &mut LossLog) -> Result<NamedModel, ZeroHourError> {
        let reason = match ModelImport::convert(name, &mut self.assets)? {
            Converted::Model(import) => {
                let bounds = ModelBounds::of(import.glb.document());
                let converted = ConvertedModel {
                    glb: import.glb.encode(),
                    textures: import.textures,
                    missing_textures: import.missing_textures.into_iter().collect(),
                };
                let file = ConvertedFile::Model(converted);
                self.converted.hold(game_path::model(name)?, file);
                for name in import.aggregates {
                    losses.drop(SkippedModel {
                        name,
                        reason: SkipReason::Aggregate,
                    });
                }
                return Ok(NamedModel::Nodes {
                    nodes: import.nodes,
                    bounds,
                });
            }
            Converted::Nothing => return Ok(NamedModel::Nothing),
            Converted::Emitter => SkipReason::Emitter,
            Converted::Missing => SkipReason::Missing,
        };
        losses.drop(SkippedModel {
            name: name.to_owned(),
            reason,
        });
        Ok(NamedModel::Skipped)
    }
}

#[cfg(test)]
mod tests {
    use campfire_store::internals::TestDir;

    use super::*;
    use crate::zero_hour::install::Install;
    use crate::zero_hour::install::samples::fixture;

    #[test]
    fn a_moved_model_converts_once_moved_and_no_move_is_its_own() {
        let test_dir = TestDir::new();
        fixture(&test_dir);
        let install = Install::open(&test_dir.path("zh")).unwrap();
        let mut converter = Converter::new(ModelAssets::new(&install));
        let path = converter.moved("tank", -2.5).unwrap();
        assert_eq!(path.as_str(), "client/models/tank@x-2.5.glb");
        assert_eq!(converter.moved("tank", -2.5).unwrap(), path);
        assert_eq!(
            converter.moved("tank", 0.0).unwrap(),
            game_path::model("tank").unwrap()
        );
        let mut converted = converter.into_converted();
        let Ok(Converted::Model(mut tank)) = ModelImport::convert("tank", &mut converted.assets)
        else {
            panic!("the tank converts");
        };
        tank.glb.moved([-2.5, 0.0, 0.0]);
        let Some(ConvertedFile::Model(moved)) = converted.converted.take(&path) else {
            panic!("the moved tank is held");
        };
        assert_eq!(moved.glb, tank.glb.encode());
        assert_eq!(converted.converted.take(&path), None);
        assert_eq!(
            converted.converted.take(&game_path::model("tank").unwrap()),
            None
        );
    }
}
