use campfire_math::{Distance, Num};

use crate::error::NavigationDataError;

/// The widths of rooms of whole cells: the least diameter of a walker whose room is each width
/// from two cells, rising; a walker below the first is one cell wide, and one past the last as
/// wide as the last allows (04-capabilities/navigation.md, A walker's room may be whole cells).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellWidths(Box<[Num]>);

impl CellWidths {
    /// The widest room, in cells: rooms past it would mark more cells round each body than a
    /// pathing grid's update can afford, and no game asks for one.
    pub const MOST: usize = 9;

    /// The widths of `least`, the least diameter of each width from two; an error unless each is
    /// positive and above the one before it, for at most `MOST` widths.
    pub fn new(least: Vec<Num>) -> Result<Self, NavigationDataError> {
        let rising = least.windows(2).all(|pair| pair[0] < pair[1]);
        let positive = least.first().is_none_or(|&first| first > Num::ZERO);
        if !(rising && positive && least.len() < Self::MOST) {
            return Err(NavigationDataError::RoomWidths);
        }
        Ok(Self(least.into_boxed_slice()))
    }

    /// The width in cells of the room of a walker of `radius`: one more than the widths whose
    /// least diameter its diameter reaches.
    pub fn width(&self, radius: Distance) -> usize {
        let diameter = radius.get().saturating_add(radius.get());
        1 + self.0.partition_point(|&least| least <= diameter)
    }
}

#[cfg(test)]
mod tests;
