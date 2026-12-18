use std::collections::VecDeque;
use std::num::NonZeroUsize;

use bevy::ecs::resource::Resource;
use bevy::math::{Vec2, Vec3};
use campfire_client_files::{ListScorch, ScorchMarks};

use crate::view::effects::ground_lattice::{GroundLattice, LaidSquare};
use crate::view::effects::particle_quads::GroupQuads;
use crate::view::ground_heights::GroundHeights;
use crate::view::view_dice::ViewDice;

/// The scorches the effects marked the ground with (02-engine-core.md, A scorch is a mark of the
/// ground), the oldest first, at most the marks' most, as `W3DScorch` keeps them, and the quads
/// they draw as.
#[derive(Resource, Debug)]
pub(crate) struct ScorchRun {
    marks: ScorchMarks,
    scorches: VecDeque<Scorch>,
    dice: ViewDice,
    quads: GroupQuads,
}

/// A scorch: its centre on the ground plane, the engine's `x` and `z`, its radius, and its cell.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Scorch {
    at: Vec2,
    radius: f32,
    cell: usize,
}

impl ScorchRun {
    /// No scorch yet, of the marks `marks`, their cells drawn from `seed`.
    pub(crate) fn new(marks: ScorchMarks, seed: u64) -> Self {
        Self {
            scorches: VecDeque::with_capacity(usize::from(marks.most)),
            marks,
            dice: ViewDice::new(seed),
            quads: GroupQuads::default(),
        }
    }

    /// Marks the ground under `at` with `scorch`, of a cell drawn from its first to its last; the
    /// oldest goes past the marks' most (`W3DScorch::addScorch`).
    pub(crate) fn add(&mut self, scorch: ListScorch, at: Vec3) {
        let cells = usize::from(scorch.last - scorch.first) + 1;
        let drawn = self
            .dice
            .below(NonZeroUsize::new(cells).expect("a scorch has a cell"));
        if self.scorches.len() >= usize::from(self.marks.most) {
            self.scorches.pop_front();
        }
        self.scorches.push_back(Scorch {
            at: Vec2::new(at.x, at.z),
            radius: scorch.radius,
            cell: usize::from(scorch.first) + drawn,
        });
    }

    /// Writes the quads of its scorches over `ground`, the newest first, each a mesh over the
    /// lattice under its square, the marks' lift above it, its cell's texture running linearly
    /// across the square and on past it, white, each cell split as the ground's; a scorch whose
    /// lattice would take the vertices past the marks' most ends the writing, and one of no cell
    /// on the ground is passed over (`W3DScorch::updateScorches`).
    pub(crate) fn build(&mut self, ground: Option<&GroundHeights>) {
        let quads = &mut self.quads;
        quads.clear();
        let most = usize::try_from(self.marks.vertices).expect("a u32 fits usize");
        for scorch in self.scorches.iter().rev() {
            let reach = Vec2::splat(scorch.radius);
            let lattice = GroundLattice::of(ground, scorch.at - reach, scorch.at + reach);
            let vertices = lattice.vertices();
            if vertices == 0 {
                continue;
            }
            if quads.positions.len() + vertices > most {
                break;
            }
            let cell = self.marks.cells[scorch.cell];
            lattice.lay(
                quads,
                LaidSquare {
                    lift: self.marks.lift,
                    uv: [Vec2::from(cell.low), Vec2::from(cell.high)],
                    color: [1.0; 4],
                },
            );
        }
    }

    /// Its quads, which its mesh takes and gives its last build's for.
    pub(crate) const fn quads_mut(&mut self) -> &mut GroupQuads {
        &mut self.quads
    }
}

#[cfg(test)]
pub(crate) mod reach_in {
    use bevy::math::Vec2;

    use crate::view::effects::scorch_run::ScorchRun;

    impl ScorchRun {
        /// The centres of its scorches, the oldest first.
        pub(crate) fn places(&self) -> Vec<Vec2> {
            self.scorches.iter().map(|scorch| scorch.at).collect()
        }
    }
}

#[cfg(test)]
mod tests;
