use bevy::ecs::query::With;
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Local, Query, Res, ResMut};
use campfire_sim::{EntityIndex, StableId};
use campfire_units::{Leader, LivingSpawns};

use crate::selection::Selection;

/// The units marked as selected, by the HUD's bars and rings and the view's flash, in stable id
/// order, each once: each the player selected, a selected leader as its living spawns
/// (02-engine-core.md, A member picks as its leader).
#[derive(Resource, Debug, Default)]
pub(crate) struct MarkedUnits(Vec<StableId>);

impl MarkedUnits {
    /// The marked units, in stable id order.
    pub(crate) fn units(&self) -> &[StableId] {
        &self.0
    }

    pub(crate) fn contains(&self, unit: StableId) -> bool {
        self.0.binary_search(&unit).is_ok()
    }

    /// Lists the units marked as selected, as the selection or a selected leader's spawns
    /// change; the list changes only as they do.
    pub(crate) fn mark_selected(
        (selection, index): (Res<'_, Selection>, Res<'_, EntityIndex>),
        leaders: Query<'_, '_, &LivingSpawns, With<Leader>>,
        mut marked: ResMut<'_, Self>,
        mut now: Local<'_, Vec<StableId>>,
    ) {
        now.clear();
        for &unit in selection.get() {
            match index.get(unit).and_then(|unit| leaders.get(unit).ok()) {
                Some(spawns) => now.extend(spawns.iter()),
                None => now.push(unit),
            }
        }
        now.sort_unstable();
        now.dedup();
        if marked.0 != *now {
            marked.0.clone_from(&now);
        }
    }
}
