/// A container's exit paths of its model's bones, each its start and its end on the ground in
/// its object's frame, the game's axes: its `ExitStart` and `ExitEnd`, and its `ExitStart01` and
/// `ExitEnd01` on, up to the first it lacks (`OpenContain::exitObjectViaDoor`).
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct ExitBones {
    pub(crate) single: Option<[[f32; 2]; 2]>,
    pub(crate) numbered: Vec<[[f32; 2]; 2]>,
}

impl ExitBones {
    /// The paths of a container of `count`, its `NumberOfExitPaths`: none of 0 or less, its
    /// single one, if its model names it, of 1, and its first `count` numbered ones of more; none
    /// for a numbered one its model lacks, which the original takes at its center.
    pub(crate) fn paths(&self, count: i32) -> Option<&[[[f32; 2]; 2]]> {
        match usize::try_from(count) {
            Ok(0) | Err(_) => Some(&[]),
            Ok(1) => Some(self.single.as_slice()),
            Ok(count) => self.numbered.get(..count),
        }
    }
}

#[cfg(test)]
mod tests;
