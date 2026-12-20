use bevy_ecs::query::{Allow, With};
use bevy_ecs::system::{Query, Res, SystemParam};
use campfire_declarations::{ClientForm, ServerForm};
use campfire_math::Vec3;
use campfire_players::Player;
use campfire_sim::Unpredicted;
use campfire_units::UnitSight;
use campfire_values::Team;

use crate::fog::Fog;
use crate::seen_cells::SeenCells;
use crate::vision_grid::VisionGrid;

/// How a form of a system tells whether a team sees a unit, as `UnitSight` tells, or a point of
/// the ground, for a check of what a player's order may aim at: by the server's vision, or, on a
/// predicting client, by what the client holds.
pub trait TeamSight: UnitSight {
    /// Whether `team` sees the point `position` of `grid`'s ground, as `points` tell.
    fn sees_point(
        points: &PointSight<'_, '_>,
        grid: &VisionGrid,
        position: Vec3,
        team: Team,
    ) -> bool;
}

/// What a system reads to tell whether a team sees a point of the ground: the server's fog, and
/// the cells of each team the server sent the players a client holds, as it sent them.
#[derive(SystemParam, Debug)]
pub struct PointSight<'w, 's> {
    fog: Option<Res<'w, Fog>>,
    players: Query<'w, 's, (&'static Team, &'static SeenCells), (With<Player>, Allow<Unpredicted>)>,
}

/// The server's sight of a point: its fog.
impl TeamSight for ServerForm {
    /// By the fog; a match of none tests no point.
    fn sees_point(
        points: &PointSight<'_, '_>,
        grid: &VisionGrid,
        position: Vec3,
        team: Team,
    ) -> bool {
        points
            .fog
            .as_deref()
            .is_none_or(|fog| fog.sees_point(grid, position, team))
    }
}

/// A predicting client's sight of a point: the cells the server sent its players.
impl TeamSight for ClientForm {
    /// By the cells of `team` the server sent its player, as the server's fog holds them
    /// (04-capabilities/vision.md, The server sends a team's cells to its player); a team of none
    /// the client holds, as a spectator's, the server decides.
    fn sees_point(
        points: &PointSight<'_, '_>,
        grid: &VisionGrid,
        position: Vec3,
        team: Team,
    ) -> bool {
        let held = points
            .players
            .iter()
            .find(|&(&of, seen)| of == team && !seen.cells().is_empty());
        let Some((_, seen)) = held else {
            return true;
        };
        grid.grid
            .cell_of(position)
            .is_some_and(|cell| seen.cells().holds(cell))
    }
}

#[cfg(test)]
mod tests;
