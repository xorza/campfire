use bevy::ecs::resource::Resource;
use campfire_client_files::{IdleWorkers, SelectingFile};
use campfire_names::{Filter, TagNames, UnknownName};
use campfire_values::{TagFilterData, TagSet};

use crate::input_map::{Act, InputMap};
use crate::selection_keys::own_units::OwnUnit;

/// The sets the selection's keys take, as the mode's selecting file names them with their filters
/// resolved against the match's tags: none of each until the match's names come, or for a file
/// that names a tag the match lacks (selection-and-camera.md, The mode names what each key takes).
#[derive(Resource, Debug, Default)]
pub(crate) struct SelectionSets {
    army: Option<Filter>,
    aircraft: Option<Filter>,
    workers: Option<Filter>,
    heroes: Option<Filter>,
    bases: Box<[Filter]>,
}

/// A set of the player's units a key takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UnitSet {
    Army,
    Aircraft,
    Workers,
    Heroes,
}

impl SelectionSets {
    /// The sets `file` names, its filters resolved against `tags`; an error for a tag the match
    /// lacks.
    pub(crate) fn resolve(file: &SelectingFile, tags: &TagNames) -> Result<Self, UnknownName> {
        let resolve = |filter: &TagFilterData| Filter::resolve(filter.filter(), tags);
        let one = |filter: &Option<TagFilterData>| filter.as_ref().map(resolve).transpose();
        Ok(Self {
            army: one(&file.army)?,
            aircraft: one(&file.aircraft)?,
            workers: one(&file.workers)?,
            heroes: one(&file.heroes)?,
            bases: file.bases.iter().map(resolve).collect::<Result<_, _>>()?,
        })
    }

    /// The filter of `set`; none for a set the file leaves out.
    pub(crate) const fn of(&self, set: UnitSet) -> Option<Filter> {
        match set {
            UnitSet::Army => self.army,
            UnitSet::Aircraft => self.aircraft,
            UnitSet::Workers => self.workers,
            UnitSet::Heroes => self.heroes,
        }
    }

    /// Whether `set` takes a unit of type tags `tags`; none for a set the file leaves out.
    pub(crate) fn takes(&self, set: UnitSet, tags: TagSet) -> bool {
        self.of(set).is_some_and(|filter| filter.selects_tags(tags))
    }

    /// Whether `unit` is an idle worker.
    pub(crate) fn is_idle_worker(&self, unit: &OwnUnit) -> bool {
        unit.idle && self.takes(UnitSet::Workers, unit.tags)
    }

    /// The tier of the bases that takes a unit of type tags `tags`, the first on top; none for a
    /// unit of no base.
    pub(crate) fn base_tier(&self, tags: TagSet) -> Option<usize> {
        self.bases
            .iter()
            .position(|filter| filter.selects_tags(tags))
    }

    /// The acts `input` gives a chord, and the idle workers' button `button` shows, whose set it
    /// leaves out, which then do nothing, in the order of `Act`.
    pub(crate) fn unset(&self, input: &InputMap, button: IdleWorkers) -> Vec<Act> {
        let acts = [
            (Act::SelectArmy, self.army.is_some()),
            (Act::SelectAircraft, self.aircraft.is_some()),
            (Act::NextWorker, self.workers.is_some()),
            (Act::PreviousWorker, self.workers.is_some()),
            (Act::IdleWorker, self.workers.is_some()),
            (Act::SelectHero, self.heroes.is_some()),
            (Act::ViewBase, !self.bases.is_empty()),
        ];
        let shown =
            |act| input.is_bound(act) || (act == Act::IdleWorker && button == IdleWorkers::Counted);
        acts.into_iter()
            .filter(|&(act, set)| !set && shown(act))
            .map(|(act, _)| act)
            .collect()
    }
}
