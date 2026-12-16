use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use crate::zero_hour::error::ZeroHourError;
use crate::zero_hour::format::ini::roads_ini::RoadsIni;
use crate::zero_hour::format::map::map_object::MapObject;
use crate::zero_hour::looks::model_assets::ModelAssets;
use crate::zero_hour::map::bridge_model::BridgeModel;

/// The models of the maps' drawn bridges, each loaded once, by its name in lowercase, none for one
/// `W3DBridge::load` would fail to load: an entry for each model `Roads.ini`'s bridges name at
/// most.
#[derive(Debug, Default)]
pub(crate) struct BridgeModels {
    models: BTreeMap<String, Option<BridgeModel>>,
}

impl BridgeModels {
    /// Loads the model of the template of each object of `objects` that starts a drawn bridge,
    /// where `roads` holds its template, of `assets`, for `get` to give.
    pub(crate) fn load(
        &mut self,
        objects: &[MapObject],
        roads: &RoadsIni,
        assets: &mut ModelAssets<'_>,
    ) -> Result<(), ZeroHourError> {
        for object in objects.iter().filter(|object| object.is_bridge_start()) {
            let Some(bridge) = roads.bridge(&object.template) else {
                continue;
            };
            if let Entry::Vacant(new) = self.models.entry(bridge.model.to_ascii_lowercase()) {
                let model = BridgeModel::load(new.key(), assets)?;
                new.insert(model);
            }
        }
        Ok(())
    }

    /// The model `name`, which `load` loaded; none for one that failed to load or was not
    /// loaded.
    pub(crate) fn get(&self, name: &str) -> Option<&BridgeModel> {
        self.models.get(&name.to_ascii_lowercase())?.as_ref()
    }
}
