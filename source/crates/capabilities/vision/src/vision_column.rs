use bevy_ecs::query::ROQueryItem;
use bevy_ecs::world::World;
use campfire_math::Num;
use campfire_script::{AnyKeptRows, Checked, KeptRows, RowFill, Unit, ViewColumn};
use campfire_units::SeenBy;
use campfire_values::{Relations, Team, TeamSet};
use campfire_visibility::DataKind;

use crate::sight::Sight;

/// The parts of a unit vision reads into its row: the teams that saw it, its team, and how far it
/// sees.
pub(crate) type RowReads = (
    Option<&'static SeenBy>,
    Option<&'static Team>,
    Option<&'static Sight>,
);

/// A unit as vision's column reads it: the teams that see it, and how far it sees, none for a unit
/// of no sight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct VisionRow {
    seen_by: TeamSet,
    sight: Option<Sight>,
}

/// What vision adds to the script view: the teams that see each unit, and its sight, a row each.
#[derive(Debug, Default)]
pub struct VisionColumn {
    rows: KeptRows<Vec<VisionRow>>,
}

impl ViewColumn for VisionColumn {
    fn kept(&self) -> &dyn AnyKeptRows {
        &self.rows
    }

    fn kept_mut(&mut self) -> &mut dyn AnyKeptRows {
        &mut self.rows
    }

    fn begin(&mut self, _: &World) -> bool {
        false
    }

    /// What the last Vision stage found that `team` does not see.
    fn hides(&self, row: usize, team: Team) -> bool {
        !self.rows.now()[row].seen_by.contains(team)
    }
}

impl VisionColumn {
    /// `unit.can_see(other)`: whether `unit`'s team sees `other`; a viewer that may not ask what
    /// `unit`'s team sees fails the call, as a bot may ask only of its own vision group.
    pub(crate) fn can_see(unit: &Unit, other: &Unit) -> Checked<bool> {
        Self::sees(unit.read(|row| row.team)?, other)
    }

    /// Whether `team` sees `unit`, as `can_see` says.
    pub(crate) fn sees(team: Team, unit: &Unit) -> Checked<bool> {
        let view = unit.view();
        view.admit_sight(team)?;
        let at = unit.admit(DataKind::Unit)?;
        Ok(view.rows().columns().sees(at, team))
    }

    /// `unit.sight_range`: how far `unit` sees, in meters, 0 for a unit of no sight.
    pub(crate) fn sight_range(unit: &Unit) -> Checked<Num> {
        let row = unit.admit(DataKind::Server)?;
        let sight = (unit.view()).column(|column: &Self| column.rows.now()[row].sight);
        Ok(sight.flatten().map_or(Num::ZERO, Sight::range))
    }

    /// Fills a row of the script view with the teams that see the unit.
    pub(super) fn fill_row(parts: ROQueryItem<'_, '_, RowReads>, fill: &mut RowFill<'_, Self>) {
        let (seen_by, team, sight) = parts;
        let row = VisionRow {
            seen_by: Self::seen_by(seen_by, team, fill.relations),
            sight: sight.copied(),
        };
        fill.column.rows.now_mut().push(row);
    }

    /// The teams that see a unit of `seen` and `team`: those the last Vision stage found, or, before
    /// it ran, the unit's vision group under `relations`, as that stage would give it at the least; every
    /// team for an entity with no team, as a match without vision sees.
    pub(super) fn seen_by(
        seen: Option<&SeenBy>,
        team: Option<&Team>,
        relations: &Relations,
    ) -> TeamSet {
        match (seen.and_then(|seen| seen.get()), team) {
            (Some(teams), _) => teams,
            (None, Some(&team)) => relations.vision_group(team),
            (None, None) => TeamSet::ALL,
        }
    }
}
