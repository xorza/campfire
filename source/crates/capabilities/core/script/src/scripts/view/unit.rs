use campfire_sim::StableId;
use campfire_values::UnitType;
use campfire_visibility::DataKind;

use crate::scripts::api_holder::ScriptHandle;
use crate::scripts::error::{ApiError, Checked};
use crate::scripts::handle_holds::HandleHolds;
use crate::scripts::view::View;
use crate::scripts::view::unit_row::UnitRow;

/// A unit as a script holds it, `Unit` in scripts: its values as the view read them, or none yet
/// for a unit the call creates.
#[derive(Debug, Clone)]
pub struct Unit {
    pub id: StableId,
    at: UnitAt,
    view: View,
}

/// Where a unit's values are: its place among the rows of its view, which does not change within
/// a call, or none for a unit the call creates, of its type, which spawns as the call applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitAt {
    Row(usize),
    Created(UnitType),
}

impl Unit {
    /// Only the view makes a handle of a unit it read: `View::unit` for any other code.
    pub(crate) const fn new(id: StableId, row: usize, view: View) -> Self {
        Self {
            id,
            at: UnitAt::Row(row),
            view,
        }
    }

    /// The unit `id` of `unit_type` that the call creates, which spawns as it applies.
    pub const fn created(id: StableId, unit_type: UnitType, view: View) -> Self {
        Self {
            id,
            at: UnitAt::Created(unit_type),
            view,
        }
    }

    pub const fn view(&self) -> &View {
        &self.view
    }

    pub const fn at(&self) -> UnitAt {
        self.at
    }

    /// The unit's place among its view's rows; a unit the call creates has none yet, and a handle
    /// whose row holds another unit, or none, outlived its call: each fails the call, in every
    /// build, as a script holds the handle. Only the script crate reads it bare: any other code
    /// names the kind it reads through `admit`.
    pub(crate) fn row_index(&self) -> Checked<usize> {
        match self.at {
            UnitAt::Row(row) => {
                let rows = self.view.rows();
                let held = rows.units().get(row).is_some_and(|read| read.id == self.id);
                if !held {
                    return Err(ApiError::Stale.fail().into());
                }
                Ok(row)
            }
            UnitAt::Created(_) => Err(ApiError::Unspawned.fail().into()),
        }
    }

    /// The unit's place among its view's rows, for a read of its state of `kind`: a read the
    /// view's viewer does not receive fails the call, as a unit the call creates does, which has
    /// no row yet.
    pub fn admit(&self, kind: DataKind) -> Checked<usize> {
        let at = self.row_index()?;
        self.view.admit_row(at, kind)?;
        Ok(at)
    }

    /// What `read` reads of the unit's row, in place; a unit the call creates has none yet, and
    /// fails the call. A handle comes only from its view's rows or the call's spawns, and lives
    /// only within a call.
    pub fn read<R>(&self, read: impl FnOnce(&UnitRow) -> R) -> Checked<R> {
        Ok(self.view.read_row(self.row_index()?, read))
    }
}

impl ScriptHandle for Unit {
    const NAME: &'static str = "Unit";
    const TITLE: &'static str = "Unit";
    const HOLDS: HandleHolds = HandleHolds::Call;
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use campfire_sim::StableId;

    use crate::scripts::script_value::ScriptValue;
    use crate::scripts::script_value::script_list::ScriptList;
    use crate::scripts::view::unit::Unit;

    impl Unit {
        /// The stable ids of `value`, a unit, a list of units, or `()` for none.
        pub fn ids(value: ScriptValue) -> Vec<StableId> {
            let units = match value.clone().try_cast::<ScriptList>() {
                Some(units) => units,
                None if value.is_unit() => ScriptList::default(),
                None => ScriptList::from([value]),
            };
            units
                .into_iter()
                .map(|unit| unit.try_cast::<Self>().unwrap().id)
                .collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;

    use campfire_common::PlayerSlot;
    use campfire_geometry::Shape;
    use campfire_math::Vec3;
    use campfire_sim::MatchRate;
    use campfire_values::{Team, UnitTags};
    use campfire_visibility::Visibility;

    use super::*;
    use crate::script_host::error::ScriptError;
    use crate::scripts::error::{CallError, FailureKind};

    #[test]
    fn a_handle_whose_row_holds_another_unit_fails_its_call_and_reads_nothing() {
        let view = View::new(
            MatchRate::new(NonZeroU32::new(30).unwrap()),
            Visibility::DEFAULT,
            |_| {},
        );
        let [a, b] = [1, 2].map(|slot| StableId::of_player(PlayerSlot::new(slot)));
        let row = |id| UnitRow {
            id,
            position: Vec3::ZERO,
            team: Team::new(0),
            shape: Shape::POINT,
            spawn: None,
            unit_type: UnitType::new(0),
            owner: None,
            maker: None,
            alive: true,
            targetable: true,
            tags: UnitTags::default(),
        };
        view.rows_mut().units_mut().push(row(a));
        let held = Unit::new(a, 0, view.clone());
        assert_eq!(held.read(|read| read.id).unwrap(), a);
        // A later read put `b` in the row, and left none past it.
        view.rows_mut().units_mut()[0] = row(b);
        let stale = |unit: &Unit| {
            let mut read = false;
            let error = unit.read(|_| read = true).unwrap_err();
            let kind = CallError::from_script(ScriptError::from_eval(error)).kind();
            (kind, read)
        };
        let refused = (FailureKind::Api(ApiError::Stale), false);
        assert_eq!(stale(&held), refused);
        assert_eq!(stale(&Unit::new(a, 1, view.clone())), refused);
        // A unit the call creates has no row yet.
        let created = Unit::created(a, UnitType::new(0), view);
        let unspawned = created.read(|read| read.id).unwrap_err();
        assert_eq!(
            CallError::from_script(ScriptError::from_eval(unspawned)).kind(),
            FailureKind::Api(ApiError::Unspawned)
        );
    }
}
