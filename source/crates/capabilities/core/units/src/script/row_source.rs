use std::fmt;
use std::marker::PhantomData;
use std::ops::Range;

use bevy_ecs::entity::Entity;
use bevy_ecs::query::{QueryState, ROQueryItem};
use bevy_ecs::system::{Query, SystemState};
use bevy_ecs::world::World;
use campfire_script::{RowFill, RowReads, UnitRow, ViewColumn, ViewColumns};

use crate::script::row_marks::RowMarks;
use crate::units_world::UnitsWorld;

/// How a capability above the core fills its column of a unit's row, and the fields of the core
/// row it owns: from the parts `D` of the unit, through queries the view keeps from one read to
/// the next, so a read looks up no part by its type. It fills only the rows of units whose parts
/// changed since its last read; the column keeps the others.
pub(crate) struct RowSource<D: RowReads, C: ViewColumn> {
    parts: QueryState<D>,
    /// The units whose parts changed since the source's last read.
    changed: SystemState<Query<'static, 'static, Entity, D::Changed>>,
    /// The place of its column among the view's.
    column: usize,
    fill: for<'w, 's> fn(ROQueryItem<'w, 's, D>, &mut RowFill<'_, C>),
    /// The column it fills, which it holds none of.
    of: PhantomData<fn() -> C>,
}

impl<D: RowReads, C: ViewColumn> RowSource<D, C> {
    /// A source of `world` that fills the row of its column at `column` by `fill` from the unit's
    /// parts `D`.
    pub(crate) fn new(
        world: &mut World,
        column: usize,
        fill: for<'w, 's> fn(ROQueryItem<'w, 's, D>, &mut RowFill<'_, C>),
    ) -> Self {
        Self {
            parts: QueryState::new(world),
            changed: SystemState::new(world),
            column,
            fill,
            of: PhantomData,
        }
    }
}

/// A query prints only what it reads.
impl<D: RowReads, C: ViewColumn> fmt::Debug for RowSource<D, C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RowSource")
            .field("parts", &self.parts)
            .field("column", &self.column)
            .finish_non_exhaustive()
    }
}

/// A row source of any parts, as the view holds them.
pub(crate) trait FillRow: fmt::Debug + Send + Sync {
    /// Starts a read of `world`: brings its queries up to the archetypes, takes what its column
    /// derives from besides the units' parts, and marks for `source` each unit whose parts
    /// changed since its last read. Whether every row must be filled again, as the column asks.
    fn begin(
        &mut self,
        world: &World,
        columns: &mut ViewColumns,
        source: usize,
        marks: &mut RowMarks,
    ) -> bool;

    /// Starts its column's rows, as a read that changes rows goes on.
    fn start_rows(&self, columns: &mut ViewColumns);

    /// Fills the row of `entity` of `world` into `row` and its column.
    fn fill(&self, world: &World, entity: Entity, row: &mut UnitRow, columns: &mut ViewColumns);

    /// Adds the rows `rows` of the read before to its column, unchanged.
    fn keep(&self, columns: &mut ViewColumns, rows: Range<usize>);
}

impl<D: RowReads, C: ViewColumn> FillRow for RowSource<D, C> {
    fn begin(
        &mut self,
        world: &World,
        columns: &mut ViewColumns,
        source: usize,
        marks: &mut RowMarks,
    ) -> bool {
        self.parts.update_archetypes(world);
        let changed = self.changed.get(world).expect("a query is always valid");
        for entity in &changed {
            marks.mark(entity, source);
        }
        columns.begin(self.column, world)
    }

    fn start_rows(&self, columns: &mut ViewColumns) {
        columns.start_rows(self.column);
    }

    fn fill(&self, world: &World, entity: Entity, row: &mut UnitRow, columns: &mut ViewColumns) {
        let parts = self
            .parts
            .get_manual(world, entity)
            .expect("a source reads optional parts of any unit");
        let mut fill = RowFill {
            row,
            column: columns.at_mut(self.column),
            relations: world.relations(),
        };
        (self.fill)(parts, &mut fill);
    }

    fn keep(&self, columns: &mut ViewColumns, rows: Range<usize>) {
        columns.keep(self.column, rows);
    }
}
