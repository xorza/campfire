use std::fmt;

use bevy::ecs::message::MessageWriter;
use bevy::ecs::system::{Res, ResMut, SystemParam};
use campfire_sim::StableId;

use crate::selection::mob_leaders::MobLeaders;
use crate::selection::{Selection, SelectionVoice};
use crate::selection_keys::own_units::{OwnUnit, OwnUnits};
use crate::selection_keys::selection_sets::{SelectionSets, UnitSet};
use crate::view::camera_rig::CameraRig;

/// What the keys that take one unit read and change: the player's own units, the mode's sets, the
/// selection and its voice, the camera, and the mobs' leaders (selection-and-camera.md, Next and previous go by
/// stable id; selection-and-camera.md, The hero and the base).
#[derive(SystemParam)]
pub(crate) struct KeyTargets<'w, 's> {
    units: OwnUnits<'w, 's>,
    sets: Res<'w, SelectionSets>,
    selection: ResMut<'w, Selection>,
    voices: MessageWriter<'w, SelectionVoice>,
    rig: ResMut<'w, CameraRig>,
    leaders: MobLeaders<'w, 's>,
}

/// Which way a key steps through the player's units by stable id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StepWay {
    Next,
    Previous,
}

/// The units a key that steps takes: those that walk, or the workers, walking or not, each not
/// riding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Steps {
    Walkers,
    Workers,
}

impl KeyTargets<'_, '_> {
    /// Selects the unit of `steps` after the selection's first, `way`, wrapping, or the first of
    /// that way with nothing selected.
    pub(crate) fn step(&mut self, steps: Steps, way: StepWay) {
        let sets = &self.sets;
        let takes = |unit: &OwnUnit| {
            let of = match steps {
                Steps::Walkers => unit.walks,
                Steps::Workers => sets.takes(UnitSet::Workers, unit.tags),
            };
            of && unit.rides.is_none()
        };
        let from = self.selection.get().first().copied();
        let units = self.units.iter().filter(takes);
        if let Some(unit) = step(units.filter_map(|unit| self.selected_as(unit)), from, way) {
            self.take_one(unit);
        }
    }

    /// Selects the idle worker after the one unit selected, wrapping, or the first with another
    /// selection (selection-and-camera.md, The idle worker key and button take the next idle
    /// worker).
    pub(crate) fn idle_worker(&mut self) {
        let from = match self.selection.get() {
            &[one] => Some(one),
            _ => None,
        };
        let sets = &self.sets;
        let idle = self.units.iter().filter(|unit| sets.is_idle_worker(unit));
        let idle = idle.filter_map(|unit| self.selected_as(unit));
        if let Some(unit) = step(idle, from, StepWay::Next) {
            self.take_one(unit);
        }
    }

    /// Selects the hero of the least stable id.
    pub(crate) fn hero(&mut self) {
        let sets = &self.sets;
        let heroes = self
            .units
            .iter()
            .filter(|unit| sets.takes(UnitSet::Heroes, unit.tags));
        let hero = heroes.min_by_key(|unit| unit.id);
        if let Some(unit) = hero.and_then(|hero| self.selected_as(hero)) {
            self.take_one(unit);
        }
    }

    /// Looks at the unit of the least stable id of the bases' first tier that holds one, and
    /// leaves the selection.
    pub(crate) fn base(&mut self) {
        let sets = &self.sets;
        let bases = self.units.iter().filter(|unit| unit.rides.is_none());
        let first = bases
            .filter_map(|unit| Some((sets.base_tier(unit.tags)?, unit.id, unit.at)))
            .min_by_key(|&(tier, id, _)| (tier, id));
        if let Some((_, _, at)) = first {
            self.rig.look_at(at);
        }
    }

    /// The unit a selection takes for `unit`: the unit it rides, then the leader of its mob, as
    /// a click takes them; none for one that rides another player's unit.
    fn selected_as(&self, unit: OwnUnit) -> Option<StableId> {
        let held = match unit.rides {
            Some(container) => self.units.get(container)?.id,
            None => unit.id,
        };
        Some(self.leaders.led_by(held).unwrap_or(held))
    }

    /// Selects `unit` alone, with its voice, and looks at it.
    fn take_one(&mut self, unit: StableId) {
        let Some(taken) = self.units.get(unit) else {
            return;
        };
        self.selection.pick(&[taken.id], |_| None);
        self.voices.write(SelectionVoice::Select);
        self.rig.look_at(taken.at);
    }
}

/// Of `units`, the one after `from` the way `way` goes by stable id, wrapping, or the first of that
/// way with none: the least above it going next, the greatest below it going back.
pub(crate) fn step(
    units: impl IntoIterator<Item = StableId>,
    from: Option<StableId>,
    way: StepWay,
) -> Option<StableId> {
    let nearer = |held: StableId, unit: StableId| match way {
        StepWay::Next => held.min(unit),
        StepWay::Previous => held.max(unit),
    };
    let beyond = |unit: StableId| {
        from.is_none_or(|from| match way {
            StepWay::Next => unit > from,
            StepWay::Previous => unit < from,
        })
    };
    let mut first: Option<StableId> = None;
    let mut after: Option<StableId> = None;
    for unit in units {
        first = Some(first.map_or(unit, |held| nearer(held, unit)));
        if beyond(unit) {
            after = Some(after.map_or(unit, |held| nearer(held, unit)));
        }
    }
    after.or(first)
}

/// A system param holds borrows of the world, whose queries print nothing of use.
impl fmt::Debug for KeyTargets<'_, '_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("KeyTargets")
    }
}
