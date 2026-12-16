use campfire_declarations::{BookAt, BookCx, BookError, BookPlace, Section};

use crate::cell_widths::CellWidths;
use crate::mode_navigation_data::ModeNavigationData;

/// How a walker's room on the pathing grid follows from its body, of the mode's `[navigation]
/// room` (04-capabilities/navigation.md, A walker's room may be whole cells).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum RoomRule {
    /// Its radius: it stands where its center lies its radius from every body and wall.
    #[default]
    Radius,
    /// A square of whole cells, as wide as its diameter reaches, each clear of every body and
    /// wall.
    Cells(CellWidths),
}

impl RoomRule {
    /// The mode's rule: rooms of whole cells for a `room`, else of radii. An error for widths
    /// `CellWidths::new` refuses.
    pub(crate) fn of_mode(cx: &BookCx<'_>) -> Result<Self, BookError> {
        let Some(room) = cx
            .mode_section::<ModeNavigationData>()
            .and_then(|data| data.room.clone())
        else {
            return Ok(Self::Radius);
        };
        let at = BookAt::mode(BookPlace::Section(ModeNavigationData::KEY));
        Ok(Self::Cells(
            CellWidths::new(room.cells).map_err(|problem| at.rule(problem))?,
        ))
    }
}
